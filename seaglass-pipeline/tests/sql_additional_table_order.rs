use std::collections::HashMap;

use polars::prelude::{Column, DataFrame};
use seaglass_dataframe_model::shared_df::IntoSharedDataFrame;
use seaglass_pipeline::executor::dag_traversal::topological_sort;
use seaglass_pipeline::executor::planner::{build_execution_plan, ExecutionFacts};
use seaglass_pipeline::executor::{execute_pipeline_with_options, ExecutionOptions};
use seaglass_types::pipeline::input_source::InputSource;
use seaglass_types::pipeline::{Node, Pipeline, Transformation};

fn pipeline_with_late_sql_source() -> Pipeline {
    let mut pipeline = Pipeline::new();
    pipeline.original_df = DataFrame::new(
        1,
        vec![
            Column::new("id".into(), &[1_i64]),
            Column::new("name".into(), &["alice"]),
        ],
    )
    .expect("fixture dataframe")
    .into_shared();
    pipeline.file_loaded = true;

    let mut query = Node::new("sql".try_into().expect("valid id"), "SQL");
    query.input_source = InputSource::Original;
    let mut sql = Transformation::new("SqlQuery", "*", "join later node output");
    sql.enabled = true;
    sql.params = Some(HashMap::from([
        ("query".to_string(), "SELECT name FROM ref".to_string()),
        (
            "additional_tables".to_string(),
            r#"{"ref":"reference"}"#.to_string(),
        ),
    ]));
    query.transformations.push(sql);

    let mut reference = Node::new("reference".try_into().expect("valid id"), "Reference");
    reference.input_source = InputSource::Original;
    let mut uppercase = Transformation::new("UpperCase", "name", "mark referenced output");
    uppercase.enabled = true;
    reference.transformations.push(uppercase);
    let mut terminal = Node::new("terminal".try_into().expect("valid id"), "Terminal");
    terminal.input_source = InputSource::Node("sql".try_into().expect("valid id"));
    let mut passthrough = Transformation::new("SqlQuery", "*", "preserve SQL output");
    passthrough.enabled = true;
    passthrough.params = Some(HashMap::from([(
        "query".to_string(),
        "SELECT * FROM input".to_string(),
    )]));
    terminal.transformations.push(passthrough);
    pipeline.pipeline = vec![query, reference, terminal];
    pipeline
}

#[test]
fn sql_additional_table_schedules_later_branch_before_query() {
    let mut pipeline = pipeline_with_late_sql_source();
    let plan = build_execution_plan(
        &pipeline,
        &ExecutionOptions::default(),
        &ExecutionFacts::default(),
    )
    .expect("plan SQL pipeline");
    let ordering: Vec<&str> = plan
        .groups
        .iter()
        .flat_map(|group| group.node_ids.iter().map(String::as_str))
        .collect();
    let reference_position = ordering
        .iter()
        .position(|id| *id == "reference")
        .expect("reference in plan");
    let sql_position = ordering
        .iter()
        .position(|id| *id == "sql")
        .expect("SQL in plan");
    assert!(
        reference_position < sql_position,
        "reference must precede SQL: {ordering:?}"
    );
    let legacy_order = topological_sort(&pipeline.pipeline).expect("public DAG traversal order");
    assert!(
        legacy_order
            .iter()
            .position(|id| id == "reference")
            .expect("reference in DAG")
            < legacy_order
                .iter()
                .position(|id| id == "sql")
                .expect("SQL in DAG")
    );

    let result = execute_pipeline_with_options(&mut pipeline, None, ExecutionOptions::default())
        .expect("SQL must see the reference branch");
    let names = result.output.column("name").expect("joined name");
    assert_eq!(names.str().expect("string names").get(0), Some("ALICE"));
    let sql_output = pipeline
        .get_node_by_id("sql")
        .and_then(|node| node.output_df.as_ref())
        .expect("checkpoint-mode SQL capability barrier retains its materialized output");
    assert_eq!(
        sql_output
            .column("name")
            .expect("materialized SQL name")
            .str()
            .expect("string name")
            .get(0),
        Some("ALICE")
    );

    let mut source_first = pipeline_with_late_sql_source();
    source_first.pipeline.swap(0, 1);
    let source_first_result =
        execute_pipeline_with_options(&mut source_first, None, ExecutionOptions::default())
            .expect("source-first SQL must also succeed");
    let source_first_names = source_first_result
        .output
        .column("name")
        .expect("source-first name");
    assert_eq!(
        source_first_names.str().expect("string names").get(0),
        Some("ALICE")
    );

    source_first
        .get_node_by_id_mut("reference")
        .expect("reference")
        .get_transformation_mut(0)
        .expect("uppercase transformation")
        .enabled = false;
    let replay = execute_pipeline_with_options(
        &mut source_first,
        None,
        ExecutionOptions {
            skip_unchanged: true,
            ..ExecutionOptions::default()
        },
    )
    .expect("SQL must observe the changed referenced branch on a repeated execution");
    assert_eq!(
        replay.output.column("name").unwrap().str().unwrap().get(0),
        Some("alice")
    );
}

#[test]
fn sql_additional_table_cycle_is_rejected() {
    let mut pipeline = pipeline_with_late_sql_source();
    pipeline
        .get_node_by_id_mut("reference")
        .expect("reference")
        .input_source = InputSource::Node("sql".try_into().expect("valid id"));
    assert!(seaglass_pipeline::dag::PipelineDag::from_nodes(&pipeline.pipeline).has_cycles());
    let error = build_execution_plan(
        &pipeline,
        &ExecutionOptions::default(),
        &ExecutionFacts::default(),
    )
    .expect_err("SQL reference and input source must form a cycle");
    assert!(matches!(
        error,
        seaglass_pipeline::executor::ExecutorError::CyclicDependency
    ));
}

#[test]
fn disabled_sql_does_not_introduce_dependency() {
    let mut pipeline = pipeline_with_late_sql_source();
    pipeline
        .get_node_by_id_mut("sql")
        .expect("SQL")
        .transformations[0]
        .enabled = false;
    pipeline
        .get_node_by_id_mut("reference")
        .expect("reference")
        .input_source = InputSource::Node("sql".try_into().expect("valid id"));
    let graph = seaglass_pipeline::dag::PipelineDag::from_nodes(&pipeline.pipeline);
    assert!(
        !graph.has_cycles(),
        "disabled query must not add the reverse SQL edge"
    );
    build_execution_plan(
        &pipeline,
        &ExecutionOptions::default(),
        &ExecutionFacts::default(),
    )
    .expect("disabled query must not introduce a cycle");
}

#[test]
fn missing_sql_table_source_reports_missing_node() {
    let mut pipeline = pipeline_with_late_sql_source();
    pipeline
        .get_node_by_id_mut("sql")
        .expect("SQL")
        .transformations[0]
        .params
        .as_mut()
        .expect("SQL params")
        .insert(
            "additional_tables".to_string(),
            r#"{"ref":"missing"}"#.to_string(),
        );
    // The mapping's node ids are checked during validation now, so the run refuses it before
    // execution instead of failing when the query registers the table.
    let error = execute_pipeline_with_options(&mut pipeline, None, ExecutionOptions::default())
        .expect_err("missing source must fail");
    assert!(
        error
            .to_string()
            .contains("SqlQuery additional_tables table 'ref' maps to missing node 'missing'"),
        "the refusal should name the table and node: {error}"
    );
    assert!(pipeline
        .get_node_by_id("sql")
        .expect("SQL")
        .output_df
        .is_none());
}

#[test]
fn malformed_sql_table_mapping_reports_json_error() {
    let mut pipeline = pipeline_with_late_sql_source();
    pipeline
        .get_node_by_id_mut("sql")
        .expect("SQL")
        .transformations[0]
        .params
        .as_mut()
        .expect("SQL params")
        .insert("additional_tables".to_string(), "{invalid".to_string());
    // The mapping is parsed during validation now, so the run refuses it before execution.
    let error = execute_pipeline_with_options(&mut pipeline, None, ExecutionOptions::default())
        .expect_err("malformed mapping must fail");
    assert!(
        error.to_string().contains("additional_tables"),
        "the refusal should name the parameter: {error}"
    );
    assert!(pipeline
        .get_node_by_id("sql")
        .expect("SQL")
        .output_df
        .is_none());
}
