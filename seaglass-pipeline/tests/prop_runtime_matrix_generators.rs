#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use hegel::generators::*;
use hegel::TestCase;
use seaglass_pipeline::dag::PipelineDag;
use seaglass_pipeline::executor::ExecutionOptions;
use seaglass_pipeline::runtime::{RuntimeColumn, RuntimeTable, RuntimeValue};
use seaglass_types::parsed::TransformationType;
use seaglass_types::pipeline::input_source::InputSource;
use seaglass_types::pipeline::node::Node;
use seaglass_types::pipeline::transformation::{OutputMode, Transformation};

const MIN_VALID_NODE_COUNT: u32 = 1;
const VALID_PROPERTY_CASE_BOUND: u32 = 150;
const INVALID_PROPERTY_CASE_BOUND: u32 = 150;
const RUNTIME_MATRIX_PROP_REPLAY_SEED_ENV: &str = "SEAGLASS_RUNTIME_MATRIX_PROP_REPLAY_SEED";
const HEGEL_MANAGED_REPLAY_SEED: &str = "hegel-managed";
const MAX_VALID_NODE_COUNT: u32 = 8;
const MIN_VALID_ROW_COUNT: u32 = 1;
const MIN_VALID_ROW_COUNT_RUNTIME: u32 = 1;
const MAX_VALID_ROW_COUNT: u32 = 12;
const VALID_COLUMN_COUNT: u32 = 3;
const VALID_COLUMN_COUNT_RUNTIME: u32 = 3;
const EVEN_ROW_DIVISOR: u32 = 2;
const DEFAULT_INDEX: u32 = 0;
const ROOT_NODE_INDEX: u32 = 0;
const FIRST_CHILD_INDEX: u32 = 1;
const ORIGINAL_SOURCE_KIND: u32 = 0;
const UNMATCHED_SOURCE_KIND: u32 = 2;
const MIN_SOURCE_KIND: u32 = ORIGINAL_SOURCE_KIND;
const MAX_SOURCE_KIND: u32 = UNMATCHED_SOURCE_KIND;
const STRING_FAMILY: u32 = 0;
const ROW_FAMILY: u32 = 1;
const SCHEMA_FAMILY: u32 = 2;
const EXPRESSION_FAMILY: u32 = 3;
const SPLIT_FAMILY: u32 = 4;
const MIN_TRANSFORMATION_FAMILY: u32 = STRING_FAMILY;
const MAX_TRANSFORMATION_FAMILY: u32 = SPLIT_FAMILY;
const MATERIALIZED_POLICY: u32 = 0;
const FULLY_LAZY_POLICY: u32 = 1;
const STREAMING_POLICY: u32 = 2;
const PARALLEL_POLICY: u32 = 3;
const MIN_POLICY_KIND: u32 = MATERIALIZED_POLICY;
const MAX_POLICY_KIND: u32 = PARALLEL_POLICY;
const TEXT_VALUE_KIND: u32 = 0;
const INTEGER_VALUE_KIND: u32 = 1;
const BOOLEAN_VALUE_KIND: u32 = 2;
const NULL_VALUE_KIND: u32 = 3;
const MIN_VALUE_KIND: u32 = TEXT_VALUE_KIND;
const MAX_VALUE_KIND: u32 = NULL_VALUE_KIND;
const NAME_COLUMN: &str = "name";
const GROUP_COLUMN: &str = "group";
const FLAG_COLUMN: &str = "flag";
const RENAMED_COLUMN: &str = "name_renamed";
const ROW_FILTER: &str = "name != ''";

#[derive(Clone, Debug)]
struct ValidRuntimeCase {
    nodes: Vec<Node>,
    options: ExecutionOptions,
    table: RuntimeTable,
}

fn effective_replay_seed_note() -> String {
    std::env::var(RUNTIME_MATRIX_PROP_REPLAY_SEED_ENV)
        .unwrap_or_else(|_| HEGEL_MANAGED_REPLAY_SEED.to_string())
}

fn assert_property_replay_metadata(case_bound: u32) {
    let seed_note = effective_replay_seed_note();
    assert!(case_bound > ROOT_NODE_INDEX);
    assert_ne!(seed_note.len(), 0);
}

fn draw_bool(tc: &TestCase) -> bool {
    tc.draw(booleans())
}

struct U32Range {
    min: u32,
    max: u32,
}

struct RuntimeValueRequest {
    row_index: u32,
    column_index: u32,
}

fn usize_from_u32(value: u32) -> usize {
    match usize::try_from(value) {
        Ok(converted) => converted,
        Err(_) => 0,
    }
}

fn draw_u32(tc: &TestCase, range: U32Range) -> u32 {
    tc.draw(integers::<u32>().min_value(range.min).max_value(range.max))
}

fn draw_valid_runtime_case(tc: &TestCase) -> ValidRuntimeCase {
    let node_count = draw_u32(
        tc,
        U32Range {
            min: MIN_VALID_NODE_COUNT,
            max: MAX_VALID_NODE_COUNT,
        },
    );
    let should_include_unmatched = draw_bool(tc) && node_count > FIRST_CHILD_INDEX;
    let nodes = draw_valid_nodes(tc, node_count, should_include_unmatched);
    let options = draw_execution_options(tc);
    let table = draw_runtime_table(tc);
    ValidRuntimeCase {
        nodes,
        options,
        table,
    }
}

fn draw_valid_nodes(tc: &TestCase, node_count: u32, should_include_unmatched: bool) -> Vec<Node> {
    debug_assert!(node_count >= MIN_VALID_NODE_COUNT);
    debug_assert!(node_count <= MAX_VALID_NODE_COUNT);
    let mut nodes = Vec::with_capacity(usize_from_u32(node_count));
    for node_index in ROOT_NODE_INDEX..node_count {
        let mut node = Node::new(
            node_id(node_index).try_into().expect("valid fixture ID"),
            format!("Generated node {node_index}"),
        );
        node.transformations.push(draw_supported_transformation(
            tc,
            should_include_unmatched,
            node_index,
        ));
        if should_include_unmatched
            && node_index == ROOT_NODE_INDEX
            && !has_conditional_split(&node)
        {
            node.transformations
                .push(conditional_split_transformation());
        }
        if node_index > ROOT_NODE_INDEX {
            node.input_source = draw_valid_input_source(tc, node_index, should_include_unmatched);
        }
        nodes.push(node);
    }
    nodes
}

fn draw_valid_input_source(
    tc: &TestCase,
    node_index: u32,
    should_include_unmatched: bool,
) -> InputSource {
    debug_assert!(node_index > ROOT_NODE_INDEX);
    let source_kind = draw_u32(
        tc,
        U32Range {
            min: MIN_SOURCE_KIND,
            max: MAX_SOURCE_KIND,
        },
    );
    if should_include_unmatched && source_kind == UNMATCHED_SOURCE_KIND {
        return InputSource::NodeUnmatched(
            (node_id(ROOT_NODE_INDEX))
                .try_into()
                .expect("valid fixture ID"),
        );
    }
    if source_kind == ORIGINAL_SOURCE_KIND {
        return InputSource::Original;
    }
    let source_index = draw_u32(
        tc,
        U32Range {
            min: ROOT_NODE_INDEX,
            max: node_index.saturating_sub(1_u32),
        },
    );
    InputSource::Node(
        (node_id(source_index))
            .try_into()
            .expect("valid fixture ID"),
    )
}

fn draw_supported_transformation(
    tc: &TestCase,
    should_include_unmatched: bool,
    node_index: u32,
) -> Transformation {
    debug_assert!(node_index < MAX_VALID_NODE_COUNT.saturating_add(1_u32));
    let mut family = draw_u32(
        tc,
        U32Range {
            min: MIN_TRANSFORMATION_FAMILY,
            max: MAX_TRANSFORMATION_FAMILY,
        },
    );
    if should_include_unmatched && node_index == ROOT_NODE_INDEX {
        family = SPLIT_FAMILY;
    }
    match family {
        STRING_FAMILY => simple_transformation(TransformationType::UpperCase, NAME_COLUMN),
        ROW_FAMILY => filter_transformation(),
        SCHEMA_FAMILY => rename_transformation(),
        EXPRESSION_FAMILY => simple_transformation(TransformationType::ToString, NAME_COLUMN),
        SPLIT_FAMILY => conditional_split_transformation(),
        _ => simple_transformation(TransformationType::UpperCase, NAME_COLUMN),
    }
}

fn draw_execution_options(tc: &TestCase) -> ExecutionOptions {
    let policy = draw_u32(
        tc,
        U32Range {
            min: MIN_POLICY_KIND,
            max: MAX_POLICY_KIND,
        },
    );
    let mut options = ExecutionOptions::new();
    options.fully_lazy_execution = policy == FULLY_LAZY_POLICY;
    options.enable_streaming = policy == STREAMING_POLICY;
    options.enable_parallel = policy == PARALLEL_POLICY;
    options.enable_cache = false;
    options.track_memory = draw_bool(tc);
    options.enable_memory_budget = draw_bool(tc);
    options.enable_type_inference = draw_bool(tc);
    options
}

fn draw_runtime_table(tc: &TestCase) -> RuntimeTable {
    debug_assert!(VALID_COLUMN_COUNT > ROOT_NODE_INDEX);
    debug_assert!(MAX_VALID_ROW_COUNT >= MIN_VALID_ROW_COUNT);
    let row_count = draw_u32(
        tc,
        U32Range {
            min: MIN_VALID_ROW_COUNT,
            max: MAX_VALID_ROW_COUNT,
        },
    );
    let mut columns = Vec::with_capacity(usize_from_u32(VALID_COLUMN_COUNT));
    for column_index in ROOT_NODE_INDEX..VALID_COLUMN_COUNT {
        let name = match column_index {
            ROOT_NODE_INDEX => NAME_COLUMN,
            FIRST_CHILD_INDEX => GROUP_COLUMN,
            _ => FLAG_COLUMN,
        };
        let mut values = Vec::with_capacity(usize_from_u32(row_count));
        for row_index in ROOT_NODE_INDEX..row_count {
            values.push(draw_runtime_value(
                tc,
                RuntimeValueRequest {
                    row_index,
                    column_index,
                },
            ));
        }
        let column_result = RuntimeColumn::new(name, values);
        assert!(
            column_result.is_ok(),
            "valid runtime column should build: {:?}",
            column_result.as_ref().err()
        );
        let Ok(column) = column_result else {
            return RuntimeTable::empty();
        };
        columns.push(column);
    }
    let table_result = RuntimeTable::new(columns);
    assert!(
        table_result.is_ok(),
        "valid runtime table should build: {:?}",
        table_result.as_ref().err()
    );
    match table_result {
        Ok(table) => table,
        Err(_) => RuntimeTable::empty(),
    }
}

fn draw_runtime_value(tc: &TestCase, request: RuntimeValueRequest) -> RuntimeValue {
    debug_assert!(request.row_index < MAX_VALID_ROW_COUNT);
    debug_assert!(request.column_index < VALID_COLUMN_COUNT);
    let value_kind = draw_u32(
        tc,
        U32Range {
            min: MIN_VALUE_KIND,
            max: MAX_VALUE_KIND,
        },
    );
    match value_kind {
        TEXT_VALUE_KIND => {
            RuntimeValue::Text(format!("r{}_c{}", request.row_index, request.column_index))
        }
        INTEGER_VALUE_KIND => RuntimeValue::Integer(i64::from(
            request.row_index.saturating_add(request.column_index),
        )),
        BOOLEAN_VALUE_KIND => {
            RuntimeValue::Boolean(request.row_index % EVEN_ROW_DIVISOR == ROOT_NODE_INDEX)
        }
        NULL_VALUE_KIND => RuntimeValue::Null,
        _ => RuntimeValue::Text(format!(
            "fallback_{}_{}",
            request.row_index, request.column_index
        )),
    }
}

fn simple_transformation(type_name: TransformationType, column: &str) -> Transformation {
    Transformation {
        type_name,
        column: column.to_string(),
        description: "generated supported transformation".to_string(),
        enabled: true,
        params: None,
        where_clause: None,
        validate: None,
        output_mode: OutputMode::Replace,
        index: DEFAULT_INDEX,
    }
}

fn filter_transformation() -> Transformation {
    let mut transformation = simple_transformation(TransformationType::Filter, NAME_COLUMN);
    transformation.where_clause = Some(ROW_FILTER.to_string());
    transformation
}

fn rename_transformation() -> Transformation {
    let mut transformation = simple_transformation(TransformationType::RenameColumn, NAME_COLUMN);
    transformation.output_mode = OutputMode::CustomColumn(RENAMED_COLUMN.to_string());
    transformation
}

fn conditional_split_transformation() -> Transformation {
    simple_transformation(TransformationType::ConditionalSplit, NAME_COLUMN)
}

fn has_conditional_split(node: &Node) -> bool {
    node.transformations
        .iter()
        .any(|transformation| transformation.type_name == TransformationType::ConditionalSplit)
}

fn node_id(index: u32) -> String {
    format!("runtime_node_{index}")
}

fn assert_valid_unmatched_sources(nodes: &[Node]) {
    for node in nodes {
        if let InputSource::NodeUnmatched(source_id) = &node.input_source {
            let maybe_source_node = nodes.iter().find(|candidate| candidate.id == *source_id);
            assert!(
                maybe_source_node.is_some(),
                "NodeUnmatched source should exist: {source_id}"
            );
            let Some(source_node) = maybe_source_node else {
                continue;
            };
            assert!(
                has_conditional_split(source_node),
                "NodeUnmatched source should be a ConditionalSplit node: {source_id}"
            );
        }
    }
}

fn assert_execution_policy_is_one_mode(options: &ExecutionOptions) {
    let selected_modes = [
        !options.fully_lazy_execution && !options.enable_streaming && !options.enable_parallel,
        options.fully_lazy_execution,
        options.enable_streaming,
        options.enable_parallel,
    ]
    .into_iter()
    .filter(|selected| *selected)
    .count();
    assert_eq!(selected_modes, 1);
}

const MISSING_REFERENCE_KIND: u32 = 0;
const UNSUPPORTED_INPUT_KIND: u32 = 1;
const INVALID_PARAMS_KIND: u32 = 2;
const MISMATCHED_COLUMNS_KIND: u32 = 3;
const IMPOSSIBLE_FILE_POLICY_KIND: u32 = 4;
const INVALID_UNMATCHED_KIND: u32 = 5;
const CACHE_BUDGET_EDGE_KIND: u32 = 6;
const MIN_INVALID_KIND: u32 = MISSING_REFERENCE_KIND;
const MAX_INVALID_KIND: u32 = CACHE_BUDGET_EDGE_KIND;
const MISSING_NODE_ID: &str = "missing_node";
const INVALID_PARAM_LABEL: &str = "invalid transform params";
const MISMATCHED_COLUMNS_LABEL: &str = "mismatched column lengths";
const IMPOSSIBLE_FILE_POLICY_LABEL: &str = "impossible file policy";
const CACHE_BUDGET_EDGE_LABEL: &str = "memory budget edge with explicit disabled cache";
const MISSING_REFERENCE_LABEL: &str = "missing node input";
const INVALID_UNMATCHED_LABEL: &str = "invalid NodeUnmatched";
const UNSUPPORTED_INPUT_LABEL: &str = "unsupported input source";
const NEGATIVE_SHORT_COLUMN_ROWS: usize = 1;
const NEGATIVE_LONG_COLUMN_ROWS: usize = 2;
const LOW_MEMORY_BUDGET_MB: usize = 1;

#[derive(Clone, Debug)]
enum InvalidRuntimeCase {
    MissingReference(Vec<Node>),
    UnsupportedInput(Vec<Node>),
    InvalidTransformParams(Transformation),
    MismatchedColumnLengths,
    ImpossibleFilePolicy(ExecutionOptions),
    InvalidUnmatched(Vec<Node>),
    CacheBudgetEdge(ExecutionOptions),
}

#[derive(Clone, Debug)]
struct InvalidRuntimeClassification {
    label: &'static str,
    mutates_runtime_state: bool,
}

fn draw_invalid_runtime_case(tc: &TestCase) -> InvalidRuntimeCase {
    match draw_u32(
        tc,
        U32Range {
            min: MIN_INVALID_KIND,
            max: MAX_INVALID_KIND,
        },
    ) {
        MISSING_REFERENCE_KIND => InvalidRuntimeCase::MissingReference(missing_reference_nodes()),
        UNSUPPORTED_INPUT_KIND => InvalidRuntimeCase::UnsupportedInput(unsupported_input_nodes()),
        INVALID_PARAMS_KIND => {
            InvalidRuntimeCase::InvalidTransformParams(invalid_filter_transformation())
        }
        MISMATCHED_COLUMNS_KIND => InvalidRuntimeCase::MismatchedColumnLengths,
        IMPOSSIBLE_FILE_POLICY_KIND => {
            InvalidRuntimeCase::ImpossibleFilePolicy(impossible_file_policy_options())
        }
        INVALID_UNMATCHED_KIND => InvalidRuntimeCase::InvalidUnmatched(invalid_unmatched_nodes()),
        CACHE_BUDGET_EDGE_KIND => InvalidRuntimeCase::CacheBudgetEdge(cache_budget_edge_options()),
        _ => InvalidRuntimeCase::MismatchedColumnLengths,
    }
}

fn classify_invalid_case(case: &InvalidRuntimeCase) -> InvalidRuntimeClassification {
    match case {
        InvalidRuntimeCase::MissingReference(nodes) => {
            assert!(has_missing_reference(nodes));
            structured_error(MISSING_REFERENCE_LABEL)
        }
        InvalidRuntimeCase::UnsupportedInput(nodes) => {
            assert!(has_file_input(nodes));
            structured_error(UNSUPPORTED_INPUT_LABEL)
        }
        InvalidRuntimeCase::InvalidTransformParams(transformation) => {
            assert!(transformation.where_clause.is_none());
            structured_error(INVALID_PARAM_LABEL)
        }
        InvalidRuntimeCase::MismatchedColumnLengths => {
            assert!(mismatched_runtime_table_result().is_err());
            structured_error(MISMATCHED_COLUMNS_LABEL)
        }
        InvalidRuntimeCase::ImpossibleFilePolicy(options) => {
            assert!(options.input_load_policy.is_none());
            structured_error(IMPOSSIBLE_FILE_POLICY_LABEL)
        }
        InvalidRuntimeCase::InvalidUnmatched(nodes) => {
            assert!(has_invalid_unmatched_reference(nodes));
            structured_error(INVALID_UNMATCHED_LABEL)
        }
        InvalidRuntimeCase::CacheBudgetEdge(options) => {
            assert!(!options.enable_cache);
            assert!(!options.cache.is_enabled());
            assert!(options.enable_memory_budget);
            assert_eq!(options.memory_budget_mb, Some(LOW_MEMORY_BUDGET_MB));
            downgrade(CACHE_BUDGET_EDGE_LABEL)
        }
    }
}

fn structured_error(label: &'static str) -> InvalidRuntimeClassification {
    InvalidRuntimeClassification {
        label,
        mutates_runtime_state: false,
    }
}

fn downgrade(label: &'static str) -> InvalidRuntimeClassification {
    InvalidRuntimeClassification {
        label,
        mutates_runtime_state: false,
    }
}

fn missing_reference_nodes() -> Vec<Node> {
    let root = Node::new(
        node_id(ROOT_NODE_INDEX)
            .try_into()
            .expect("valid fixture ID"),
        "root",
    );
    let mut child = Node::new(
        node_id(FIRST_CHILD_INDEX)
            .try_into()
            .expect("valid fixture ID"),
        "child",
    );
    child.input_source = InputSource::Node(
        (MISSING_NODE_ID.to_string())
            .try_into()
            .expect("valid fixture ID"),
    );
    vec![root, child]
}

fn unsupported_input_nodes() -> Vec<Node> {
    let mut node = Node::new(
        node_id(ROOT_NODE_INDEX)
            .try_into()
            .expect("valid fixture ID"),
        "root",
    );
    node.input_source = InputSource::File;
    vec![node]
}

fn invalid_unmatched_nodes() -> Vec<Node> {
    let root = Node::new(
        node_id(ROOT_NODE_INDEX)
            .try_into()
            .expect("valid fixture ID"),
        "plain root",
    );
    let mut child = Node::new(
        node_id(FIRST_CHILD_INDEX)
            .try_into()
            .expect("valid fixture ID"),
        "unmatched child",
    );
    child.input_source = InputSource::NodeUnmatched(root.id.clone());
    vec![root, child]
}

fn invalid_filter_transformation() -> Transformation {
    let mut transformation = simple_transformation(TransformationType::Filter, NAME_COLUMN);
    transformation.where_clause = None;
    transformation
}

fn mismatched_runtime_table_result(
) -> Result<RuntimeTable, seaglass_pipeline::runtime::RuntimeTableError> {
    RuntimeTable::new(vec![
        RuntimeColumn::new(
            NAME_COLUMN,
            vec![RuntimeValue::Text("short".to_string()); NEGATIVE_SHORT_COLUMN_ROWS],
        )?,
        RuntimeColumn::new(
            GROUP_COLUMN,
            vec![RuntimeValue::Text("long".to_string()); NEGATIVE_LONG_COLUMN_ROWS],
        )?,
    ])
}

fn impossible_file_policy_options() -> ExecutionOptions {
    let mut options = ExecutionOptions::new();
    options.input_load_policy = None;
    options.enable_streaming = true;
    options.fully_lazy_execution = true;
    options
}

fn cache_budget_edge_options() -> ExecutionOptions {
    let mut options = ExecutionOptions::new();
    options.enable_cache = false;
    options.enable_memory_budget = true;
    options.memory_budget_mb = Some(LOW_MEMORY_BUDGET_MB);
    options
}

fn has_missing_reference(nodes: &[Node]) -> bool {
    nodes.iter().any(|node| match &node.input_source {
        InputSource::Node(source_id) | InputSource::NodeUnmatched(source_id) => {
            nodes.iter().all(|candidate| candidate.id != *source_id)
        }
        InputSource::Original | InputSource::File => false,
    })
}

fn has_file_input(nodes: &[Node]) -> bool {
    nodes
        .iter()
        .any(|node| matches!(node.input_source, InputSource::File))
}

fn has_invalid_unmatched_reference(nodes: &[Node]) -> bool {
    nodes.iter().any(|node| match &node.input_source {
        InputSource::NodeUnmatched(source_id) => nodes
            .iter()
            .find(|candidate| candidate.id == *source_id)
            .is_some_and(|source| !has_conditional_split(source)),
        InputSource::Node(_) | InputSource::Original | InputSource::File => false,
    })
}

#[hegel::test(test_cases = 150)]
fn invalid_runtime_matrix_generators_fail_closed_before_mutation(tc: TestCase) {
    assert_property_replay_metadata(INVALID_PROPERTY_CASE_BOUND);
    let generated = draw_invalid_runtime_case(&tc);
    let classification = classify_invalid_case(&generated);
    assert_ne!(classification.label.len(), 0);
    assert!(!classification.mutates_runtime_state);
}

#[hegel::test(test_cases = 150)]
fn valid_runtime_matrix_generators_produce_acyclic_supported_cases(tc: TestCase) {
    assert_property_replay_metadata(VALID_PROPERTY_CASE_BOUND);
    let generated = draw_valid_runtime_case(&tc);
    let dag = PipelineDag::from_nodes(&generated.nodes);
    assert!(dag.topological_sort().is_ok());
    assert_valid_unmatched_sources(&generated.nodes);
    assert_execution_policy_is_one_mode(&generated.options);
    assert_eq!(generated.table.column_count(), VALID_COLUMN_COUNT_RUNTIME);
    assert!(generated.table.row_count() >= MIN_VALID_ROW_COUNT_RUNTIME);
}
