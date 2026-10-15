#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use chrono::{DateTime, Utc};
use seaglass_runtime::{
    execute_in_memory, ExecutionOptions, InMemoryRuntimeRequest, InputSource, NodeSpec, OutputMode,
    PipelineSpec, RuntimeColumn, RuntimeError, RuntimeTable, TransformationSpec,
};

const CREATED_AT: &str = "2026-06-09T00:00:00Z";
const EXECUTION_AT: &str = "2026-06-09T00:00:00Z";
const INPUT_COLUMN: &str = "name";
const HELLO_NODE_ID: &str = "hello_uppercase";
const HELLO_NODE_NAME: &str = "Hello Uppercase";
const UPPERCASE_TRANSFORM: &str = "UpperCase";
const TRANSFORM_DESCRIPTION: &str = "Uppercase hello names";
const FIRST_TRANSFORMATION_ORDER: u32 = 0;
const EXPECTED_ROW_COUNT: u32 = 2;
const EXPECTED_COLUMN_COUNT: u32 = 1;
const EXPECTED_NODES_EXECUTED: usize = 1;
const EXPECTED_VALIDATION_ERRORS: usize = 0;
const EXPECTED_VALIDATION_WARNINGS: usize = 0;
const INPUT_ALICE: &str = "alice";
const INPUT_BOB: &str = "bob";
const OUTPUT_ALICE: &str = "ALICE";
const OUTPUT_BOB: &str = "BOB";
const REPLAY_TIMESTAMP_ERROR: &str = "execution_timestamp is required for replay/audit execution";
const BACKEND_INTERNAL_POLARS_ERROR: &str = "PolarsError";
const BACKEND_INTERNAL_DATAFRAME: &str = "DataFrame";

#[test]
fn hello_pipeline_executes_backend_neutral_runtime_api() -> Result<(), Box<dyn std::error::Error>> {
    let result = execute_in_memory(InMemoryRuntimeRequest {
        pipeline: hello_pipeline(),
        input: hello_input()?,
        options: replay_options()?,
    })?;

    assert_eq!(result.output.row_count(), EXPECTED_ROW_COUNT);
    assert_eq!(result.output.column_count(), EXPECTED_COLUMN_COUNT);
    assert_eq!(result.metadata.nodes_executed, EXPECTED_NODES_EXECUTED);
    assert_eq!(result.validation.error_count, EXPECTED_VALIDATION_ERRORS);
    assert_eq!(
        result.validation.warning_count,
        EXPECTED_VALIDATION_WARNINGS
    );
    assert_eq!(
        result.output.column_display_values(INPUT_COLUMN)?,
        vec![OUTPUT_ALICE.to_string(), OUTPUT_BOB.to_string()]
    );
    Ok(())
}

#[test]
fn hello_pipeline_replay_request_without_timestamp_fails_closed(
) -> Result<(), Box<dyn std::error::Error>> {
    let error = execute_in_memory(InMemoryRuntimeRequest {
        pipeline: hello_pipeline(),
        input: hello_input()?,
        options: replay_options_missing_timestamp(),
    })
    .expect_err("replay request without timestamp should fail");

    let reason = execution_failure_reason(&error)?;
    assert!(
        reason.contains(REPLAY_TIMESTAMP_ERROR),
        "runtime error should name replay timestamp surface: {reason}"
    );
    assert!(
        !reason.contains(BACKEND_INTERNAL_POLARS_ERROR),
        "runtime error should not expose backend error types: {reason}"
    );
    assert!(
        !reason.contains(BACKEND_INTERNAL_DATAFRAME),
        "runtime error should not expose backend data structures: {reason}"
    );
    Ok(())
}

fn replay_options() -> Result<ExecutionOptions, Box<dyn std::error::Error>> {
    let mut options = ExecutionOptions::new();
    options.execution_timestamp =
        Some(DateTime::parse_from_rfc3339(EXECUTION_AT)?.with_timezone(&Utc));
    options.require_explicit_execution_timestamp = true;
    Ok(options)
}

fn replay_options_missing_timestamp() -> ExecutionOptions {
    let mut options = ExecutionOptions::new();
    options.require_explicit_execution_timestamp = true;
    options
}

fn hello_input() -> Result<RuntimeTable, Box<dyn std::error::Error>> {
    RuntimeTable::new(vec![RuntimeColumn::text(
        INPUT_COLUMN,
        [INPUT_ALICE, INPUT_BOB],
    )?])
    .map_err(Into::into)
}

fn hello_pipeline() -> PipelineSpec {
    let mut spec = PipelineSpec::new(CREATED_AT.to_string());
    spec.pipeline.push(NodeSpec {
        id: HELLO_NODE_ID.to_string(),
        name: HELLO_NODE_NAME.to_string(),
        input_source: InputSource::Original,
        join_source: None,
        position: None,
        validations: Vec::new(),
        transformations: vec![TransformationSpec {
            type_name: UPPERCASE_TRANSFORM.to_string(),
            column: INPUT_COLUMN.to_string(),
            description: TRANSFORM_DESCRIPTION.to_string(),
            enabled: true,
            params: None,
            where_clause: None,
            validate: None,
            output_mode: OutputMode::Replace,
            order: FIRST_TRANSFORMATION_ORDER,
        }],
    });
    spec
}

fn execution_failure_reason(error: &RuntimeError) -> Result<&str, String> {
    match error {
        RuntimeError::ExecutionFailed { reason, .. }
        | RuntimeError::ExecutionFailedWithReceipt { reason, .. } => Ok(reason.as_str()),
        other => Err(format!("expected execution failure, got {other:?}")),
    }
}
