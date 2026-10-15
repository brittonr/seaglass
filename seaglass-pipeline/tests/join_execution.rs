#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Integration tests for Join pipelines.
//!
//! Tests the full executor path: build Pipeline with source nodes, wire up
//! join_source, execute, verify output row counts and column presence.

use polars::prelude::*;
use seaglass_dataframe_model::shared_df::IntoSharedDataFrame;
use seaglass_pipeline::executor::{execute_pipeline_with_options, ExecutionOptions};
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
    let mut node = Node::new(spec.id, spec.name);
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
    debug_assert!(!join_type.is_empty(), "join type must be configured");
    debug_assert!(
        !JSON_ID_ARRAY.is_empty(),
        "join key list must be configured"
    );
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

    let mut node_join = Node::new(NODE_JOIN_ID, NODE_JOIN_NAME);
    node_join.input_source = InputSource::Node(NODE_LEFT_ID.to_string());
    node_join.join_source = Some(InputSource::Node(NODE_RIGHT_ID.to_string()));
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

    let mut node_join = Node::new(NODE_JOIN_ID, NODE_CROSS_NAME);
    node_join.input_source = InputSource::Node(NODE_LEFT_ID.to_string());
    node_join.join_source = Some(InputSource::Node(NODE_RIGHT_ID.to_string()));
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
    debug_assert!(
        !JSON_REGION_DEPARTMENT_ARRAY.is_empty(),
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

    let mut node_join = Node::new(NODE_JOIN_ID, NODE_JOIN_NAME);
    node_join.input_source = InputSource::Node(NODE_LEFT_ID.to_string());
    node_join.join_source = Some(InputSource::Node(NODE_RIGHT_ID.to_string()));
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

    let mut node_downstream = Node::new(NODE_DOWNSTREAM_ID, NODE_DOWNSTREAM_NAME);
    node_downstream.input_source = InputSource::Node(NODE_JOIN_ID.to_string());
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
fn join_missing_join_source_errors() {
    debug_assert!(
        !NODE_SOURCE_ID.is_empty(),
        "source node id must be configured"
    );
    let Some(customers) = customers_df() else {
        return;
    };
    let mut pipeline = pipeline_with_original(customers);

    let node_source = source_node(SourceNodeSpec {
        id: NODE_SOURCE_ID,
        name: NODE_SOURCE_NAME,
    });

    let mut node_join = Node::new(NODE_JOIN_ID, NODE_BAD_JOIN_NAME);
    node_join.input_source = InputSource::Node(NODE_SOURCE_ID.to_string());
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
    debug_assert!(
        !TRANSFORMATION_UPPERCASE.is_empty(),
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

    let mut node_join = Node::new(NODE_JOIN_ID, NODE_BAD_MIX_NAME);
    node_join.input_source = InputSource::Node(NODE_SOURCE_ID.to_string());
    node_join.join_source = Some(InputSource::Node(NODE_RIGHT_ID.to_string()));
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

    let mut node_join = Node::new(NODE_JOIN_ID, NODE_BAD_REF_NAME);
    node_join.input_source = InputSource::Node(NODE_SOURCE_ID.to_string());
    node_join.join_source = Some(InputSource::Node(NODE_MISSING_ID.to_string()));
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
