//! Runtime adapter for `POST /process` execution.
//!
//! The Axum route owns transport extraction, shared state, and response wiring.
//! This module owns the explicit bridge from the daemon's compatibility pipeline
//! and data-plane frame into the supported `seaglass-runtime` facade.

use chrono::{DateTime, Utc};
use polars::frame::DataFrame;
use seaglass_runtime::{ExecutionOptions, InMemoryRuntimeRequest};
use seaglass_types::pipeline::Pipeline;

#[derive(Debug)]
pub struct ProcessRuntimeRequest<'a> {
    pub pipeline: &'a Pipeline,
    pub input: DataFrame,
    pub execution_timestamp: DateTime<Utc>,
}

#[derive(Debug)]
pub struct ProcessRuntimeOutput {
    pub dataframe: DataFrame,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProcessRuntimeError {
    #[error("runtime input adapter failed: {reason}")]
    InputAdapter { reason: String },
    #[error("runtime execution failed: {reason}")]
    Execution { reason: String },
    #[error("runtime output adapter failed: {reason}")]
    OutputAdapter { reason: String },
}

pub fn execute_process_pipeline(
    request: ProcessRuntimeRequest<'_>,
) -> Result<ProcessRuntimeOutput, ProcessRuntimeError> {
    let input = seaglass_runtime::adapters::polars::data_frame_to_runtime_table(&request.input)
        .map_err(input_adapter_error)?;
    let output = seaglass_runtime::execute_in_memory(InMemoryRuntimeRequest {
        pipeline: request.pipeline.durable_spec(),
        input,
        options: runtime_options(request.execution_timestamp),
    })
    .map_err(runtime_execution_error)?
    .output;
    let dataframe = seaglass_runtime::adapters::polars::runtime_table_to_data_frame(output)
        .map_err(output_adapter_error)?;

    Ok(ProcessRuntimeOutput { dataframe })
}

fn runtime_options(execution_timestamp: DateTime<Utc>) -> ExecutionOptions {
    ExecutionOptions {
        execution_timestamp: Some(execution_timestamp),
        require_explicit_execution_timestamp: true,
        ..ExecutionOptions::default()
    }
}

fn input_adapter_error(error: seaglass_runtime::RuntimeError) -> ProcessRuntimeError {
    ProcessRuntimeError::InputAdapter {
        reason: error.to_string(),
    }
}

fn runtime_execution_error(error: seaglass_runtime::RuntimeError) -> ProcessRuntimeError {
    ProcessRuntimeError::Execution {
        reason: error.to_string(),
    }
}

fn output_adapter_error(error: seaglass_runtime::RuntimeError) -> ProcessRuntimeError {
    ProcessRuntimeError::OutputAdapter {
        reason: error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use seaglass_types::parsed::TransformationType;
    use seaglass_types::pipeline::{Node, Transformation};

    const NAME_COLUMN: &str = "name";
    const INPUT_NAME: &str = "alice";
    const EXPECTED_OUTPUT_NAME: &str = "ALICE";
    const UNKNOWN_COLUMN: &str = "missing";
    const NODE_ID: &str = "upper";
    const NODE_NAME: &str = "Uppercase";
    const EXPECTED_ROW_COUNT: usize = 1;
    const EXPECTED_COLUMN_COUNT: usize = 1;
    const FIXED_YEAR: i32 = 2026;
    const FIXED_MONTH: u32 = 6;
    const FIXED_DAY: u32 = 23;
    const FIXED_HOUR: u32 = 12;
    const FIXED_MINUTE: u32 = 34;
    const FIXED_SECOND: u32 = 56;

    #[test]
    fn execute_process_pipeline_runs_valid_runtime_request() {
        let input = ::polars::df!(NAME_COLUMN => [INPUT_NAME]).expect("input DataFrame builds");
        let output = execute_process_pipeline(ProcessRuntimeRequest {
            pipeline: &uppercase_pipeline(NAME_COLUMN),
            input,
            execution_timestamp: fixed_time(),
        })
        .expect("valid request should execute")
        .dataframe;

        assert_eq!(output.height(), EXPECTED_ROW_COUNT);
        assert_eq!(output.width(), EXPECTED_COLUMN_COUNT);
        assert!(
            output
                .column(NAME_COLUMN)
                .expect("output column should exist")
                .get(0)
                .expect("output row should exist")
                .to_string()
                .contains(EXPECTED_OUTPUT_NAME),
            "uppercase runtime output should contain transformed value"
        );
    }

    #[test]
    fn execute_process_pipeline_reports_runtime_failures() {
        let input = ::polars::df!(NAME_COLUMN => [INPUT_NAME]).expect("input DataFrame builds");
        let error = execute_process_pipeline(ProcessRuntimeRequest {
            pipeline: &uppercase_pipeline(UNKNOWN_COLUMN),
            input,
            execution_timestamp: fixed_time(),
        })
        .expect_err("missing transformation column should fail through runtime");

        match error {
            ProcessRuntimeError::Execution { reason } => assert!(
                !reason.is_empty(),
                "runtime execution error should keep a structured reason"
            ),
            other => panic!("expected execution error, got {other:?}"),
        }
    }

    fn fixed_time() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(
            FIXED_YEAR,
            FIXED_MONTH,
            FIXED_DAY,
            FIXED_HOUR,
            FIXED_MINUTE,
            FIXED_SECOND,
        )
        .single()
        .expect("fixed timestamp should be valid")
    }

    fn uppercase_pipeline(column: &str) -> Pipeline {
        let mut node = Node::new(NODE_ID, NODE_NAME);
        node.transformations.push(Transformation {
            type_name: TransformationType::UpperCase,
            column: column.to_string(),
            enabled: true,
            ..Transformation::default()
        });
        Pipeline::with_nodes(vec![node])
    }
}
