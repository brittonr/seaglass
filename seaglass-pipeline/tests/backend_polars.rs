#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_kernel::pipeline::{
    InputSource, NodeSpec, OutputMode, PipelineSpec, TransformationSpec,
};
use seaglass_pipeline::backend::select_backend_for_pipeline;
use seaglass_pipeline::executor::ExecutionOptions;
use seaglass_pipeline::runtime::{
    execute_in_memory, InMemoryRuntimeRequest, RuntimeBackend, RuntimeColumn, RuntimeTable,
};
use seaglass_types::parsed::TransformationType;
use seaglass_types::pipeline::{Node, Pipeline, Transformation};

const CREATED_AT: &str = "2026-04-24T00:00:00Z";
const NAME_COLUMN: &str = "name";
const NODE_ID: &str = "node_backend";
const NODE_NAME: &str = "Backend Selection";
const TRANSFORM_DESCRIPTION: &str = "Uppercase names";
const UPPERCASE_TRANSFORM: &str = "UpperCase";
const TRANSFORM_ORDER: u32 = 0;

fn must_ok<T, E: std::fmt::Display>(result: Result<T, E>, context: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => {
            assert!(false, "{context}: {error}");
            std::process::abort();
        }
    }
}

fn uppercase_spec() -> PipelineSpec {
    debug_assert_ne!(CREATED_AT.len(), 0);
    debug_assert_ne!(NODE_ID.len(), 0);

    let mut spec = PipelineSpec::new(CREATED_AT.to_string());
    spec.pipeline.push(NodeSpec {
        id: (NODE_ID.to_string()).try_into().expect("valid fixture ID"),
        name: NODE_NAME.to_string(),
        role: None,
        input_source: InputSource::Original,
        join_source: None,
        position: None,
        validations: Vec::new(),
        transformations: vec![TransformationSpec {
            type_name: UPPERCASE_TRANSFORM.to_string(),
            column: NAME_COLUMN.to_string(),
            description: TRANSFORM_DESCRIPTION.to_string(),
            enabled: true,
            params: None,
            where_clause: None,
            validate: None,
            output_mode: OutputMode::Replace,
            order: TRANSFORM_ORDER,
        }],
    });
    spec
}

fn runtime_table() -> RuntimeTable {
    let column = must_ok(
        RuntimeColumn::text(NAME_COLUMN, ["alice", "bob"]),
        "build backend input column",
    );
    must_ok(RuntimeTable::new(vec![column]), "build backend input table")
}

fn fixed_execution_timestamp() -> chrono::DateTime<chrono::Utc> {
    chrono::DateTime::parse_from_rfc3339(CREATED_AT)
        .map(|timestamp| timestamp.with_timezone(&chrono::Utc))
        .expect("backend fixture timestamp should be valid RFC3339")
}

fn runtime_options() -> ExecutionOptions {
    let mut options = ExecutionOptions::new();
    options.execution_timestamp = Some(fixed_execution_timestamp());
    options
}

#[test]
fn polars_backend_is_selected_once_for_runtime_execution() {
    let result = must_ok(
        execute_in_memory(InMemoryRuntimeRequest {
            pipeline: uppercase_spec(),
            input: runtime_table(),
            options: runtime_options(),
        }),
        "default backend execution should pass",
    );

    assert_eq!(result.metadata.backend, RuntimeBackend::Polars);
    assert_eq!(result.metadata.backend.as_str(), "polars");
    assert_eq!(
        result.metadata.nodes_executed,
        result.pipeline.pipeline.len()
    );
}

#[test]
fn backend_selection_accepts_logical_plan_before_execution() {
    let mut pipeline = Pipeline::new();
    let mut node = Node::new(("node_1").try_into().expect("valid fixture ID"), "Node 1");
    node.transformations.push(Transformation {
        type_name: TransformationType::Sort,
        column: String::new(),
        description: String::new(),
        enabled: true,
        params: None,
        where_clause: None,
        validate: None,
        output_mode: seaglass_types::pipeline::OutputMode::Replace,
        index: TRANSFORM_ORDER,
    });
    pipeline.pipeline.push(node);

    let selected = must_ok(
        select_backend_for_pipeline(&pipeline, &ExecutionOptions::new()),
        "select backend for logical plan",
    );

    assert_eq!(selected.backend, RuntimeBackend::Polars);
    assert_eq!(selected.logical_plan.nodes.len(), pipeline.pipeline.len());
}

#[test]
fn polars_backend_surfaces_invalid_runtime_spec_before_execution() {
    let mut spec = uppercase_spec();
    spec.pipeline.push(NodeSpec {
        id: (NODE_ID.to_string()).try_into().expect("valid fixture ID"),
        name: "duplicate".to_string(),
        role: None,
        input_source: InputSource::Original,
        join_source: None,
        position: None,
        validations: Vec::new(),
        transformations: Vec::new(),
    });

    let result = execute_in_memory(InMemoryRuntimeRequest {
        pipeline: spec,
        input: runtime_table(),
        options: runtime_options(),
    });

    assert!(result.is_err(), "duplicate node ids should fail");
}
