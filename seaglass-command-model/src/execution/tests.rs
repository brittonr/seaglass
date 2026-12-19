use super::*;

const FIXED_TIMESTAMP: &str = "2026-01-01T00:00:00Z";
const NODE_A: &str = "node_a";
const NODE_B: &str = "node_b";
const EXPECTED_NODE_COUNT: usize = 2;
const STALE_NODE_INDEX: u64 = 9;

fn timestamp() -> chrono::DateTime<chrono::Utc> {
    chrono::DateTime::parse_from_rfc3339(FIXED_TIMESTAMP)
        .expect("fixed timestamp should parse")
        .with_timezone(&chrono::Utc)
}

fn loaded_pipeline() -> seaglass_types::pipeline::Pipeline {
    let node_a = seaglass_types::pipeline::Node::new((NODE_A).try_into().expect("valid fixture ID"), "A");
    let mut node_b = seaglass_types::pipeline::Node::new((NODE_B).try_into().expect("valid fixture ID"), "B");
    node_b.input_source = seaglass_types::pipeline::InputSource::Node((NODE_A.to_string()).try_into().expect("valid fixture ID"));
    let mut pipeline = seaglass_types::pipeline::Pipeline::with_nodes(vec![node_a, node_b]);
    pipeline.file_loaded = true;
    pipeline
}

#[test]
fn run_plan_is_topological_and_stable() -> Result<(), PlanError> {
    let plan = prepare_run(&loaded_pipeline())?;

    assert_eq!(plan.nodes.len(), EXPECTED_NODE_COUNT);
    assert_eq!(plan.nodes[0].node_id, NODE_A);
    assert_eq!(plan.nodes[1].node_id, NODE_B);
    assert_eq!(plan.nodes[1].input_node_id.as_deref(), Some(NODE_A));
    Ok(())
}

#[test]
fn run_plan_rejects_missing_data_and_empty_pipeline() {
    let mut pipeline = loaded_pipeline();
    pipeline.file_loaded = false;
    assert_eq!(prepare_run(&pipeline), Err(PlanError::NoData));

    pipeline.pipeline.clear();
    pipeline.file_loaded = true;
    assert_eq!(prepare_run(&pipeline), Err(PlanError::EmptyPipeline));
}

#[test]
fn run_plan_rejects_cycle() {
    let mut pipeline = loaded_pipeline();
    pipeline.pipeline[0].input_source =
        seaglass_types::pipeline::InputSource::Node((NODE_B.to_string()).try_into().expect("valid fixture ID"));

    assert_eq!(prepare_run(&pipeline), Err(PlanError::Cycle));
}

#[test]
fn disabled_join_does_not_add_a_cycle_or_failed_dependency() {
    let mut pipeline = loaded_pipeline();
    let mut dependent = Node::new(("downstream").try_into().unwrap(), "Downstream");
    dependent.input_source = InputSource::Node((NODE_B.to_string()).try_into().unwrap());
    pipeline.pipeline[1].join_source = Some(InputSource::Node(("downstream").try_into().unwrap()));
    pipeline.pipeline[1]
        .transformations
        .push(seaglass_types::pipeline::Transformation::new("Join", "*", "join downstream"));
    pipeline.pipeline[1].transformations[0].enabled = false;
    pipeline.pipeline.push(dependent);
    pipeline.force_rebuild_index();

    let plan = prepare_run(&pipeline).expect("disabled Join contributes no cycle");
    let planned = plan.nodes.iter().find(|node| node.node_id == NODE_B).unwrap();
    assert_eq!(planned.join_node_id, None);
    assert_eq!(planned.failed_dependency(&["downstream".to_string()]), None);

    pipeline.pipeline[1].transformations[0].enabled = true;
    assert_eq!(prepare_run(&pipeline), Err(PlanError::Cycle));
}

#[test]
fn node_plan_rejects_stale_index_and_identity() {
    let pipeline = loaded_pipeline();

    assert!(matches!(
        prepare_node(&pipeline, STALE_NODE_INDEX, NODE_A, timestamp()),
        Err(PlanError::StaleIndex { .. })
    ));
    assert_eq!(
        prepare_node(&pipeline, 0, NODE_B, timestamp()),
        Err(PlanError::NodeIdMismatch)
    );
}

const WHERE_CLAUSE: &str = "age > 1";
const STAMPED_NODE_POSITION: usize = 1;

/// Record a successful run of node B: primary input is A's output and the
/// join input is the original frame.
fn pipeline_with_stamped_join_node() -> (Pipeline, PlannedNode) {
    let mut pipeline = loaded_pipeline();
    pipeline.original_df = seaglass_types::shared_df::empty_shared_dataframe();
    pipeline.pipeline[0].output_df = Some(seaglass_types::shared_df::empty_shared_dataframe());
    let join = seaglass_types::pipeline::Transformation::new("Join", "*", "join original");
    let node_b = &mut pipeline.pipeline[STAMPED_NODE_POSITION];
    node_b.join_source = Some(InputSource::Original);
    node_b.transformations = vec![join];
    node_b.output_df = Some(seaglass_types::shared_df::empty_shared_dataframe());
    let plan = prepare_run(&pipeline).expect("loaded pipeline should plan");
    let planned = plan.nodes[STAMPED_NODE_POSITION].clone();
    let inputs = NodeInputFrames::resolve(&pipeline, &planned);
    record_successful_run(&mut pipeline, &planned, &inputs);
    pipeline.pipeline[STAMPED_NODE_POSITION].execution_state =
        seaglass_types::pipeline::NodeExecutionState::Completed;
    (pipeline, planned)
}

fn reusable(pipeline: &Pipeline, planned: &PlannedNode) -> bool {
    can_reuse_last_run(
        pipeline,
        planned,
        &NodeInputFrames::resolve(pipeline, planned),
    )
}

#[test]
fn last_run_reuse_requires_same_config_input_frames_and_output() {
    let (pipeline, planned) = pipeline_with_stamped_join_node();
    assert!(reusable(&pipeline, &planned));

    let mut replaced_join_input = pipeline.clone();
    replaced_join_input.original_df = seaglass_types::shared_df::empty_shared_dataframe();
    assert!(!reusable(&replaced_join_input, &planned));

    let mut replaced_output = pipeline.clone();
    replaced_output.pipeline[STAMPED_NODE_POSITION].output_df =
        Some(seaglass_types::shared_df::empty_shared_dataframe());
    assert!(!reusable(&replaced_output, &planned));

    let mut edited_where_clause = pipeline.clone();
    edited_where_clause.pipeline[STAMPED_NODE_POSITION].transformations[0].where_clause =
        Some(WHERE_CLAUSE.to_string());
    assert!(!reusable(&edited_where_clause, &planned));
}

#[test]
fn sql_additional_table_stamp_tracks_secondary_frame_identity() {
    let mut secondary = Node::new((NODE_B).try_into().unwrap(), "Secondary");
    secondary.output_df = Some(seaglass_types::shared_df::empty_shared_dataframe());
    let mut query = Node::new(("query").try_into().unwrap(), "Query");
    let mut sql = seaglass_types::pipeline::Transformation::new("SqlQuery", "", "read secondary");
    sql.set_param("query".to_string(), "SELECT * FROM ref".to_string());
    sql.set_param(
        "additional_tables".to_string(),
        format!(r#"{{"ref":"{NODE_B}"}}"#),
    );
    query.transformations.push(sql);
    query.output_df = Some(seaglass_types::shared_df::empty_shared_dataframe());
    let mut pipeline = Pipeline::with_nodes(vec![secondary, query]);
    pipeline.file_loaded = true;
    pipeline.original_df = seaglass_types::shared_df::empty_shared_dataframe();
    let planned = prepare_run(&pipeline)
        .unwrap()
        .nodes
        .into_iter()
        .find(|planned| planned.node_id == "query")
        .unwrap();
    let inputs = NodeInputFrames::resolve(&pipeline, &planned);
    record_successful_run(&mut pipeline, &planned, &inputs);
    assert!(reusable(&pipeline, &planned));

    pipeline.get_node_by_id_mut(NODE_B).unwrap().output_df =
        Some(seaglass_types::shared_df::empty_shared_dataframe());
    assert!(!reusable(&pipeline, &planned));
}

#[test]
fn unsuccessful_nodes_forget_their_last_run() {
    let (mut pipeline, planned) = pipeline_with_stamped_join_node();
    forget_unsuccessful_runs(&mut pipeline);
    assert!(reusable(&pipeline, &planned));

    pipeline.pipeline[STAMPED_NODE_POSITION].execution_state =
        seaglass_types::pipeline::NodeExecutionState::Error("rejected".to_string());
    forget_unsuccessful_runs(&mut pipeline);
    assert!(!reusable(&pipeline, &planned));
}

const QUERY_PARAM: &str = "query";
const NON_CLOCK_QUERY: &str = "SELECT today_sales, nowhere FROM input";
const SPACED_NOW_QUERY: &str = "SELECT now () AS run_at FROM input";
const CURRENT_DATE_EXPRESSION: &str = "created_at <= CURRENT_DATE";

fn sql_node(query: &str) -> Node {
    let mut sql = seaglass_types::pipeline::Transformation::new("SqlQuery", "", "query");
    sql.set_param(QUERY_PARAM.to_string(), query.to_string());
    let mut node = Node::new((NODE_A).try_into().expect("valid fixture ID"), "A");
    node.transformations = vec![sql];
    node
}

#[test]
fn clock_detection_matches_sql_clock_identifiers_not_substrings() {
    assert!(!node_reads_clock(&sql_node(NON_CLOCK_QUERY)));
    assert!(node_reads_clock(&sql_node(SPACED_NOW_QUERY)));

    let mut node = sql_node(SPACED_NOW_QUERY);
    node.transformations[0].enabled = false;
    assert!(!node_reads_clock(&node));

    let validation = seaglass_types::pipeline::Validation {
        enabled: true,
        expression: Some(CURRENT_DATE_EXPRESSION.to_string()),
        ..Default::default()
    };
    node.validations = vec![validation];
    assert!(node_reads_clock(&node));
}
