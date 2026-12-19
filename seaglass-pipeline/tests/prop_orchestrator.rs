#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Property-based tests for the pipeline orchestrator.
//!
//! Tests graph execution invariants:
//! - Topological order respected (dependencies before dependents)
//! - Input resolution correctness (Original, Node, NodeUnmatched)
//! - Every node produces output (no lost data)
//! - Row count conservation across passthrough chains
//! - Materialization policy decisions are consistent
//! - Random DAG topologies don't panic

#![allow(unknown_lints)]

use hegel::generators::*;
use hegel::TestCase;
use polars::prelude::*;
use seaglass_dataframe_model::shared_df::{IntoSharedDataFrame, SharedDataFrame};
use seaglass_pipeline::dag::PipelineDag;
use seaglass_pipeline::executor::input_resolver::resolve_node_inputs;
use seaglass_pipeline::executor::materialization::{MaterializationPolicy, NodeInput};
use seaglass_pipeline::executor::node_processor::{NodeProcessor, ProcessingContext};
use seaglass_types::parsed::TransformationType;
use seaglass_types::pipeline::input_source::InputSource;
use seaglass_types::pipeline::node::Node;
use seaglass_types::pipeline::transformation::{OutputMode, Transformation};
use seaglass_types::pipeline::Validation;
use seaglass_types::validation::ValidationMode;
use std::collections::{HashMap, HashSet};

const MIN_RANDOM_DF_ROWS: u32 = 1;
const MAX_RANDOM_DF_ROWS: u32 = 30;
const MIN_RANDOM_DF_COLUMNS: u32 = 1;
const MAX_RANDOM_DF_COLUMNS: u32 = 3;
const MIN_RANDOM_PIPELINE_NODES: u32 = 1;
const MAX_RANDOM_PIPELINE_NODES: u32 = 12;
const MIN_NODE_SOURCE_COUNT: u32 = 2;
const MAX_NODE_SOURCE_COUNT: u32 = 8;
const MIN_CHILD_COUNT: u32 = 1;
const MAX_FANOUT_CHILD_COUNT: u32 = 10;
const MAX_SIMULATION_CHILD_COUNT: u32 = 6;
const MIN_CHAIN_LENGTH: u32 = 1;
const MAX_CHAIN_LENGTH: u32 = 8;
const MAX_MISSING_NODE_SUFFIX: u32 = 999;
const MAX_UNMATCHED_SOURCE_ID: u32 = 10;
const DEFAULT_ITEM_INDEX: u32 = 0;
const TEST_NODE_ID: &str = "test";
const TEST_NODE_NAME: &str = "Test";
const VALIDATION_CHECK_NAME: &str = "check";
const VALIDATION_EXPRESSION_NOT_NULL: &str = "col_0 IS NOT NULL";
const VALIDATION_COLUMN_COL_0: &str = "col_0";
const VALIDATION_SEVERITY_ERROR: &str = "error";

struct NodeLookupSpec<'a> {
    node_id: &'a str,
    context: &'a str,
}

#[derive(Clone, Copy)]
struct TestNodeOptions {
    has_validation: bool,
    has_split: bool,
}

// ── Generators ──────────────────────────────────────────────────────

fn ok_or_return<T, E>(result: Result<T, E>, context: &str) -> Option<T> {
    assert!(result.is_ok(), "{context}");
    result.ok()
}

fn some_or_return<T>(option: Option<T>, context: &str) -> Option<T> {
    assert!(option.is_some(), "{context}");
    option
}

fn usize_from_u32(value: u32, context: &str) -> Option<usize> {
    let converted = usize::try_from(value);
    assert!(converted.is_ok(), "{context}");
    converted.ok()
}

fn i32_from_u32(value: u32, context: &str) -> Option<i32> {
    let converted = i32::try_from(value);
    assert!(converted.is_ok(), "{context}");
    converted.ok()
}

fn empty_ctx() -> ProcessingContext {
    ProcessingContext::default()
}

fn empty_initial_input() -> NodeInput {
    NodeInput::Materialized(DataFrame::empty().into_shared())
}

fn topological_sort_or_return(dag: &PipelineDag, context: &str) -> Option<Vec<String>> {
    ok_or_return(dag.topological_sort(), context)
}

fn node_position_or_return(order: &[String], spec: NodeLookupSpec<'_>) -> Option<usize> {
    some_or_return(
        order.iter().position(|value| value == spec.node_id),
        spec.context,
    )
}

fn node_from_id_or_return<'a>(nodes: &'a [Node], spec: NodeLookupSpec<'_>) -> Option<&'a Node> {
    some_or_return(
        nodes.iter().find(|node| node.id == spec.node_id),
        spec.context,
    )
}

fn uppercase_transformation(column: String, is_enabled: bool) -> Transformation {
    Transformation {
        type_name: TransformationType::UpperCase,
        column,
        description: "Uppercase test transform".to_string(),
        enabled: is_enabled,
        params: None,
        where_clause: None,
        validate: None,
        output_mode: OutputMode::Replace,
        index: DEFAULT_ITEM_INDEX,
    }
}

fn conditional_split_transformation() -> Transformation {
    Transformation {
        type_name: TransformationType::ConditionalSplit,
        column: String::new(),
        description: "Conditional split test transform".to_string(),
        enabled: true,
        params: None,
        where_clause: None,
        validate: None,
        output_mode: OutputMode::Replace,
        index: DEFAULT_ITEM_INDEX,
    }
}

/// Generate a unique node ID.
fn node_id(index: u32) -> String {
    format!("n{index}")
}

/// Generate a random DataFrame with 1-3 string columns.
fn random_df(tc: &TestCase) -> SharedDataFrame {
    debug_assert!(MIN_RANDOM_DF_ROWS <= MAX_RANDOM_DF_ROWS);
    debug_assert!(MIN_RANDOM_DF_COLUMNS <= MAX_RANDOM_DF_COLUMNS);

    let row_count = tc.draw(
        integers::<u32>()
            .min_value(MIN_RANDOM_DF_ROWS)
            .max_value(MAX_RANDOM_DF_ROWS),
    );
    let column_count = tc.draw(
        integers::<u32>()
            .min_value(MIN_RANDOM_DF_COLUMNS)
            .max_value(MAX_RANDOM_DF_COLUMNS),
    );
    let Some(row_count_usize) =
        usize_from_u32(row_count, "random dataframe row count should fit usize")
    else {
        return DataFrame::empty().into_shared();
    };
    let Some(column_count_usize) = usize_from_u32(
        column_count,
        "random dataframe column count should fit usize",
    ) else {
        return DataFrame::empty().into_shared();
    };

    let mut columns: Vec<Column> = Vec::with_capacity(column_count_usize);
    for column_index in 0..column_count {
        let name = format!("col_{column_index}");
        let values: Vec<String> = (0..row_count_usize)
            .map(|row_index| format!("r{row_index}c{column_index}"))
            .collect();
        columns.push(Column::new(name.into(), &values));
    }
    let Some(dataframe) = ok_or_return(
        DataFrame::new(row_count_usize, columns),
        "random dataframe should build",
    ) else {
        return DataFrame::empty().into_shared();
    };
    dataframe.into_shared()
}

/// Generate a linear pipeline of N passthrough nodes.
/// Returns (nodes, expected_execution_order).
#[allow(dead_code)]
fn linear_pipeline(node_count: u32) -> (Vec<Node>, Vec<String>) {
    debug_assert!(node_count <= MAX_RANDOM_PIPELINE_NODES);
    debug_assert!(MIN_RANDOM_PIPELINE_NODES <= MAX_RANDOM_PIPELINE_NODES);

    let Some(node_capacity) =
        usize_from_u32(node_count, "linear pipeline node count should fit usize")
    else {
        return (Vec::new(), Vec::new());
    };
    let mut nodes = Vec::with_capacity(node_capacity);
    let mut order = Vec::with_capacity(node_capacity);

    for node_index in 0..node_count {
        let id = node_id(node_index);
        let mut node = Node::new(
            id.as_str().try_into().expect("valid fixture ID"),
            format!("Node {node_index}"),
        );
        if node_index > 0 {
            let previous_index = node_index.saturating_sub(1_u32);
            node.input_source = InputSource::Node(
                (node_id(previous_index))
                    .try_into()
                    .expect("valid fixture ID"),
            );
        }
        order.push(id);
        nodes.push(node);
    }
    (nodes, order)
}

/// Generate a fan-out pipeline: one root, then N children all reading from root.
fn fanout_pipeline(children: u32) -> (Vec<Node>, String) {
    let root_id = node_id(DEFAULT_ITEM_INDEX);
    let mut nodes = vec![Node::new(
        root_id.as_str().try_into().expect("valid fixture ID"),
        "Root",
    )];

    for child_index in 1..=children {
        let id = node_id(child_index);
        let mut node = Node::new(
            id.as_str().try_into().expect("valid fixture ID"),
            format!("Child {child_index}"),
        );
        node.input_source =
            InputSource::Node((root_id.clone()).try_into().expect("valid fixture ID"));
        nodes.push(node);
    }
    (nodes, root_id)
}

/// Generate a diamond pipeline: A → B, A → C, B → D, C → D.
/// D depends on B (primary input).
#[allow(dead_code)]
fn diamond_pipeline() -> Vec<Node> {
    let a = Node::new(("A").try_into().expect("valid fixture ID"), "A");
    let mut b = Node::new(("B").try_into().expect("valid fixture ID"), "B");
    b.input_source = InputSource::Node(("A".to_string()).try_into().expect("valid fixture ID"));
    let mut c = Node::new(("C").try_into().expect("valid fixture ID"), "C");
    c.input_source = InputSource::Node(("A".to_string()).try_into().expect("valid fixture ID"));
    let mut d = Node::new(("D").try_into().expect("valid fixture ID"), "D");
    d.input_source = InputSource::Node(("B".to_string()).try_into().expect("valid fixture ID"));
    vec![a, b, c, d]
}

/// Generate a random acyclic pipeline. Each node (except root) picks an
/// earlier node as its input source — this guarantees no cycles.
///
/// Only uses `InputSource::Node` (not `NodeUnmatched`) because passthrough
/// nodes don't produce `:unmatched` output. Tests that need unmatched
/// sources must set up ConditionalSplit explicitly.
fn random_acyclic_pipeline(tc: &TestCase) -> Vec<Node> {
    debug_assert!(MIN_RANDOM_PIPELINE_NODES <= MAX_RANDOM_PIPELINE_NODES);
    debug_assert!(MIN_RANDOM_PIPELINE_NODES > DEFAULT_ITEM_INDEX);

    let node_count = tc.draw(
        integers::<u32>()
            .min_value(MIN_RANDOM_PIPELINE_NODES)
            .max_value(MAX_RANDOM_PIPELINE_NODES),
    );
    let Some(node_capacity) =
        usize_from_u32(node_count, "random pipeline node count should fit usize")
    else {
        return Vec::new();
    };
    let mut nodes = Vec::with_capacity(node_capacity);

    for node_index in 0..node_count {
        let id = node_id(node_index);
        let mut node = Node::new(
            id.as_str().try_into().expect("valid fixture ID"),
            format!("Node {node_index}"),
        );
        if node_index > 0 {
            let max_source_index = node_index.saturating_sub(1_u32);
            let source_idx = tc.draw(
                integers::<u32>()
                    .min_value(DEFAULT_ITEM_INDEX)
                    .max_value(max_source_index),
            );
            let source_id = node_id(source_idx);
            node.input_source =
                InputSource::Node((source_id).try_into().expect("valid fixture ID"));
        }
        nodes.push(node);
    }
    nodes
}

// ── DAG topology properties ─────────────────────────────────────────

/// Random acyclic pipelines should never have cycles.
#[hegel::test(test_cases = 300)]
fn random_acyclic_pipeline_has_no_cycles(tc: TestCase) {
    let nodes = random_acyclic_pipeline(&tc);
    let dag = PipelineDag::from_nodes(&nodes);
    assert!(
        !dag.has_cycles(),
        "Pipeline generated with forward-only edges should be acyclic"
    );
}

/// Topological sort of a random acyclic pipeline always succeeds.
#[hegel::test(test_cases = 300)]
fn random_acyclic_pipeline_sorts(tc: TestCase) {
    let nodes = random_acyclic_pipeline(&tc);
    let dag = PipelineDag::from_nodes(&nodes);
    let order = dag.topological_sort();
    assert!(
        order.is_ok(),
        "Topological sort should succeed for acyclic pipeline"
    );
}

/// Topological sort includes every node exactly once.
#[hegel::test(test_cases = 300)]
fn topo_sort_includes_all_nodes(tc: TestCase) {
    let nodes = random_acyclic_pipeline(&tc);
    let node_count = nodes.len();
    let dag = PipelineDag::from_nodes(&nodes);
    let Some(order) = topological_sort_or_return(&dag, "topological order should exist") else {
        return;
    };
    assert_eq!(
        order.len(),
        node_count,
        "topo sort should include all {node_count} nodes"
    );

    let mut seen = HashSet::new();
    for id in &order {
        assert!(seen.insert(id.clone()), "duplicate node in topo sort: {id}");
    }
}

/// In topological order, every node appears after all its dependencies.
#[hegel::test(test_cases = 300)]
fn topo_sort_respects_dependencies(tc: TestCase) {
    let nodes = random_acyclic_pipeline(&tc);
    let dag = PipelineDag::from_nodes(&nodes);
    let Some(order) = topological_sort_or_return(&dag, "topological order should exist") else {
        return;
    };

    let positions: HashMap<&str, usize> = order
        .iter()
        .enumerate()
        .map(|(index, id)| (id.as_str(), index))
        .collect();

    for node in &nodes {
        let source_id = match &node.input_source {
            InputSource::Node(id) | InputSource::NodeUnmatched(id) => Some(id.as_str()),
            _ => None,
        };
        if let Some(source_id) = source_id {
            let Some(source_position) = some_or_return(
                positions.get(source_id).copied(),
                "source position should exist in topo order",
            ) else {
                return;
            };
            let Some(node_position) = some_or_return(
                positions.get(node.id.as_str()).copied(),
                "node position should exist in topo order",
            ) else {
                return;
            };
            assert!(
                source_position < node_position,
                "dependency {source_id} (pos {source_position}) should appear before {} (pos {node_position})",
                node.id
            );
        }
    }
}

/// Fan-out: all children appear after the root.
#[hegel::test(test_cases = 200)]
fn fanout_children_after_root(tc: TestCase) {
    let child_count = tc.draw(
        integers::<u32>()
            .min_value(MIN_CHILD_COUNT)
            .max_value(MAX_FANOUT_CHILD_COUNT),
    );
    let (nodes, root_id) = fanout_pipeline(child_count);
    let dag = PipelineDag::from_nodes(&nodes);
    let Some(order) = topological_sort_or_return(&dag, "topological order should exist") else {
        return;
    };

    let Some(root_position) = node_position_or_return(
        &order,
        NodeLookupSpec {
            node_id: &root_id,
            context: "fanout root should exist in topological order",
        },
    ) else {
        return;
    };
    let after_root_start = root_position.saturating_add(1_usize);
    debug_assert!(after_root_start <= order.len());
    for id in &order[after_root_start..] {
        assert_ne!(id, &root_id, "root should appear only once");
    }
    for node in &nodes {
        if node.id != root_id {
            let Some(node_position) = node_position_or_return(
                &order,
                NodeLookupSpec {
                    node_id: &node.id,
                    context: "fanout child should exist in topological order",
                },
            ) else {
                return;
            };
            assert!(
                node_position > root_position,
                "child {} at pos {node_position} should be after root at pos {root_position}",
                node.id
            );
        }
    }
}

// ── Input resolver properties ───────────────────────────────────────

/// Original source always returns the initial input.
#[hegel::test(test_cases = 200)]
fn original_source_returns_initial(tc: TestCase) {
    let node = Node::new(("test").try_into().expect("valid fixture ID"), "Test");
    let initial = random_df(&tc);
    let initial_input = NodeInput::Materialized(initial.clone());

    let Some((primary, join)) = ok_or_return(
        resolve_node_inputs(&node, &HashMap::<String, NodeInput>::new(), &initial_input),
        "original input should resolve",
    ) else {
        return;
    };

    let Some(primary_df) = ok_or_return(primary.materialize(), "original input should materialize")
    else {
        return;
    };
    assert_eq!(primary_df.height(), initial.height());
    assert_eq!(primary_df.width(), initial.width());
    assert!(join.is_none());
}

/// Node source returns the referenced node's output.
#[hegel::test(test_cases = 200)]
fn node_source_returns_referenced_output(tc: TestCase) {
    let node_count = tc.draw(
        integers::<u32>()
            .min_value(MIN_NODE_SOURCE_COUNT)
            .max_value(MAX_NODE_SOURCE_COUNT),
    );
    let Some(output_capacity) =
        usize_from_u32(node_count, "node-source output count should fit usize")
    else {
        return;
    };

    let mut outputs: HashMap<String, NodeInput> = HashMap::with_capacity(output_capacity);
    for node_index in 0..node_count {
        let df = random_df(&tc);
        outputs.insert(node_id(node_index), NodeInput::Materialized(df));
    }

    let max_source_index = node_count.saturating_sub(1_u32);
    let source_idx = tc.draw(
        integers::<u32>()
            .min_value(DEFAULT_ITEM_INDEX)
            .max_value(max_source_index),
    );
    let source_id = node_id(source_idx);

    let mut node = Node::new(("test").try_into().expect("valid fixture ID"), "Test");
    node.input_source =
        InputSource::Node((source_id.clone()).try_into().expect("valid fixture ID"));

    let initial_input = empty_initial_input();

    let Some((primary, _)) = ok_or_return(
        resolve_node_inputs(&node, &outputs, &initial_input),
        "node input should resolve",
    ) else {
        return;
    };

    let Some(primary_df) = ok_or_return(primary.materialize(), "node input should materialize")
    else {
        return;
    };
    let Some(expected_output) =
        some_or_return(outputs.get(&source_id), "source output should exist")
    else {
        return;
    };
    let Some(expected_df) = ok_or_return(
        expected_output.clone().materialize(),
        "source output should materialize",
    ) else {
        return;
    };
    assert_eq!(primary_df.height(), expected_df.height());
    assert_eq!(primary_df.width(), expected_df.width());
}

/// Missing node source produces an error, not a panic.
#[hegel::test(test_cases = 200)]
fn missing_node_source_is_err(tc: TestCase) {
    let missing_id = format!(
        "nonexistent_{}",
        tc.draw(
            integers::<u32>()
                .min_value(DEFAULT_ITEM_INDEX)
                .max_value(MAX_MISSING_NODE_SUFFIX),
        )
    );
    let mut node = Node::new(("test").try_into().expect("valid fixture ID"), "Test");
    node.input_source = InputSource::Node((missing_id).try_into().expect("valid fixture ID"));

    let initial = empty_initial_input();
    let result = resolve_node_inputs(&node, &HashMap::<String, NodeInput>::new(), &initial);
    assert!(result.is_err(), "missing node source should be Err");
}

/// Missing unmatched source produces an error, not a panic.
#[hegel::test(test_cases = 200)]
fn missing_unmatched_source_is_err(tc: TestCase) {
    let missing_id = format!(
        "nonexistent_{}",
        tc.draw(
            integers::<u32>()
                .min_value(DEFAULT_ITEM_INDEX)
                .max_value(MAX_MISSING_NODE_SUFFIX),
        )
    );
    let mut node = Node::new(("test").try_into().expect("valid fixture ID"), "Test");
    node.input_source =
        InputSource::NodeUnmatched((missing_id).try_into().expect("valid fixture ID"));

    let initial = empty_initial_input();
    let result = resolve_node_inputs(&node, &HashMap::<String, NodeInput>::new(), &initial);
    assert!(result.is_err(), "missing unmatched source should be Err");
}

/// NodeUnmatched resolves via the ":unmatched" key convention.
#[hegel::test(test_cases = 200)]
fn unmatched_source_uses_key_convention(tc: TestCase) {
    let source_id = node_id(
        tc.draw(
            integers::<u32>()
                .min_value(DEFAULT_ITEM_INDEX)
                .max_value(MAX_UNMATCHED_SOURCE_ID),
        ),
    );
    let unmatched_key = format!("{source_id}:unmatched");

    let unmatched_df = random_df(&tc);
    let mut outputs: HashMap<String, NodeInput> = HashMap::with_capacity(1);
    outputs.insert(unmatched_key, NodeInput::Materialized(unmatched_df.clone()));

    let mut node = Node::new(("test").try_into().expect("valid fixture ID"), "Test");
    node.input_source =
        InputSource::NodeUnmatched((source_id).try_into().expect("valid fixture ID"));

    let initial = empty_initial_input();
    let Some((primary, _)) = ok_or_return(
        resolve_node_inputs(&node, &outputs, &initial),
        "unmatched node input should resolve",
    ) else {
        return;
    };

    let Some(primary_df) =
        ok_or_return(primary.materialize(), "unmatched input should materialize")
    else {
        return;
    };
    assert_eq!(primary_df.height(), unmatched_df.height());
}

// ── NodeProcessor properties ────────────────────────────────────────

/// Passthrough node (no transforms, no validation, no split) preserves
/// input exactly.
#[hegel::test(test_cases = 200)]
fn passthrough_preserves_data(tc: TestCase) {
    let df = random_df(&tc);
    let height = df.height();
    let width = df.width();

    let node = Node::new(
        ("pass").try_into().expect("valid fixture ID"),
        "Passthrough",
    );
    let input = NodeInput::Materialized(df);
    let ctx = empty_ctx();

    let Some(output) = ok_or_return(
        NodeProcessor::process(&node, input, None, &ctx),
        "passthrough node should process",
    ) else {
        return;
    };

    let Some(result) = ok_or_return(
        output.primary.materialize(),
        "passthrough output should materialize",
    ) else {
        return;
    };
    assert_eq!(
        result.height(),
        height,
        "passthrough should preserve row count"
    );
    assert_eq!(
        result.width(),
        width,
        "passthrough should preserve column count"
    );
    assert!(
        output.unmatched.is_none(),
        "passthrough should have no unmatched"
    );
    assert_eq!(
        output.validation_report.errors.len(),
        0,
        "passthrough should have no validation errors"
    );
}

/// Passthrough node works with lazy input too.
#[hegel::test(test_cases = 200)]
fn passthrough_works_with_lazy_input(tc: TestCase) {
    let df = random_df(&tc);
    let height = df.height();

    let node = Node::new(
        ("pass").try_into().expect("valid fixture ID"),
        "Passthrough",
    );
    let lazy = df.as_ref().clone().lazy();
    let input = NodeInput::Lazy(lazy);
    let ctx = empty_ctx();

    let Some(output) = ok_or_return(
        NodeProcessor::process(&node, input, None, &ctx),
        "lazy passthrough node should process",
    ) else {
        return;
    };

    let Some(result) = ok_or_return(
        output.primary.materialize(),
        "lazy passthrough output should materialize",
    ) else {
        return;
    };
    assert_eq!(result.height(), height);
}

/// A chain of passthrough nodes preserves the original row count.
#[hegel::test(test_cases = 200)]
fn passthrough_chain_preserves_rows(tc: TestCase) {
    let chain_len = tc.draw(
        integers::<u32>()
            .min_value(MIN_CHAIN_LENGTH)
            .max_value(MAX_CHAIN_LENGTH),
    );
    let df = random_df(&tc);
    let original_height = df.height();
    let original_width = df.width();
    let ctx = empty_ctx();

    let mut current = NodeInput::Materialized(df);

    for node_index in 0..chain_len {
        let node = Node::new(
            node_id(node_index).try_into().expect("valid fixture ID"),
            format!("Node {node_index}"),
        );
        let Some(output) = ok_or_return(
            NodeProcessor::process(&node, current, None, &ctx),
            "passthrough chain node should process",
        ) else {
            return;
        };
        current = output.primary;
    }

    let Some(final_df) = ok_or_return(
        current.materialize(),
        "passthrough chain output should materialize",
    ) else {
        return;
    };
    assert_eq!(
        final_df.height(),
        original_height,
        "chain of {chain_len} passthroughs should preserve {original_height} rows"
    );
    assert_eq!(final_df.width(), original_width);
}

/// Applying UpperCase transform preserves row and column count.
#[hegel::test(test_cases = 200)]
fn transform_preserves_structure(tc: TestCase) {
    seaglass_transformations::init::init_builtin_transformations();

    let row_count = tc.draw(
        integers::<u32>()
            .min_value(DEFAULT_ITEM_INDEX)
            .max_value(MAX_RANDOM_DF_ROWS),
    );
    let Some(row_count_usize) = usize_from_u32(row_count, "transform row count should fit usize")
    else {
        return;
    };
    let Some(row_count_i32) = i32_from_u32(row_count, "transform row count should fit i32") else {
        return;
    };
    let values: Vec<String> = (0..row_count_usize)
        .map(|row_index| format!("val_{row_index}"))
        .collect();
    let other: Vec<i32> = (0..row_count_i32).collect();
    let target = Column::new("name".into(), &values);
    let other_col = Column::new("other".into(), &other);
    let Some(df) = ok_or_return(
        DataFrame::new(row_count_usize, vec![target, other_col]),
        "transform structure fixture should build",
    ) else {
        return;
    };
    let df = df.into_shared();

    let mut node = Node::new(("t").try_into().expect("valid fixture ID"), "Transform");
    node.transformations
        .push(uppercase_transformation("name".to_string(), true));

    let input = NodeInput::Materialized(df);
    let ctx = empty_ctx();
    let Some(output) = ok_or_return(
        NodeProcessor::process(&node, input, None, &ctx),
        "uppercase transform should process",
    ) else {
        return;
    };
    let Some(result) = ok_or_return(
        output.primary.materialize(),
        "uppercase transform output should materialize",
    ) else {
        return;
    };

    assert_eq!(
        result.height(),
        row_count_usize,
        "UpperCase should preserve row count"
    );
    assert_eq!(result.width(), 2, "UpperCase should preserve column count");
}

/// Disabled transforms are skipped — output equals input.
#[hegel::test(test_cases = 200)]
fn disabled_transforms_are_noop(tc: TestCase) {
    seaglass_transformations::init::init_builtin_transformations();

    let df = random_df(&tc);
    let height = df.height();
    let width = df.width();
    let col_name = df.get_column_names()[0].to_string();

    let mut node = Node::new(("d").try_into().expect("valid fixture ID"), "Disabled");
    node.transformations
        .push(uppercase_transformation(col_name, false));

    let input = NodeInput::Materialized(df);
    let ctx = empty_ctx();
    let Some(output) = ok_or_return(
        NodeProcessor::process(&node, input, None, &ctx),
        "disabled transform node should process",
    ) else {
        return;
    };
    let Some(result) = ok_or_return(
        output.primary.materialize(),
        "disabled transform output should materialize",
    ) else {
        return;
    };

    assert_eq!(result.height(), height);
    assert_eq!(result.width(), width);
}

// ── MaterializationPolicy properties ────────────────────────────────

/// Eager and Streaming always materialize, regardless of node config.
#[hegel::test(test_cases = 200)]
fn eager_and_streaming_always_materialize(tc: TestCase) {
    let has_validation = tc.draw(booleans());
    let has_split = tc.draw(booleans());
    let is_join_source = tc.draw(booleans());

    let node = make_test_node(TestNodeOptions {
        has_validation,
        has_split,
    });

    assert!(
        MaterializationPolicy::Eager.should_materialize(&node, is_join_source),
        "Eager should always materialize"
    );
    assert!(
        MaterializationPolicy::Streaming.should_materialize(&node, is_join_source),
        "Streaming should always materialize"
    );
}

/// Lazy and Checkpoint only materialize when node requires data
/// (validation, join source, or split).
#[hegel::test(test_cases = 200)]
fn lazy_checkpoint_materialize_when_required(tc: TestCase) {
    let has_validation = tc.draw(booleans());
    let has_split = tc.draw(booleans());
    let is_join_source = tc.draw(booleans());

    let node = make_test_node(TestNodeOptions {
        has_validation,
        has_split,
    });
    let is_data_required = has_validation || has_split || is_join_source;

    let is_lazy_materialized =
        MaterializationPolicy::Lazy.should_materialize(&node, is_join_source);
    let is_checkpoint_materialized =
        MaterializationPolicy::Checkpoint.should_materialize(&node, is_join_source);

    assert_eq!(
        is_lazy_materialized, is_data_required,
        "Lazy should materialize iff requires_data (val={has_validation}, split={has_split}, join_src={is_join_source})"
    );
    assert_eq!(
        is_checkpoint_materialized, is_data_required,
        "Checkpoint should materialize iff requires_data"
    );
}

/// Plain nodes (no validation, no split, not a join source) are never
/// materialized under Lazy or Checkpoint.
#[hegel::test(test_cases = 100)]
fn plain_nodes_stay_lazy(_tc: TestCase) {
    let node = Node::new(("plain").try_into().expect("valid fixture ID"), "Plain");
    assert!(!MaterializationPolicy::Lazy.should_materialize(&node, false));
    assert!(!MaterializationPolicy::Checkpoint.should_materialize(&node, false));
}

// ── End-to-end orchestrator simulation ──────────────────────────────

/// Simulate the orchestrator's main loop for a random acyclic pipeline
/// of passthrough nodes. Verify that every node produces output and the
/// final output matches the input row count.
#[hegel::test(test_cases = 200)]
fn orchestrator_simulation_passthrough(tc: TestCase) {
    let nodes = random_acyclic_pipeline(&tc);
    let dag = PipelineDag::from_nodes(&nodes);
    let Some(order) = topological_sort_or_return(&dag, "simulation topo order should exist") else {
        return;
    };

    let input_df = random_df(&tc);
    let initial_height = input_df.height();
    let initial = NodeInput::Materialized(input_df);
    let ctx = empty_ctx();

    let mut outputs: HashMap<String, NodeInput> = HashMap::with_capacity(nodes.len());

    for node_id in &order {
        let Some(node) = node_from_id_or_return(
            &nodes,
            NodeLookupSpec {
                node_id,
                context: "simulation node should exist",
            },
        ) else {
            return;
        };
        let Some((primary, _join)) = ok_or_return(
            resolve_node_inputs(node, &outputs, &initial),
            "simulation node inputs should resolve",
        ) else {
            return;
        };
        let Some(result) = ok_or_return(
            NodeProcessor::process(node, primary, None, &ctx),
            "simulation node should process",
        ) else {
            return;
        };
        outputs.insert(node_id.clone(), result.primary);
    }

    for node in &nodes {
        assert!(
            outputs.contains_key(node.id.as_str()),
            "node {} should have output",
            node.id
        );
    }

    if let Some(last_id) = order.last() {
        let last_output = outputs.remove(last_id);
        assert!(last_output.is_some(), "last node output should exist");
        let Some(last_output) = last_output else {
            return;
        };
        let Some(last_df) = ok_or_return(
            last_output.materialize(),
            "last simulation output should materialize",
        ) else {
            return;
        };
        assert_eq!(
            last_df.height(),
            initial_height,
            "final output should have {initial_height} rows (passthrough pipeline)"
        );
    }
}

/// Fan-out: root output fed to N children. Each child should get the
/// same row count as the root's output.
#[hegel::test(test_cases = 200)]
fn fanout_children_get_same_rows(tc: TestCase) {
    let child_count = tc.draw(
        integers::<u32>()
            .min_value(MIN_CHILD_COUNT)
            .max_value(MAX_SIMULATION_CHILD_COUNT),
    );
    let (nodes, root_id) = fanout_pipeline(child_count);
    let dag = PipelineDag::from_nodes(&nodes);
    let Some(order) = topological_sort_or_return(&dag, "fanout simulation topo order should exist")
    else {
        return;
    };

    let input_df = random_df(&tc);
    let initial_height = input_df.height();
    let initial = NodeInput::Materialized(input_df);
    let ctx = empty_ctx();

    let mut outputs: HashMap<String, NodeInput> = HashMap::with_capacity(nodes.len());

    for node_id in &order {
        let Some(node) = node_from_id_or_return(
            &nodes,
            NodeLookupSpec {
                node_id,
                context: "fanout simulation node should exist",
            },
        ) else {
            return;
        };
        let Some((primary, _)) = ok_or_return(
            resolve_node_inputs(node, &outputs, &initial),
            "fanout simulation inputs should resolve",
        ) else {
            return;
        };
        let Some(result) = ok_or_return(
            NodeProcessor::process(node, primary, None, &ctx),
            "fanout simulation node should process",
        ) else {
            return;
        };
        outputs.insert(node_id.clone(), result.primary);
    }

    for node in &nodes {
        if node.id != root_id {
            let Some(child_output) = some_or_return(
                outputs.get(node.id.as_str()),
                "fanout child output should exist",
            ) else {
                return;
            };
            let Some(child_df) = ok_or_return(
                child_output.clone().materialize(),
                "fanout child output should materialize",
            ) else {
                return;
            };
            assert_eq!(
                child_df.height(),
                initial_height,
                "child {} should have {initial_height} rows",
                node.id
            );
        }
    }
}

// ── Helpers ─────────────────────────────────────────────────────────

fn make_test_node(options: TestNodeOptions) -> Node {
    debug_assert_ne!(TEST_NODE_ID.len(), 0);
    debug_assert!(VALIDATION_EXPRESSION_NOT_NULL.contains(VALIDATION_COLUMN_COL_0));

    let mut node = Node::new(
        (TEST_NODE_ID).try_into().expect("valid fixture ID"),
        TEST_NODE_NAME,
    );
    if options.has_validation {
        node.validations.push(Validation {
            name: VALIDATION_CHECK_NAME.to_string(),
            description: None,
            expression: Some(VALIDATION_EXPRESSION_NOT_NULL.to_string()),
            column: Some(VALIDATION_COLUMN_COL_0.to_string()),
            severity: Some(VALIDATION_SEVERITY_ERROR.to_string()),
            active: true,
            where_clause: None,
            enabled: true,
            error_message: String::new(),
            mode: ValidationMode::Warn,
            index: DEFAULT_ITEM_INDEX,
            color: None,
            tags: Vec::new(),
        });
    }
    if options.has_split {
        node.transformations
            .push(conditional_split_transformation());
    }
    node
}

// ── Empty-input properties ──────────────────────────────────────────

/// Passthrough node with an empty DataFrame (0 rows) does not panic
/// and preserves the column schema.
#[hegel::test(test_cases = 50)]
fn empty_input_passthrough_does_not_panic(tc: TestCase) {
    let column_count = tc.draw(
        integers::<u32>()
            .min_value(MIN_RANDOM_DF_COLUMNS)
            .max_value(MAX_RANDOM_DF_COLUMNS),
    );
    let Some(column_count_usize) =
        usize_from_u32(column_count, "empty-input column count should fit usize")
    else {
        return;
    };

    let columns: Vec<Column> = (0..column_count)
        .map(|i| Column::new(format!("col_{i}").into(), Vec::<String>::new()))
        .collect();
    let Some(df) = ok_or_return(DataFrame::new(0, columns), "empty dataframe should build") else {
        return;
    };
    let df = df.into_shared();

    assert_eq!(df.height(), 0, "empty fixture should have zero rows");
    assert_eq!(
        df.width(),
        column_count_usize,
        "empty fixture should have requested columns"
    );

    let node = Node::new(
        ("empty_pass").try_into().expect("valid fixture ID"),
        "EmptyPassthrough",
    );
    let input = NodeInput::Materialized(df);
    let ctx = empty_ctx();

    let Some(output) = ok_or_return(
        NodeProcessor::process(&node, input, None, &ctx),
        "empty-input passthrough should process",
    ) else {
        return;
    };
    let Some(result) = ok_or_return(
        output.primary.materialize(),
        "empty-input output should materialize",
    ) else {
        return;
    };

    assert_eq!(result.height(), 0, "empty input should produce zero rows");
    assert_eq!(
        result.width(),
        column_count_usize,
        "empty input should preserve column count"
    );
}

/// UpperCase transform on an empty DataFrame does not panic.
#[hegel::test(test_cases = 50)]
fn empty_input_transform_does_not_panic(_tc: TestCase) {
    seaglass_transformations::init::init_builtin_transformations();

    let target = Column::new("name".into(), Vec::<String>::new());
    let other = Column::new("other".into(), Vec::<i32>::new());
    let Some(df) = ok_or_return(
        DataFrame::new(0, vec![target, other]),
        "empty transform fixture should build",
    ) else {
        return;
    };
    let df = df.into_shared();

    let mut node = Node::new(
        ("empty_t").try_into().expect("valid fixture ID"),
        "EmptyTransform",
    );
    node.transformations
        .push(uppercase_transformation("name".to_string(), true));

    let input = NodeInput::Materialized(df);
    let ctx = empty_ctx();
    let Some(output) = ok_or_return(
        NodeProcessor::process(&node, input, None, &ctx),
        "empty-input transform should process",
    ) else {
        return;
    };
    let Some(result) = ok_or_return(
        output.primary.materialize(),
        "empty-input transform output should materialize",
    ) else {
        return;
    };

    assert_eq!(
        result.height(),
        0,
        "empty transform should produce zero rows"
    );
    assert_eq!(
        result.width(),
        2,
        "empty transform should preserve column count"
    );
}
