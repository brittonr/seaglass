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
use polars::prelude::{AnyValue, Column, DataFrame, DataType, NamedFrom, Series};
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
    /// Provider source/sink receipts returned by the host.
    pub provider_receipts: Vec<seaglass_registry_model::ExecutionReceipt>,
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

/// Planned inputs for one Polars backend execution.
pub(crate) struct PlannedBackendRun<'a> {
    pub options: &'a ExecutionOptions,
    pub logical_plan: &'a LogicalPlan,
    pub plan: &'a ExecutionPlan,
    /// Per-execution digest memo the caller reuses for the final receipt.
    pub digest_memo: &'a crate::executor::frame_digest::FrameDigestMemo,
    pub export_effects: &'a Option<std::sync::Arc<crate::export_effects::ExportEffectLog>>,
    pub provider_receipts: &'a Option<std::sync::Arc<crate::host::first::ProviderReceiptLog>>,
    pub named_sources: &'a std::collections::BTreeMap<String, SharedDataFrame>,
    pub chunk_index: usize,
}

pub(crate) fn run_with_plan(
    pipeline: &mut Pipeline,
    input_data: Option<DataFrame>,
    run: PlannedBackendRun<'_>,
) -> Result<ExecutionResult, ExecutorError> {
    lower_logical_plan(run.logical_plan, run.plan)?;
    crate::executor::orchestrator::PipelineOrchestrator::run_with_plan(
        pipeline,
        input_data,
        run.options,
        run.plan,
        run.digest_memo,
        run.export_effects,
        run.provider_receipts,
        run.named_sources,
        run.chunk_index,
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
    let provider_receipts = execution.provider_receipts;

    Ok(RuntimeBackendExecution {
        output,
        metadata,
        receipt,
        provider_receipts,
    })
}

/// Convert a backend-neutral runtime table into the default backend frame.
///
/// Tables built from a backend frame return that frame unchanged, so dtypes
/// such as `Date`, `Datetime`, `Decimal`, `List`, and narrow integers survive.
/// Column-built tables are converted value by value.
pub fn runtime_table_to_data_frame(table: RuntimeTable) -> Result<DataFrame, RuntimeTableError> {
    if let Some(frame) = table.backing_frame() {
        return Ok(frame.clone());
    }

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
///
/// This wraps the frame without converting values; runtime values are
/// materialized on the first column-value read.
pub fn data_frame_to_runtime_table(
    data_frame: &DataFrame,
) -> Result<RuntimeTable, RuntimeTableError> {
    RuntimeTable::from_frame(data_frame.clone())
}

fn shared_data_frame_to_runtime_table(
    data_frame: &SharedDataFrame,
) -> Result<RuntimeTable, RuntimeTableError> {
    data_frame_to_runtime_table(data_frame.as_ref())
}

/// Materialize every frame column with the runtime per-value mapping.
pub(crate) fn runtime_columns_from_frame(data_frame: &DataFrame) -> Vec<RuntimeColumn> {
    data_frame
        .columns()
        .iter()
        .map(runtime_column_from_frame_column)
        .collect()
}

fn lower_logical_plan(
    logical_plan: &LogicalPlan,
    plan: &ExecutionPlan,
) -> Result<(), ExecutorError> {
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
        input_rows: None,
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

/// Convert one frame column with the runtime per-value mapping.
///
/// Frame shape (names, counts) is validated when the table is built, so this
/// conversion cannot fail.
pub(crate) fn runtime_column_from_frame_column(column: &Column) -> RuntimeColumn {
    let row_count = column.len();
    let mut values = Vec::with_capacity(row_count);
    for row_index in 0..row_count {
        // `Column::get` only rejects out-of-bounds indexes; `row_index < len`.
        let value = column
            .get(row_index)
            .map_or(RuntimeValue::Null, runtime_value_from_any_value);
        values.push(value);
    }
    RuntimeColumn::from_converted_values(column.name().to_string(), values)
}

/// Logical runtime type `runtime_column_from_frame_column` would infer.
///
/// Scalar dtypes with a fixed value mapping answer from metadata; every other
/// dtype converts the column to keep the inference identical.
pub(crate) fn runtime_data_type_from_frame_column(column: &Column) -> RuntimeDataType {
    let non_null_type = match column.dtype() {
        DataType::Null => return RuntimeDataType::Null,
        DataType::Boolean => RuntimeDataType::Boolean,
        DataType::String => RuntimeDataType::Text,
        DataType::Int8
        | DataType::Int16
        | DataType::Int32
        | DataType::Int64
        | DataType::UInt8
        | DataType::UInt16
        | DataType::UInt32 => RuntimeDataType::Integer,
        DataType::Float32 | DataType::Float64 => RuntimeDataType::Float,
        _ => return runtime_column_from_frame_column(column).data_type(),
    };
    if column.null_count() == column.len() {
        RuntimeDataType::Null
    } else {
        non_null_type
    }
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
        AnyValue::Int128(value) => match i64::try_from(value) {
            Ok(value) => RuntimeValue::Integer(value),
            Err(_) => RuntimeValue::Text(value.to_string()),
        },
        AnyValue::UInt128(value) => match i64::try_from(value) {
            Ok(value) => RuntimeValue::Integer(value),
            Err(_) => RuntimeValue::Text(value.to_string()),
        },
        AnyValue::Float32(value) => RuntimeValue::Float(f64::from(value)),
        AnyValue::Float64(value) => RuntimeValue::Float(value),
        // Previews, logs, and API payloads read these values, so show calendar text
        // (`2024-01-05`, `2024-01-05 10:30:00`) rather than the physical encoding.
        // Sliced frames yield the owned datetime variant; both render the same.
        AnyValue::DatetimeOwned(value, unit, time_zone) => {
            RuntimeValue::Text(AnyValue::Datetime(value, unit, time_zone.as_deref()).to_string())
        }
        temporal @ (AnyValue::Date(_)
        | AnyValue::Datetime(..)
        | AnyValue::Time(_)
        | AnyValue::Duration(..)) => RuntimeValue::Text(temporal.to_string()),
        AnyValue::List(series) | AnyValue::Array(series, _) => {
            RuntimeValue::Text(display_nested_series(&series))
        }
        other => RuntimeValue::Text(format!("{other:?}")),
    }
}

/// Render a list/array cell as compact text (`["a", "b"]`, `[1, 2]`) rather than Polars'
/// `List(shape: ...) ...` debug dump, matching the profile's `Top Value` form.
fn display_nested_series(series: &Series) -> String {
    let items = series
        .iter()
        .map(|value| match value {
            AnyValue::Null => "null".to_string(),
            AnyValue::String(value) => format!("{value:?}"),
            AnyValue::StringOwned(value) => format!("{value:?}"),
            AnyValue::List(inner) | AnyValue::Array(inner, _) => display_nested_series(&inner),
            scalar => runtime_value_from_any_value(scalar).as_display_text(),
        })
        .collect::<Vec<_>>();
    format!("[{}]", items.join(", "))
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
    fn wide_integer_columns_display_their_digits_not_a_debug_dump() {
        let data_frame = DataFrame::new(
            2,
            vec![Series::new("wide".into(), [i128::MAX, 1_i128]).into()],
        )
        .unwrap();

        let table = data_frame_to_runtime_table(&data_frame).unwrap();

        assert_eq!(
            table.column_display_values("wide").unwrap(),
            vec![i128::MAX.to_string(), "1".to_string()]
        );
        for value in table.column_display_values("wide").unwrap() {
            assert!(!value.contains("Int128("), "{value}");
        }
    }

    #[test]
    fn list_columns_display_as_compact_values_in_runtime_tables() {
        let data_frame = DataFrame::new(
            1,
            vec![
                Series::new("parts".into(), [Series::new("".into(), ["a", "b"])]).into(),
                Series::new("nums".into(), [Series::new("".into(), [1_i64, 2])]).into(),
            ],
        )
        .unwrap();

        let table = data_frame_to_runtime_table(&data_frame).unwrap();

        assert_eq!(
            table.column_display_values("parts").unwrap(),
            vec!["[\"a\", \"b\"]"]
        );
        assert_eq!(table.column_display_values("nums").unwrap(), vec!["[1, 2]"]);
        assert!(
            !table
                .column_display_values("parts")
                .unwrap()
                .first()
                .unwrap()
                .contains("shape:"),
            "the preview must not expose Polars' list debug dump"
        );
    }

    #[test]
    fn runtime_table_rejects_invalid_backend_frame_access() {
        let table =
            RuntimeTable::new(vec![RuntimeColumn::text("name", ["alice"]).unwrap()]).unwrap();

        let error = table.column("missing").unwrap_err();

        assert!(matches!(error, RuntimeTableError::MissingColumn { .. }));
    }

    const ROW_COUNT: usize = 2;
    const PREVIEW_ROWS: usize = 1;
    const FIRST_DAY: i32 = 19_000;
    const SECOND_DAY: i32 = 19_001;
    const FIRST_MILLIS: i64 = 1_700_000_000_000;
    const SECOND_MILLIS: i64 = 1_700_000_060_000;

    fn temporal_and_nested_frame() -> DataFrame {
        let days = Series::new("day".into(), [FIRST_DAY, SECOND_DAY])
            .cast(&DataType::Date)
            .unwrap();
        let instants = Series::new("at".into(), [FIRST_MILLIS, SECOND_MILLIS])
            .cast(&DataType::Datetime(
                polars::prelude::TimeUnit::Milliseconds,
                None,
            ))
            .unwrap();
        let counts = Series::new("count".into(), [1_i32, 2_i32]);
        let tags = Series::new(
            "tags".into(),
            [
                Series::new("".into(), [1_i64, 2_i64]),
                Series::new("".into(), [3_i64]),
            ],
        );
        DataFrame::new(
            ROW_COUNT,
            vec![days.into(), instants.into(), counts.into(), tags.into()],
        )
        .unwrap()
    }

    fn mixed_frame() -> DataFrame {
        let mut frame = temporal_and_nested_frame();
        let extra: Vec<Column> = vec![
            Series::new("name".into(), [Some("alice"), None]).into(),
            Series::new("big".into(), [1_u64, u64::MAX]).into(),
            Series::new("ratio".into(), [0.5_f32, 1.5_f32]).into(),
            Series::new("flag".into(), [Some(true), None]).into(),
            Series::new("missing".into(), [None::<i64>, None]).into(),
        ];
        for column in extra {
            frame.with_column(column).unwrap();
        }
        frame
    }

    /// The eager per-cell conversion `data_frame_to_runtime_table` used before
    /// tables became frame-backed.
    fn eager_reference_columns(frame: &DataFrame) -> Vec<RuntimeColumn> {
        frame
            .columns()
            .iter()
            .map(|column| {
                let values = (0..column.len())
                    .map(|row_index| runtime_value_from_any_value(column.get(row_index).unwrap()))
                    .collect();
                RuntimeColumn::new(column.name().to_string(), values).unwrap()
            })
            .collect()
    }

    #[test]
    fn frame_backed_table_roundtrips_temporal_and_nested_dtypes_losslessly() {
        let frame = temporal_and_nested_frame();

        let table = data_frame_to_runtime_table(&frame).unwrap();
        let roundtrip = runtime_table_to_data_frame(table).unwrap();

        assert_eq!(roundtrip.dtypes(), frame.dtypes());
        assert!(roundtrip.equals_missing(&frame));
    }

    const TEN_THIRTY_NANOS: i64 = 37_800_000_000_000;

    #[test]
    fn temporal_values_display_as_calendar_text() {
        let mut frame = temporal_and_nested_frame();
        let clock = Series::new("clock".into(), [TEN_THIRTY_NANOS, 0_i64])
            .cast(&DataType::Time)
            .unwrap();
        frame.with_column(Column::from(clock)).unwrap();
        let table = data_frame_to_runtime_table(&frame).unwrap();

        assert_eq!(
            table.column_display_values("day").unwrap(),
            ["2022-01-08", "2022-01-09"]
        );
        assert_eq!(
            table.column_display_values("at").unwrap(),
            ["2023-11-14 22:13:20", "2023-11-14 22:14:20"]
        );
        assert_eq!(
            table.column_display_values("clock").unwrap(),
            ["10:30:00", "00:00:00"]
        );
        // A sliced frame yields the owned datetime variant, which must read the same.
        assert_eq!(
            table
                .head(PREVIEW_ROWS)
                .column_display_values("at")
                .unwrap(),
            ["2023-11-14 22:13:20"]
        );
    }

    #[test]
    fn frame_backed_columns_match_eager_conversion() {
        let frame = mixed_frame();
        let expected = eager_reference_columns(&frame);
        let table = data_frame_to_runtime_table(&frame).unwrap();

        let expected_types: Vec<_> = expected
            .iter()
            .map(|column| (column.name().to_string(), column.data_type()))
            .collect();
        assert_eq!(table.column_data_types(), expected_types);
        assert_eq!(
            table.column_display_values("name").unwrap(),
            vec!["alice".to_string(), String::new()]
        );
        assert_eq!(table.columns(), expected.as_slice());
        assert_eq!(table, RuntimeTable::new(expected).unwrap());
        assert_eq!(table.row_count_usize(), ROW_COUNT);
    }

    #[test]
    fn frame_backed_head_matches_eager_conversion_of_leading_rows() {
        let frame = mixed_frame();
        let table = data_frame_to_runtime_table(&frame).unwrap();

        let preview = table.head(PREVIEW_ROWS);
        let column_preview = RuntimeTable::new(eager_reference_columns(&frame))
            .unwrap()
            .head(PREVIEW_ROWS);

        assert_eq!(preview.row_count_usize(), PREVIEW_ROWS);
        assert_eq!(
            preview.columns(),
            eager_reference_columns(&frame.head(Some(PREVIEW_ROWS))).as_slice()
        );
        assert_eq!(preview, column_preview);
    }

    #[test]
    fn frame_backed_table_rejects_empty_column_name() {
        let frame = DataFrame::new(
            ROW_COUNT,
            vec![Series::new(" ".into(), [1_i64, 2_i64]).into()],
        )
        .unwrap();

        let error = data_frame_to_runtime_table(&frame).unwrap_err();

        assert_eq!(error, RuntimeTableError::EmptyColumnName);
    }
}
