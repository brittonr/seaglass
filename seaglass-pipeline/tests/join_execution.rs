#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Integration tests for Join pipelines.
//!
//! Tests the full executor path: build Pipeline with source nodes, wire up
//! join_source, execute, verify output row counts and column presence.

use chrono::{TimeZone, Utc};
use polars::prelude::*;
use seaglass_dataframe_model::shared_df::IntoSharedDataFrame;
use seaglass_pipeline::cache::port::CacheCapability;
use seaglass_pipeline::executor::{
    execute_nodes_in_order_at, execute_pipeline_with_options, preflight_pipeline_with_options,
    ExecutionOptions,
};
use seaglass_types::pipeline::input_source::InputSource;
use seaglass_types::pipeline::node::Node;
use seaglass_types::pipeline::pipeline::Pipeline;
use seaglass_types::pipeline::transformation::Transformation;
use std::collections::HashMap;

const ROW_COUNT_THREE: usize = 3;
const CROSS_JOIN_ROW_COUNT: usize = 9;
const TRANSFORMATION_INDEX_ZERO: u32 = 0;
const JOIN_PARAMETER_COUNT: usize = 4;
const CROSS_JOIN_PARAMETER_COUNT: usize = 2;
const FIRST_ROW_INDEX: usize = 0;

const COLUMN_ID: &str = "id";
const COLUMN_NAME: &str = "name";
const COLUMN_REGION: &str = "region";
const COLUMN_DEPARTMENT: &str = "dept";
const COLUMN_VALUE: &str = "value";
const COLUMN_NAME_RIGHT: &str = "name_right";

const NODE_LEFT_ID: &str = "node_left";
const NODE_RIGHT_ID: &str = "node_right";
const NODE_JOIN_ID: &str = "node_join";
const NODE_DOWNSTREAM_ID: &str = "node_downstream";
const NODE_SOURCE_ID: &str = "node_src";
const NODE_MISSING_ID: &str = "node_nonexistent";

const NODE_LEFT_NAME: &str = "Left";
const NODE_RIGHT_NAME: &str = "Right";
const NODE_JOIN_NAME: &str = "Joined";
const NODE_CROSS_NAME: &str = "Cross";
const NODE_DOWNSTREAM_NAME: &str = "PostJoin";
const NODE_SOURCE_NAME: &str = "Source";
const NODE_BAD_JOIN_NAME: &str = "BadJoin";
const NODE_BAD_MIX_NAME: &str = "BadMix";
const NODE_BAD_REF_NAME: &str = "BadRef";
const NODE_CUSTOMERS_NAME: &str = "Customers";
const NODE_ORDERS_NAME: &str = "Orders";

const TRANSFORMATION_JOIN: &str = "Join";
const TRANSFORMATION_UPPERCASE: &str = "UpperCase";
const WILDCARD_COLUMN: &str = "*";
const JOIN_TEST_DESCRIPTION: &str = "join test";
const CROSS_JOIN_DESCRIPTION: &str = "cross join";
const GENERIC_TEST_DESCRIPTION: &str = "test";
const SUFFIX_RIGHT: &str = "_right";

const JOIN_TYPE_INNER: &str = "inner";
const JOIN_TYPE_LEFT: &str = "left";
const JOIN_TYPE_RIGHT: &str = "right";
const JOIN_TYPE_FULL: &str = "full";
const JOIN_TYPE_CROSS: &str = "cross";

const JSON_ID_ARRAY: &str = r#"["id"]"#;
const JSON_REGION_DEPARTMENT_ARRAY: &str = r#"["region","dept"]"#;

const CUSTOMER_IDS: [i32; ROW_COUNT_THREE] = [1, 2, 3];
const CUSTOMER_NAMES: [&str; ROW_COUNT_THREE] = ["Alice", "Bob", "Charlie"];
const REGION_VALUES: [&str; ROW_COUNT_THREE] = ["US", "US", "EU"];
const DEPARTMENT_VALUES: [&str; ROW_COUNT_THREE] = ["Sales", "IT", "Sales"];
const MULTI_KEY_VALUES: [i32; ROW_COUNT_THREE] = [10, 20, 30];

#[derive(Clone, Copy)]
struct SourceNodeSpec<'a> {
    id: &'a str,
    name: &'a str,
}

#[derive(Clone, Copy)]
struct JoinTransformSpec<'a> {
    join_type: &'a str,
    left_on: &'a str,
    right_on: &'a str,
}

#[derive(Clone, Copy)]
struct TransformSpec<'a> {
    type_name: &'a str,
    column: &'a str,
}

#[derive(Clone, Copy)]
struct NodeOutputRequest<'a> {
    id: &'a str,
    context: &'a str,
}

fn ok_or_return<T, E: std::fmt::Debug>(result: Result<T, E>, context: &str) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(error) => {
            assert!(false, "{context}: {error:?}");
            None
        }
    }
}

fn some_or_return<T>(value: Option<T>, context: &str) -> Option<T> {
    match value {
        Some(present) => Some(present),
        None => {
            assert!(false, "{context}");
            None
        }
    }
}

fn test_options() -> ExecutionOptions {
    ExecutionOptions {
        skip_unchanged: false,
        verbose: false,
        enable_cache: false,
        cache: Default::default(),
        enable_streaming: false,
        streaming_config: None,
        track_memory: false,
        enable_type_inference: false,
        dry_run: false,
        enable_memory_budget: false,
        memory_budget_mb: None,
        max_output_rows: None,
        max_output_estimated_bytes: None,
        enable_parallel: false,
        parallel_config: None,
        fully_lazy_execution: false,
        allow_output_overwrite: false,
        input_load_policy: None,
        execution_timestamp: None,
        execution_facts: None,
        require_explicit_execution_timestamp: false,
        extension_policy: Default::default(),
        provider_host: None,
    }
}

fn customers_df() -> Option<DataFrame> {
    ok_or_return(
        DataFrame::new(
            ROW_COUNT_THREE,
            vec![
                Column::new(COLUMN_ID.into(), &CUSTOMER_IDS),
                Column::new(COLUMN_NAME.into(), &CUSTOMER_NAMES),
            ],
        ),
        "customers dataframe should build",
    )
}

fn multi_key_df() -> Option<DataFrame> {
    ok_or_return(
        DataFrame::new(
            ROW_COUNT_THREE,
            vec![
                Column::new(COLUMN_REGION.into(), &REGION_VALUES),
                Column::new(COLUMN_DEPARTMENT.into(), &DEPARTMENT_VALUES),
                Column::new(COLUMN_VALUE.into(), &MULTI_KEY_VALUES),
            ],
        ),
        "multi-key dataframe should build",
    )
}

fn pipeline_with_original(dataframe: DataFrame) -> Pipeline {
    let mut pipeline = Pipeline::new();
    pipeline.original_df = dataframe.into_shared();
    pipeline.file_loaded = true;
    pipeline
}

fn source_node(spec: SourceNodeSpec<'_>) -> Node {
    let mut node = Node::new((spec.id).try_into().expect("valid fixture ID"), spec.name);
    node.input_source = InputSource::Original;
    node
}

fn make_join_transform(spec: JoinTransformSpec<'_>) -> Transformation {
    let mut transformation =
        Transformation::new(TRANSFORMATION_JOIN, WILDCARD_COLUMN, JOIN_TEST_DESCRIPTION);
    transformation.enabled = true;
    transformation.index = TRANSFORMATION_INDEX_ZERO;

    let mut params = HashMap::with_capacity(JOIN_PARAMETER_COUNT);
    params.insert("join_type".to_string(), spec.join_type.to_string());
    params.insert("left_on".to_string(), spec.left_on.to_string());
    params.insert("right_on".to_string(), spec.right_on.to_string());
    params.insert("suffix".to_string(), SUFFIX_RIGHT.to_string());
    transformation.params = Some(params);
    transformation
}

fn cross_join_transform() -> Transformation {
    let mut transformation =
        Transformation::new(TRANSFORMATION_JOIN, WILDCARD_COLUMN, CROSS_JOIN_DESCRIPTION);
    transformation.enabled = true;
    transformation.index = TRANSFORMATION_INDEX_ZERO;

    let mut params = HashMap::with_capacity(CROSS_JOIN_PARAMETER_COUNT);
    params.insert("join_type".to_string(), JOIN_TYPE_CROSS.to_string());
    params.insert("suffix".to_string(), SUFFIX_RIGHT.to_string());
    transformation.params = Some(params);
    transformation
}

fn make_transform(spec: TransformSpec<'_>) -> Transformation {
    let mut transformation =
        Transformation::new(spec.type_name, spec.column, GENERIC_TEST_DESCRIPTION);
    transformation.enabled = true;
    transformation.index = TRANSFORMATION_INDEX_ZERO;
    transformation
}

fn make_two_source_pipeline(join_type: &str) -> Option<Pipeline> {
    debug_assert_ne!(join_type.len(), 0, "join type must be configured");
    debug_assert_ne!(JSON_ID_ARRAY.len(), 0, "join key list must be configured");
    let customers = customers_df()?;
    let mut pipeline = pipeline_with_original(customers);

    let node_left = source_node(SourceNodeSpec {
        id: NODE_LEFT_ID,
        name: NODE_CUSTOMERS_NAME,
    });
    let node_right = source_node(SourceNodeSpec {
        id: NODE_RIGHT_ID,
        name: NODE_ORDERS_NAME,
    });

    let mut node_join = Node::new(
        (NODE_JOIN_ID).try_into().expect("valid fixture ID"),
        NODE_JOIN_NAME,
    );
    node_join.input_source = InputSource::Node(
        (NODE_LEFT_ID.to_string())
            .try_into()
            .expect("valid fixture ID"),
    );
    node_join.join_source = Some(InputSource::Node(
        (NODE_RIGHT_ID.to_string())
            .try_into()
            .expect("valid fixture ID"),
    ));
    node_join.transformations = vec![make_join_transform(JoinTransformSpec {
        join_type,
        left_on: JSON_ID_ARRAY,
        right_on: JSON_ID_ARRAY,
    })];

    pipeline.pipeline = vec![node_left, node_right, node_join];
    Some(pipeline)
}

fn run_pipeline(pipeline: &mut Pipeline, context: &str) {
    let result = execute_pipeline_with_options(pipeline, None, test_options());
    assert!(result.is_ok(), "{context}: {:?}", result.as_ref().err());
}

fn error_text_for_failed_join(pipeline: &mut Pipeline, context: &str) -> Option<String> {
    match execute_pipeline_with_options(pipeline, None, test_options()) {
        Ok(_) => {
            assert!(false, "{context}");
            None
        }
        Err(error) => Some(error.to_string()),
    }
}

fn node_output<'a>(
    pipeline: &'a Pipeline,
    request: NodeOutputRequest<'_>,
) -> Option<&'a DataFrame> {
    let node = some_or_return(pipeline.get_node_by_id(request.id), request.context)?;
    some_or_return(node.output_df.as_deref(), request.context)
}

fn string_cell<'a>(
    dataframe: &'a DataFrame,
    column_name: &str,
    row_index: usize,
    context: &str,
) -> Option<&'a str> {
    let column = ok_or_return(dataframe.column(column_name), context)?;
    let strings = ok_or_return(column.str(), context)?;
    some_or_return(strings.get(row_index), context)
}

#[test]
fn join_inner_same_source() {
    let Some(mut pipeline) = make_two_source_pipeline(JOIN_TYPE_INNER) else {
        return;
    };

    run_pipeline(&mut pipeline, "inner join pipeline should execute");

    let Some(output) = node_output(
        &pipeline,
        NodeOutputRequest {
            id: NODE_JOIN_ID,
            context: "join node should produce output",
        },
    ) else {
        return;
    };
    assert_eq!(output.height(), ROW_COUNT_THREE);
    assert!(output.column(COLUMN_ID).is_ok(), "should have id column");
    assert!(
        output.column(COLUMN_NAME).is_ok(),
        "should have name column"
    );
    assert!(
        output.column(COLUMN_NAME_RIGHT).is_ok(),
        "should have suffixed right-side name column"
    );
}

#[test]
fn join_left_preserves_all_left_rows() {
    let Some(mut pipeline) = make_two_source_pipeline(JOIN_TYPE_LEFT) else {
        return;
    };

    run_pipeline(&mut pipeline, "left join pipeline should execute");

    let Some(output) = node_output(
        &pipeline,
        NodeOutputRequest {
            id: NODE_JOIN_ID,
            context: "left join should produce output",
        },
    ) else {
        return;
    };
    assert_eq!(output.height(), ROW_COUNT_THREE);
}

#[test]
fn join_right_preserves_all_right_rows() {
    let Some(mut pipeline) = make_two_source_pipeline(JOIN_TYPE_RIGHT) else {
        return;
    };

    run_pipeline(&mut pipeline, "right join pipeline should execute");

    let Some(output) = node_output(
        &pipeline,
        NodeOutputRequest {
            id: NODE_JOIN_ID,
            context: "right join should produce output",
        },
    ) else {
        return;
    };
    assert_eq!(output.height(), ROW_COUNT_THREE);
}

#[test]
fn join_full_outer() {
    let Some(mut pipeline) = make_two_source_pipeline(JOIN_TYPE_FULL) else {
        return;
    };

    run_pipeline(&mut pipeline, "full join pipeline should execute");

    let Some(output) = node_output(
        &pipeline,
        NodeOutputRequest {
            id: NODE_JOIN_ID,
            context: "full join should produce output",
        },
    ) else {
        return;
    };
    assert_eq!(output.height(), ROW_COUNT_THREE);
}

#[test]
fn join_cross_cartesian_product() {
    debug_assert_eq!(
        CROSS_JOIN_ROW_COUNT,
        ROW_COUNT_THREE.saturating_mul(ROW_COUNT_THREE),
        "cross join expectation must match source cardinalities"
    );
    let Some(customers) = customers_df() else {
        return;
    };
    let mut pipeline = pipeline_with_original(customers);

    let node_left = source_node(SourceNodeSpec {
        id: NODE_LEFT_ID,
        name: NODE_LEFT_NAME,
    });
    let node_right = source_node(SourceNodeSpec {
        id: NODE_RIGHT_ID,
        name: NODE_RIGHT_NAME,
    });

    let mut node_join = Node::new(
        (NODE_JOIN_ID).try_into().expect("valid fixture ID"),
        NODE_CROSS_NAME,
    );
    node_join.input_source = InputSource::Node(
        (NODE_LEFT_ID.to_string())
            .try_into()
            .expect("valid fixture ID"),
    );
    node_join.join_source = Some(InputSource::Node(
        (NODE_RIGHT_ID.to_string())
            .try_into()
            .expect("valid fixture ID"),
    ));
    node_join.transformations = vec![cross_join_transform()];

    pipeline.pipeline = vec![node_left, node_right, node_join];

    run_pipeline(&mut pipeline, "cross join pipeline should execute");

    let Some(output) = node_output(
        &pipeline,
        NodeOutputRequest {
            id: NODE_JOIN_ID,
            context: "cross join should produce output",
        },
    ) else {
        return;
    };
    assert_eq!(output.height(), CROSS_JOIN_ROW_COUNT);
}

#[test]
fn join_multi_key() {
    debug_assert_ne!(
        JSON_REGION_DEPARTMENT_ARRAY.len(),
        0,
        "multi-key join keys must be configured"
    );
    let Some(dataframe) = multi_key_df() else {
        return;
    };
    let mut pipeline = pipeline_with_original(dataframe);

    let node_left = source_node(SourceNodeSpec {
        id: NODE_LEFT_ID,
        name: NODE_LEFT_NAME,
    });
    let node_right = source_node(SourceNodeSpec {
        id: NODE_RIGHT_ID,
        name: NODE_RIGHT_NAME,
    });

    let mut node_join = Node::new(
        (NODE_JOIN_ID).try_into().expect("valid fixture ID"),
        NODE_JOIN_NAME,
    );
    node_join.input_source = InputSource::Node(
        (NODE_LEFT_ID.to_string())
            .try_into()
            .expect("valid fixture ID"),
    );
    node_join.join_source = Some(InputSource::Node(
        (NODE_RIGHT_ID.to_string())
            .try_into()
            .expect("valid fixture ID"),
    ));
    node_join.transformations = vec![make_join_transform(JoinTransformSpec {
        join_type: JOIN_TYPE_INNER,
        left_on: JSON_REGION_DEPARTMENT_ARRAY,
        right_on: JSON_REGION_DEPARTMENT_ARRAY,
    })];

    pipeline.pipeline = vec![node_left, node_right, node_join];

    run_pipeline(&mut pipeline, "multi-key join pipeline should execute");

    let Some(output) = node_output(
        &pipeline,
        NodeOutputRequest {
            id: NODE_JOIN_ID,
            context: "multi-key join should produce output",
        },
    ) else {
        return;
    };
    assert_eq!(output.height(), ROW_COUNT_THREE);
}

#[test]
fn join_then_downstream_transform() {
    let Some(mut pipeline) = make_two_source_pipeline(JOIN_TYPE_INNER) else {
        return;
    };

    let mut node_downstream = Node::new(
        (NODE_DOWNSTREAM_ID).try_into().expect("valid fixture ID"),
        NODE_DOWNSTREAM_NAME,
    );
    node_downstream.input_source = InputSource::Node(
        (NODE_JOIN_ID.to_string())
            .try_into()
            .expect("valid fixture ID"),
    );
    node_downstream.transformations = vec![make_transform(TransformSpec {
        type_name: TRANSFORMATION_UPPERCASE,
        column: COLUMN_NAME,
    })];

    pipeline.pipeline.push(node_downstream);

    run_pipeline(&mut pipeline, "downstream join pipeline should execute");

    let Some(output) = node_output(
        &pipeline,
        NodeOutputRequest {
            id: NODE_DOWNSTREAM_ID,
            context: "downstream node should produce output",
        },
    ) else {
        return;
    };
    assert_eq!(output.height(), ROW_COUNT_THREE);

    let Some(first_name) = string_cell(
        output,
        COLUMN_NAME,
        FIRST_ROW_INDEX,
        "downstream output should contain first uppercase name",
    ) else {
        return;
    };
    assert_eq!(first_name, first_name.to_uppercase());
}

#[test]
fn disabled_join_does_not_resolve_or_validate_unused_right_source() {
    let mut pipeline = make_two_source_pipeline(JOIN_TYPE_INNER).expect("valid source data");
    let joined = pipeline.get_node_by_id_mut(NODE_JOIN_ID).unwrap();
    joined.join_source = Some(InputSource::Node(NODE_MISSING_ID.try_into().unwrap()));
    joined.transformations[0].enabled = false;
    joined.transformations.push(make_transform(TransformSpec {
        type_name: TRANSFORMATION_UPPERCASE,
        column: COLUMN_NAME,
    }));

    let mut legacy = pipeline.clone();
    execute_pipeline_with_options(&mut pipeline, None, test_options())
        .expect("production executor must ignore disabled right input");
    let output = pipeline
        .get_node_by_id(NODE_JOIN_ID)
        .unwrap()
        .output_df
        .as_ref()
        .unwrap();
    assert_eq!(
        output.column(COLUMN_NAME).unwrap().str().unwrap().get(0),
        Some("ALICE")
    );
    assert!(output.column(COLUMN_NAME_RIGHT).is_err());

    execute_nodes_in_order_at(
        &mut legacy,
        &mut HashMap::new(),
        &CacheCapability::disabled(),
        &mut None,
        &test_options(),
        Utc.with_ymd_and_hms(2024, 1, 2, 3, 4, 5).single().unwrap(),
    )
    .expect("native DAG executor must ignore disabled right input");
    let output = legacy
        .get_node_by_id(NODE_JOIN_ID)
        .unwrap()
        .output_df
        .as_ref()
        .unwrap();
    assert_eq!(
        output.column(COLUMN_NAME).unwrap().str().unwrap().get(0),
        Some("ALICE")
    );

    let joined = pipeline.get_node_by_id_mut(NODE_JOIN_ID).unwrap();
    joined.transformations[0].enabled = true;
    joined.transformations[1].enabled = false;
    let error = execute_pipeline_with_options(&mut pipeline, None, test_options())
        .expect_err("enabled Join must reject the missing right source");
    assert!(error.to_string().contains(NODE_MISSING_ID), "{error}");

    pipeline
        .get_node_by_id_mut(NODE_JOIN_ID)
        .unwrap()
        .join_source = Some(InputSource::Node(NODE_RIGHT_ID.try_into().unwrap()));
    execute_pipeline_with_options(&mut pipeline, None, test_options())
        .expect("restored right source must execute Join");
    let output = pipeline
        .get_node_by_id(NODE_JOIN_ID)
        .unwrap()
        .output_df
        .as_ref()
        .unwrap();
    assert_eq!(output.height(), ROW_COUNT_THREE);
    assert_eq!(
        output
            .column(COLUMN_NAME_RIGHT)
            .unwrap()
            .str()
            .unwrap()
            .get(0),
        Some("Alice")
    );
}

#[test]
fn join_missing_join_source_errors() {
    debug_assert_ne!(NODE_SOURCE_ID.len(), 0, "source node id must be configured");
    let Some(customers) = customers_df() else {
        return;
    };
    let mut pipeline = pipeline_with_original(customers);

    let node_source = source_node(SourceNodeSpec {
        id: NODE_SOURCE_ID,
        name: NODE_SOURCE_NAME,
    });

    let mut node_join = Node::new(
        (NODE_JOIN_ID).try_into().expect("valid fixture ID"),
        NODE_BAD_JOIN_NAME,
    );
    node_join.input_source = InputSource::Node(
        (NODE_SOURCE_ID.to_string())
            .try_into()
            .expect("valid fixture ID"),
    );
    node_join.join_source = None;
    node_join.transformations = vec![make_join_transform(JoinTransformSpec {
        join_type: JOIN_TYPE_INNER,
        left_on: JSON_ID_ARRAY,
        right_on: JSON_ID_ARRAY,
    })];

    pipeline.pipeline = vec![node_source, node_join];

    let Some(error_text) =
        error_text_for_failed_join(&mut pipeline, "join without join_source should fail")
    else {
        return;
    };
    let has_join_lowercase = error_text.contains("join");
    let has_join_uppercase = error_text.contains("Join");
    let has_join_source = error_text.contains("join_source");
    let has_join_context = has_join_lowercase || has_join_uppercase || has_join_source;
    assert!(
        has_join_context,
        "Error should mention join context: {error_text}"
    );
}

#[test]
fn join_must_be_sole_transform() {
    debug_assert_ne!(
        TRANSFORMATION_UPPERCASE.len(),
        0,
        "second transform must be configured"
    );
    let Some(customers) = customers_df() else {
        return;
    };
    let mut pipeline = pipeline_with_original(customers);

    let node_source = source_node(SourceNodeSpec {
        id: NODE_SOURCE_ID,
        name: NODE_SOURCE_NAME,
    });
    let node_right = source_node(SourceNodeSpec {
        id: NODE_RIGHT_ID,
        name: NODE_RIGHT_NAME,
    });

    let mut node_join = Node::new(
        (NODE_JOIN_ID).try_into().expect("valid fixture ID"),
        NODE_BAD_MIX_NAME,
    );
    node_join.input_source = InputSource::Node(
        (NODE_SOURCE_ID.to_string())
            .try_into()
            .expect("valid fixture ID"),
    );
    node_join.join_source = Some(InputSource::Node(
        (NODE_RIGHT_ID.to_string())
            .try_into()
            .expect("valid fixture ID"),
    ));
    node_join.transformations = vec![
        make_join_transform(JoinTransformSpec {
            join_type: JOIN_TYPE_INNER,
            left_on: JSON_ID_ARRAY,
            right_on: JSON_ID_ARRAY,
        }),
        make_transform(TransformSpec {
            type_name: TRANSFORMATION_UPPERCASE,
            column: COLUMN_NAME,
        }),
    ];

    pipeline.pipeline = vec![node_source, node_right, node_join];

    let Some(error_text) = error_text_for_failed_join(
        &mut pipeline,
        "join mixed with another transform should fail",
    ) else {
        return;
    };
    assert!(
        error_text.contains("Join must be the only transformation"),
        "Error should say Join must be sole: {error_text}"
    );
}

#[test]
fn join_sole_transform_passes() {
    let Some(mut pipeline) = make_two_source_pipeline(JOIN_TYPE_INNER) else {
        return;
    };

    run_pipeline(
        &mut pipeline,
        "single join transform should validate and execute",
    );
}

#[test]
fn join_export_fails_public_preflight_and_execution_without_publishing() {
    let directory = tempfile::Builder::new()
        .prefix(".public-join-export-")
        .tempdir_in(".")
        .unwrap();
    let artifact = directory.path().join("joined.csv");
    let relative_dir = directory.path().file_name().unwrap().to_string_lossy();
    let mut export = Transformation::new("Export", "*", "join export");
    export.params = Some(HashMap::from([
        (
            "output_path".to_string(),
            format!("{relative_dir}/joined.csv"),
        ),
        ("format".to_string(), "csv".to_string()),
        ("csv_delimiter".to_string(), "comma".to_string()),
    ]));
    for export_first in [false, true] {
        let mut pipeline = make_two_source_pipeline(JOIN_TYPE_INNER).unwrap();
        if export_first {
            pipeline
                .pipeline
                .last_mut()
                .unwrap()
                .transformations
                .insert(0, export.clone());
        } else {
            pipeline
                .pipeline
                .last_mut()
                .unwrap()
                .transformations
                .push(export.clone());
        }
        let preflight = preflight_pipeline_with_options(&mut pipeline, false, test_options())
            .expect_err("preflight must reject an Export skipped by Join");
        assert!(
            preflight
                .to_string()
                .contains("Join must be the only transformation"),
            "{preflight}"
        );
        assert!(!artifact.exists(), "preflight must not publish the Export");

        let execution = execute_pipeline_with_options(&mut pipeline, None, test_options())
            .expect_err("execution must reject an Export skipped by Join");
        assert!(
            execution
                .to_string()
                .contains("Join must be the only transformation"),
            "{execution}"
        );
        assert!(
            !artifact.exists(),
            "failed execution must not publish the Export"
        );
    }
}

#[test]
fn join_source_nonexistent_node_errors() {
    debug_assert!(
        NODE_SOURCE_ID != NODE_MISSING_ID,
        "missing node id must not alias source"
    );
    let Some(customers) = customers_df() else {
        return;
    };
    let mut pipeline = pipeline_with_original(customers);

    let node_source = source_node(SourceNodeSpec {
        id: NODE_SOURCE_ID,
        name: NODE_SOURCE_NAME,
    });

    let mut node_join = Node::new(
        (NODE_JOIN_ID).try_into().expect("valid fixture ID"),
        NODE_BAD_REF_NAME,
    );
    node_join.input_source = InputSource::Node(
        (NODE_SOURCE_ID.to_string())
            .try_into()
            .expect("valid fixture ID"),
    );
    node_join.join_source = Some(InputSource::Node(
        (NODE_MISSING_ID.to_string())
            .try_into()
            .expect("valid fixture ID"),
    ));
    node_join.transformations = vec![make_join_transform(JoinTransformSpec {
        join_type: JOIN_TYPE_INNER,
        left_on: JSON_ID_ARRAY,
        right_on: JSON_ID_ARRAY,
    })];

    pipeline.pipeline = vec![node_source, node_join];

    let failed_result = execute_pipeline_with_options(&mut pipeline, None, test_options());
    assert!(
        failed_result.is_err(),
        "join_source referencing a missing node should fail"
    );
}

fn unmatched_join_pipeline() -> Pipeline {
    let mut pipeline = pipeline_with_original(
        df!(
            "id" => [1i32, 2, 3, 4],
            "name" => ["Alice", "Bob", "Carol", "Dave"],
            "age" => [30i64, 17, 25, 15]
        )
        .expect("join input should build"),
    );
    let primary = source_node(SourceNodeSpec {
        id: NODE_LEFT_ID,
        name: NODE_LEFT_NAME,
    });
    let mut split = source_node(SourceNodeSpec {
        id: NODE_RIGHT_ID,
        name: NODE_RIGHT_NAME,
    });
    let mut transformation = Transformation::new("ConditionalSplit", "*", "split adults");
    transformation.params = Some(HashMap::from([(
        "where_clause".to_string(),
        "age >= 18".to_string(),
    )]));
    split.transformations.push(transformation);
    let mut join = Node::new(
        NODE_JOIN_ID.try_into().expect("valid fixture ID"),
        NODE_JOIN_NAME,
    );
    join.input_source = InputSource::Node(NODE_LEFT_ID.try_into().expect("valid fixture ID"));
    join.join_source = Some(InputSource::NodeUnmatched(
        NODE_RIGHT_ID.try_into().expect("valid fixture ID"),
    ));
    join.transformations = vec![make_join_transform(JoinTransformSpec {
        join_type: JOIN_TYPE_INNER,
        left_on: JSON_ID_ARRAY,
        right_on: JSON_ID_ARRAY,
    })];
    pipeline.pipeline = vec![primary, split, join];
    pipeline
}

fn assert_join_uses_unmatched_rows(pipeline: &Pipeline) {
    let split = pipeline
        .get_node_by_id(NODE_RIGHT_ID)
        .expect("split node exists");
    let matched = split
        .output_df
        .as_ref()
        .expect("matched split output exists");
    let unmatched = split
        .split_unmatched_df
        .as_ref()
        .expect("unmatched split output exists");
    assert_eq!(
        matched.column("id").unwrap().i32().unwrap().to_vec(),
        vec![Some(1), Some(3)]
    );
    assert_eq!(
        unmatched.column("id").unwrap().i32().unwrap().to_vec(),
        vec![Some(2), Some(4)]
    );

    let joined = pipeline
        .get_node_by_id(NODE_JOIN_ID)
        .and_then(|node| node.output_df.as_ref())
        .expect("join output exists");
    let mut ids = joined.column("id").unwrap().i32().unwrap().to_vec();
    ids.sort();
    assert_eq!(ids, vec![Some(2), Some(4)]);
    let names_column = joined.column(COLUMN_NAME_RIGHT).unwrap();
    let names_column = names_column.str().unwrap();
    let mut names = (0..joined.height())
        .map(|row| names_column.get(row))
        .collect::<Vec<_>>();
    names.sort();
    assert_eq!(names, vec![Some("Bob"), Some("Dave")]);
}

#[test]
fn unmatched_split_output_is_joined_by_production_executor() {
    let mut pipeline = unmatched_join_pipeline();
    execute_pipeline_with_options(&mut pipeline, None, test_options())
        .expect("production join should consume unmatched split output");
    assert_join_uses_unmatched_rows(&pipeline);
}

#[test]
fn unmatched_split_output_is_joined_by_public_dag_executor() {
    let mut pipeline = unmatched_join_pipeline();
    let mut outputs = HashMap::new();
    execute_nodes_in_order_at(
        &mut pipeline,
        &mut outputs,
        &CacheCapability::disabled(),
        &mut None,
        &test_options(),
        Utc.with_ymd_and_hms(2024, 1, 2, 3, 4, 5).single().unwrap(),
    )
    .expect("DAG join should consume unmatched split output");
    assert_join_uses_unmatched_rows(&pipeline);
}

#[test]
fn disabling_split_does_not_reuse_prior_unmatched_join_rows() {
    let mut pipeline = unmatched_join_pipeline();
    let mut outputs = HashMap::new();
    let cache = CacheCapability::disabled();
    let timestamp = Utc.with_ymd_and_hms(2024, 1, 2, 3, 4, 5).single().unwrap();
    execute_nodes_in_order_at(
        &mut pipeline,
        &mut outputs,
        &cache,
        &mut None,
        &test_options(),
        timestamp,
    )
    .expect("initial split should execute");
    assert!(pipeline.pipeline[1].split_unmatched_df.is_some());

    pipeline.pipeline[1].transformations[0].enabled = false;
    pipeline.pipeline[1].mark_dirty();
    pipeline.pipeline[2].mark_dirty();
    let error = execute_nodes_in_order_at(
        &mut pipeline,
        &mut outputs,
        &cache,
        &mut None,
        &test_options(),
        timestamp,
    )
    .expect_err("disabled split must not provide stale unmatched rows for join");
    assert!(
        error.to_string().contains("no split unmatched output"),
        "{error}"
    );
    assert_eq!(
        pipeline.pipeline[1].output_df.as_ref().unwrap().height(),
        4,
        "disabled split must be re-executed against all rows"
    );
    assert!(
        pipeline.pipeline[1].split_unmatched_df.is_none(),
        "the no-split execution must clear its previous branch"
    );
}
