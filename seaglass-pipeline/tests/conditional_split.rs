#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Integration tests for ConditionalSplit and fan-out pipelines.

use polars::prelude::*;
use seaglass_dataframe_model::shared_df::IntoSharedDataFrame;
use seaglass_pipeline::executor::{
    dag_traversal::get_node_input_dataframe, execute_pipeline_with_options, ExecutionOptions,
    ExecutorError,
};
use seaglass_types::pipeline::input_source::InputSource;
use seaglass_types::pipeline::node::Node;
use seaglass_types::pipeline::pipeline::Pipeline;
use seaglass_types::pipeline::transformation::Transformation;
use std::collections::HashMap;

const ROW_COUNT_FOUR: usize = 4;
const MATCHED_ROW_COUNT: usize = 2;
const UNMATCHED_ROW_COUNT: usize = 2;
const TRANSFORMATION_INDEX_ZERO: u32 = 0;
const CONDITIONAL_SPLIT_PARAMETER_COUNT: usize = 1;

const NODE_A_ID: &str = "node_a";
const NODE_B_ID: &str = "node_b";
const NODE_C_ID: &str = "node_c";
const NODE_BAD_REF_NAME: &str = "BadRef";
const NODE_SOURCE_NAME: &str = "Source";
const NODE_SPLITTER_NAME: &str = "Splitter";
const NODE_MATCHED_NAME: &str = "Matched";
const NODE_UNMATCHED_NAME: &str = "Unmatched";
const NODE_BRANCH_ONE_NAME: &str = "Branch1";
const NODE_BRANCH_TWO_NAME: &str = "Branch2";

const COLUMN_NAME: &str = "name";
const COLUMN_AGE: &str = "age";
const TRANSFORMATION_CONDITIONAL_SPLIT: &str = "ConditionalSplit";
const TRANSFORMATION_UPPERCASE: &str = "UpperCase";
const WILDCARD_COLUMN: &str = "*";
const PARAM_WHERE_CLAUSE: &str = "where_clause";
const SPLIT_DESCRIPTION: &str = "split test";
const GENERIC_TEST_DESCRIPTION: &str = "test";
const SPLIT_CONDITION_ADULTS: &str = "age >= 18";
const NAME_VALUES: [&str; ROW_COUNT_FOUR] = ["Alice", "Bob", "Carol", "Dave"];
const AGE_VALUES: [i64; ROW_COUNT_FOUR] = [30, 17, 25, 15];

struct SourceNodeSpec<'a> {
    node_id: &'a str,
    node_name: &'a str,
}

struct TransformSpec<'a> {
    type_name: &'a str,
    column: &'a str,
}

struct NodeOutputHeightSpec<'a> {
    node_id: &'a str,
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

fn test_dataframe() -> Option<DataFrame> {
    ok_or_return(
        DataFrame::new(
            ROW_COUNT_FOUR,
            vec![
                Column::new(COLUMN_NAME.into(), &NAME_VALUES),
                Column::new(COLUMN_AGE.into(), &AGE_VALUES),
            ],
        ),
        "conditional-split dataframe should build",
    )
}

fn pipeline_with_original() -> Option<Pipeline> {
    let dataframe = test_dataframe()?;
    let mut pipeline = Pipeline::new();
    pipeline.original_df = dataframe.into_shared();
    pipeline.file_loaded = true;
    Some(pipeline)
}

fn source_node(spec: SourceNodeSpec<'_>) -> Node {
    let mut node = Node::new(
        (spec.node_id).try_into().expect("valid fixture ID"),
        spec.node_name,
    );
    node.input_source = InputSource::Original;
    node
}

fn split_transform(condition: &str) -> Transformation {
    let mut transformation = Transformation::new(
        TRANSFORMATION_CONDITIONAL_SPLIT,
        WILDCARD_COLUMN,
        SPLIT_DESCRIPTION,
    );
    transformation.enabled = true;
    transformation.index = TRANSFORMATION_INDEX_ZERO;
    let mut params = HashMap::with_capacity(CONDITIONAL_SPLIT_PARAMETER_COUNT);
    params.insert(PARAM_WHERE_CLAUSE.to_string(), condition.to_string());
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

fn execute_pipeline_or_return(pipeline: &mut Pipeline, context: &str) {
    let result = execute_pipeline_with_options(pipeline, None, test_options());
    assert!(result.is_ok(), "{context}: {:?}", result.as_ref().err());
}

fn node_output_height(pipeline: &Pipeline, spec: NodeOutputHeightSpec<'_>) -> Option<usize> {
    let node = some_or_return(pipeline.get_node_by_id(spec.node_id), spec.context)?;
    let output = some_or_return(node.output_df.as_ref(), spec.context)?;
    Some(output.height())
}

fn split_pipeline_nodes() -> Vec<Node> {
    debug_assert_ne!(NODE_A_ID.len(), 0);
    debug_assert_ne!(SPLIT_CONDITION_ADULTS.len(), 0);

    let mut node_a = source_node(SourceNodeSpec {
        node_id: NODE_A_ID,
        node_name: NODE_SPLITTER_NAME,
    });
    node_a.transformations = vec![split_transform(SPLIT_CONDITION_ADULTS)];

    let mut node_b = Node::new(
        (NODE_B_ID).try_into().expect("valid fixture ID"),
        NODE_MATCHED_NAME,
    );
    node_b.input_source = InputSource::Node(
        (NODE_A_ID.to_string())
            .try_into()
            .expect("valid fixture ID"),
    );
    node_b.transformations = vec![make_transform(TransformSpec {
        type_name: TRANSFORMATION_UPPERCASE,
        column: COLUMN_NAME,
    })];

    let mut node_c = Node::new(
        (NODE_C_ID).try_into().expect("valid fixture ID"),
        NODE_UNMATCHED_NAME,
    );
    node_c.input_source = InputSource::NodeUnmatched(
        (NODE_A_ID.to_string())
            .try_into()
            .expect("valid fixture ID"),
    );
    node_c.transformations = vec![make_transform(TransformSpec {
        type_name: TRANSFORMATION_UPPERCASE,
        column: COLUMN_NAME,
    })];

    vec![node_a, node_b, node_c]
}

fn assert_splitter_outputs(pipeline: &Pipeline) -> Option<()> {
    let splitter_node = some_or_return(
        pipeline.get_node_by_id(NODE_A_ID),
        "splitter node should be present",
    )?;
    let matched_output = some_or_return(
        splitter_node.output_df.as_ref(),
        "splitter should expose matched output",
    )?;
    let unmatched_output = some_or_return(
        splitter_node.split_unmatched_df.as_ref(),
        "splitter should expose unmatched output",
    )?;

    assert_eq!(
        matched_output
            .height()
            .saturating_add(unmatched_output.height()),
        ROW_COUNT_FOUR,
        "split should preserve total row count"
    );
    assert_eq!(
        matched_output.height(),
        MATCHED_ROW_COUNT,
        "Alice and Carol should match age >= 18"
    );
    assert_eq!(
        unmatched_output.height(),
        UNMATCHED_ROW_COUNT,
        "Bob and Dave should fall into unmatched output"
    );
    Some(())
}

fn assert_split_branch_heights(pipeline: &Pipeline) -> Option<()> {
    let matched_branch_height = node_output_height(
        pipeline,
        NodeOutputHeightSpec {
            node_id: NODE_B_ID,
            context: "matched branch should produce output",
        },
    )?;
    let unmatched_branch_height = node_output_height(
        pipeline,
        NodeOutputHeightSpec {
            node_id: NODE_C_ID,
            context: "unmatched branch should produce output",
        },
    )?;

    assert_eq!(matched_branch_height, MATCHED_ROW_COUNT);
    assert_eq!(unmatched_branch_height, UNMATCHED_ROW_COUNT);
    Some(())
}

#[test]
fn split_pipeline_three_nodes() {
    let Some(mut pipeline) = pipeline_with_original() else {
        return;
    };

    pipeline.pipeline = split_pipeline_nodes();

    execute_pipeline_or_return(&mut pipeline, "split pipeline should execute");

    let Some(()) = assert_splitter_outputs(&pipeline) else {
        return;
    };
    let Some(()) = assert_split_branch_heights(&pipeline) else {
        return;
    };
}

#[test]
fn disabling_split_clears_previous_unmatched_output() {
    let Some(mut pipeline) = pipeline_with_original() else {
        return;
    };
    pipeline.pipeline = split_pipeline_nodes();
    pipeline.pipeline.pop();

    execute_pipeline_or_return(&mut pipeline, "enabled split should execute");
    let splitter = &pipeline.pipeline[0];
    assert_eq!(
        splitter.output_df.as_ref().map(|df| df.height()),
        Some(MATCHED_ROW_COUNT)
    );
    assert_eq!(
        splitter.split_unmatched_df.as_ref().map(|df| df.height()),
        Some(UNMATCHED_ROW_COUNT)
    );

    pipeline.pipeline[0].transformations[0].enabled = false;
    pipeline.pipeline[0].mark_dirty();
    execute_pipeline_or_return(&mut pipeline, "disabled split should execute");

    let splitter = &pipeline.pipeline[0];
    assert_eq!(
        splitter.output_df.as_ref().map(|df| df.height()),
        Some(ROW_COUNT_FOUR),
        "primary output should contain every row after disabling the split"
    );

    // Attach a consumer only after the successful rerun: production validation need not
    // accept a missing branch for the public resolver to reject it.
    let mut consumer = Node::new(
        (NODE_C_ID).try_into().expect("valid fixture ID"),
        NODE_UNMATCHED_NAME,
    );
    consumer.input_source = InputSource::NodeUnmatched(
        (NODE_A_ID.to_string())
            .try_into()
            .expect("valid fixture ID"),
    );
    let consumer_idx = pipeline.pipeline.len();
    pipeline.pipeline.push(consumer);
    assert!(
        matches!(
            get_node_input_dataframe(&pipeline, consumer_idx),
            Err(ExecutorError::NodeDependency(_))
        ),
        "a consumer must not read the previous run's unmatched rows"
    );
    assert!(
        pipeline.pipeline[0].split_unmatched_df.is_none(),
        "disabled split must not expose the previous run's unmatched rows"
    );
}

#[test]
fn fanout_without_split() {
    let Some(mut pipeline) = pipeline_with_original() else {
        return;
    };

    let mut node_a = source_node(SourceNodeSpec {
        node_id: NODE_A_ID,
        node_name: NODE_SOURCE_NAME,
    });
    node_a.transformations = vec![make_transform(TransformSpec {
        type_name: TRANSFORMATION_UPPERCASE,
        column: COLUMN_NAME,
    })];

    let mut node_b = Node::new(
        (NODE_B_ID).try_into().expect("valid fixture ID"),
        NODE_BRANCH_ONE_NAME,
    );
    node_b.input_source = InputSource::Node(
        (NODE_A_ID.to_string())
            .try_into()
            .expect("valid fixture ID"),
    );
    node_b.transformations = vec![make_transform(TransformSpec {
        type_name: TRANSFORMATION_UPPERCASE,
        column: COLUMN_NAME,
    })];

    let mut node_c = Node::new(
        (NODE_C_ID).try_into().expect("valid fixture ID"),
        NODE_BRANCH_TWO_NAME,
    );
    node_c.input_source = InputSource::Node(
        (NODE_A_ID.to_string())
            .try_into()
            .expect("valid fixture ID"),
    );
    node_c.transformations = vec![make_transform(TransformSpec {
        type_name: TRANSFORMATION_UPPERCASE,
        column: COLUMN_NAME,
    })];

    pipeline.pipeline = vec![node_a, node_b, node_c];

    execute_pipeline_or_return(&mut pipeline, "fanout pipeline should execute");

    let Some(source_height) = node_output_height(
        &pipeline,
        NodeOutputHeightSpec {
            node_id: NODE_A_ID,
            context: "source should produce output",
        },
    ) else {
        return;
    };
    let Some(branch_one_height) = node_output_height(
        &pipeline,
        NodeOutputHeightSpec {
            node_id: NODE_B_ID,
            context: "first branch should produce output",
        },
    ) else {
        return;
    };
    let Some(branch_two_height) = node_output_height(
        &pipeline,
        NodeOutputHeightSpec {
            node_id: NODE_C_ID,
            context: "second branch should produce output",
        },
    ) else {
        return;
    };

    assert_eq!(source_height, ROW_COUNT_FOUR);
    assert_eq!(branch_one_height, ROW_COUNT_FOUR);
    assert_eq!(branch_two_height, ROW_COUNT_FOUR);
}

#[test]
fn unmatched_ref_to_non_split_node_errors() {
    debug_assert_ne!(NODE_A_ID.len(), 0);

    let Some(mut pipeline) = pipeline_with_original() else {
        return;
    };

    let mut node_a = source_node(SourceNodeSpec {
        node_id: NODE_A_ID,
        node_name: NODE_SOURCE_NAME,
    });
    node_a.transformations = vec![make_transform(TransformSpec {
        type_name: TRANSFORMATION_UPPERCASE,
        column: COLUMN_NAME,
    })];

    let mut node_b = Node::new(
        (NODE_B_ID).try_into().expect("valid fixture ID"),
        NODE_BAD_REF_NAME,
    );
    node_b.input_source = InputSource::NodeUnmatched(
        (NODE_A_ID.to_string())
            .try_into()
            .expect("valid fixture ID"),
    );

    pipeline.pipeline = vec![node_a, node_b];

    let result = execute_pipeline_with_options(&mut pipeline, None, test_options());
    assert!(
        result.is_err(),
        "referencing unmatched output from a non-split node should fail"
    );
}
