//! Default Polars backend adapter.
//!
//! This is the only backend implemented by this milestone. Public runtime
//! callers interact with `RuntimeTable`; this module converts those boundary
//! values to and from the current executor representation.

use crate::executor::planner::ExecutionPlan;
use crate::executor::{
    ExecutionFailureReceiptError, ExecutionOptions, ExecutionReceipt, ExecutionResult,
    ExecutorError,
};
use crate::logical::{BackendCapabilities, LogicalFeature, LogicalOperation, LogicalPlan};
use crate::runtime::{
    RuntimeBackend, RuntimeColumn, RuntimeDataType, RuntimeExecutionMetadata, RuntimePlanOutcome,
    RuntimeTable, RuntimeTableError, RuntimeValue,
};
use crate::schema::Pipeline;
use polars::prelude::{AnyValue, Column, DataFrame, NamedFrom, Series};
use seaglass_dataframe_model::shared_df::SharedDataFrame;
use thiserror::Error;

/// Runtime execution result produced by the default backend adapter.
#[derive(Debug, Clone)]
pub(crate) struct RuntimeBackendExecution {
    /// Backend-neutral output table.
    pub output: RuntimeTable,
    /// Backend-neutral metadata.
    pub metadata: RuntimeExecutionMetadata,
    /// Stable replayable execution receipt.
    pub receipt: ExecutionReceipt,
}

/// Error produced by the Polars backend adapter boundary.
#[derive(Debug, Error)]
pub enum PolarsBackendError {
    /// Runtime table could not be converted for execution.
    #[error("runtime table conversion failed: {0}")]
    TableConversion(String),
    /// Executor failed after backend selection.
    #[error("executor failed: {0}")]
    Execution(String),
    /// Executor failed and may include an audit receipt for the failure.
    #[error("executor failed: {0}")]
    ExecutionWithReceipt(ExecutionFailureReceiptError),
}

/// Capability set for the current default backend.
pub fn capabilities() -> BackendCapabilities {
    BackendCapabilities::new(
        RuntimeBackend::Polars.as_str(),
        [
            LogicalFeature::Expression,
            LogicalFeature::Filter,
            LogicalFeature::Aggregate,
            LogicalFeature::Join,
            LogicalFeature::Sort,
            LogicalFeature::Validation,
        ],
    )
}

pub(crate) fn run_with_plan(
    pipeline: &mut Pipeline,
    input_data: Option<DataFrame>,
    options: &ExecutionOptions,
    logical_plan: &LogicalPlan,
    plan: &ExecutionPlan,
) -> Result<ExecutionResult, ExecutorError> {
    lower_logical_plan(logical_plan, plan)?;
    crate::executor::orchestrator::PipelineOrchestrator::run_with_plan(
        pipeline, input_data, options, plan,
    )
}

pub(crate) fn execute_runtime_pipeline(
    pipeline: &mut Pipeline,
    input_table: Option<RuntimeTable>,
    options: ExecutionOptions,
) -> Result<RuntimeBackendExecution, PolarsBackendError> {
    let input_data = input_table
        .map(runtime_table_to_data_frame)
        .transpose()
        .map_err(|error| PolarsBackendError::TableConversion(error.to_string()))?;
    let execution =
        crate::executor::execute_pipeline_with_failure_receipt(pipeline, input_data, options)
            .map_err(PolarsBackendError::ExecutionWithReceipt)?;
    let output = shared_data_frame_to_runtime_table(&execution.output)
        .map_err(|error| PolarsBackendError::TableConversion(error.to_string()))?;
    let metadata = runtime_metadata_from_execution(&execution);
    let receipt = execution.receipt;

    Ok(RuntimeBackendExecution {
        output,
        metadata,
        receipt,
    })
}

/// Convert a backend-neutral runtime table into the default backend frame.
pub fn runtime_table_to_data_frame(table: RuntimeTable) -> Result<DataFrame, RuntimeTableError> {
    let mut columns = Vec::with_capacity(table.column_count_usize());
    for column in table.columns() {
        columns.push(column_to_polars(column));
    }

    DataFrame::new(table.row_count_usize(), columns).map_err(|error| {
        RuntimeTableError::BackendConversion {
            reason: error.to_string(),
        }
    })
}

/// Convert the default backend frame into a backend-neutral runtime table.
pub fn data_frame_to_runtime_table(
    data_frame: &DataFrame,
) -> Result<RuntimeTable, RuntimeTableError> {
    let mut columns = Vec::with_capacity(data_frame.width());
    for column in data_frame.columns() {
        columns.push(runtime_column_from_polars(column)?);
    }
    RuntimeTable::new(columns)
}

fn shared_data_frame_to_runtime_table(
    data_frame: &SharedDataFrame,
) -> Result<RuntimeTable, RuntimeTableError> {
    data_frame_to_runtime_table(data_frame.as_ref())
}

fn lower_logical_plan(
    logical_plan: &LogicalPlan,
    plan: &ExecutionPlan,
) -> Result<(), ExecutorError> {
    debug_assert!(logical_plan
        .nodes
        .iter()
        .all(|node| !node.id.trim().is_empty()));
    debug_assert!(plan.groups.iter().all(|group| !group.node_ids.is_empty()));
    let logical_node_count = logical_plan.nodes.len();
    let planned_node_count = plan
        .groups
        .iter()
        .map(|group| group.node_ids.len())
        .sum::<usize>();
    if logical_node_count != planned_node_count {
        return Err(ExecutorError::UnsupportedFeature(format!(
            "logical plan has {logical_node_count} nodes but execution plan has {planned_node_count} nodes"
        )));
    }

    for node in &logical_plan.nodes {
        for operation in &node.operations {
            if let LogicalOperation::Filter(predicate) = operation {
                if predicate.expression.trim().is_empty() {
                    return Err(ExecutorError::UnsupportedFeature(format!(
                        "logical filter in node '{}' has no predicate",
                        node.id
                    )));
                }
            }
        }
    }

    Ok(())
}

fn runtime_metadata_from_execution(execution: &ExecutionResult) -> RuntimeExecutionMetadata {
    RuntimeExecutionMetadata {
        backend: RuntimeBackend::Polars,
        nodes_executed: execution.nodes_executed,
        execution_time_ms: execution.execution_time,
        cache_hits: execution.cache_hits,
        cache_misses: execution.cache_misses,
        plan_outcome: RuntimePlanOutcome::from_policy_outcome(&execution.plan_outcome),
        decision_report: execution.decision_report.clone(),
        steel_transformations: Vec::new(),
    }
}

fn column_to_polars(column: &RuntimeColumn) -> Column {
    match column.data_type() {
        RuntimeDataType::Null | RuntimeDataType::Text => text_column_to_polars(column),
        RuntimeDataType::Boolean => boolean_column_to_polars(column),
        RuntimeDataType::Integer => integer_column_to_polars(column),
        RuntimeDataType::Float => float_column_to_polars(column),
    }
}

fn text_column_to_polars(column: &RuntimeColumn) -> Column {
    let values: Vec<Option<String>> = column
        .values()
        .iter()
        .map(|value| match value {
            RuntimeValue::Null => None,
            RuntimeValue::Text(value) => Some(value.clone()),
            other => Some(other.as_display_text()),
        })
        .collect();
    Series::new(column.name().into(), values).into()
}

fn boolean_column_to_polars(column: &RuntimeColumn) -> Column {
    let values: Vec<Option<bool>> = column
        .values()
        .iter()
        .map(|value| match value {
            RuntimeValue::Null => None,
            RuntimeValue::Boolean(value) => Some(*value),
            _ => None,
        })
        .collect();
    Series::new(column.name().into(), values).into()
}

fn integer_column_to_polars(column: &RuntimeColumn) -> Column {
    let values: Vec<Option<i64>> = column
        .values()
        .iter()
        .map(|value| match value {
            RuntimeValue::Null => None,
            RuntimeValue::Integer(value) => Some(*value),
            _ => None,
        })
        .collect();
    Series::new(column.name().into(), values).into()
}

fn float_column_to_polars(column: &RuntimeColumn) -> Column {
    let values: Vec<Option<f64>> = column
        .values()
        .iter()
        .map(|value| match value {
            RuntimeValue::Null => None,
            RuntimeValue::Integer(value) => Some(*value as f64),
            RuntimeValue::Float(value) => Some(*value),
            _ => None,
        })
        .collect();
    Series::new(column.name().into(), values).into()
}

fn runtime_column_from_polars(column: &Column) -> Result<RuntimeColumn, RuntimeTableError> {
    let mut values = Vec::with_capacity(column.len());
    for row_index in 0..column.len() {
        let value =
            column
                .get(row_index)
                .map_err(|error| RuntimeTableError::BackendConversion {
                    reason: format!("{}: {error}", column.name()),
                })?;
        values.push(runtime_value_from_any_value(value));
    }
    RuntimeColumn::new(column.name().to_string(), values)
}

fn runtime_value_from_any_value(value: AnyValue<'_>) -> RuntimeValue {
    match value {
        AnyValue::Null => RuntimeValue::Null,
        AnyValue::Boolean(value) => RuntimeValue::Boolean(value),
        AnyValue::String(value) => RuntimeValue::Text(value.to_string()),
        AnyValue::StringOwned(value) => RuntimeValue::Text(value.to_string()),
        AnyValue::Int8(value) => RuntimeValue::Integer(i64::from(value)),
        AnyValue::Int16(value) => RuntimeValue::Integer(i64::from(value)),
        AnyValue::Int32(value) => RuntimeValue::Integer(i64::from(value)),
        AnyValue::Int64(value) => RuntimeValue::Integer(value),
        AnyValue::UInt8(value) => RuntimeValue::Integer(i64::from(value)),
        AnyValue::UInt16(value) => RuntimeValue::Integer(i64::from(value)),
        AnyValue::UInt32(value) => RuntimeValue::Integer(i64::from(value)),
        AnyValue::UInt64(value) => match i64::try_from(value) {
            Ok(value) => RuntimeValue::Integer(value),
            Err(_) => RuntimeValue::Text(value.to_string()),
        },
        AnyValue::Float32(value) => RuntimeValue::Float(f64::from(value)),
        AnyValue::Float64(value) => RuntimeValue::Float(value),
        other => RuntimeValue::Text(format!("{other:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_table_roundtrips_through_default_backend_frame() {
        let table = RuntimeTable::new(vec![
            RuntimeColumn::text("name", ["alice", "bob"]).unwrap(),
            RuntimeColumn::integers("age", [30, 40]).unwrap(),
        ])
        .unwrap();

        let data_frame = runtime_table_to_data_frame(table.clone()).unwrap();
        let roundtrip = data_frame_to_runtime_table(&data_frame).unwrap();

        assert_eq!(roundtrip.column_names(), table.column_names());
        assert_eq!(roundtrip.row_count(), table.row_count());
        assert_eq!(
            roundtrip.column_display_values("name").unwrap(),
            vec!["alice", "bob"]
        );
    }

    #[test]
    fn runtime_table_rejects_invalid_backend_frame_access() {
        let table =
            RuntimeTable::new(vec![RuntimeColumn::text("name", ["alice"]).unwrap()]).unwrap();

        let error = table.column("missing").unwrap_err();

        assert!(matches!(error, RuntimeTableError::MissingColumn { .. }));
    }
}
