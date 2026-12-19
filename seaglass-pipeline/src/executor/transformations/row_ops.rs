//! Row-level transformations for the pipeline executor.
//!
//! This module contains transformations that operate on entire rows,
//! including filtering, sorting, deduplication, and export operations.
//!
//! Row-order contract:
//! - Filter preserves the input row sequence for retained rows.
//! - Sort is stable for rows with equal sort keys.
//! - Deduplicate preserves the source order of retained rows for `first`,
//!   `last`, and `none` keep strategies.
//! - Export preserves the DataFrame row sequence it receives.

use crate::executor::data_format::{
    validate_native_file_sink_request, DataFrameWriteTarget, NativeFileSinkLimits,
    NativeFileSinkPolicyRequest, NativeFileSinkShape,
};
use crate::executor::output_path_policy::RelativeOutputPath;
use crate::executor::ExecutorError;
use crate::schema::Transformation;
use polars::prelude::*;
use seaglass_data_io::formats::CsvDelimiter;
use seaglass_dataframe_model::polars_engine::InMemoryCollect;
use seaglass_transform_polars::data_param_contracts::{
    parse_deduplicate_params, parse_sort_params, DataParamContractError, DeduplicateKeep,
};
use std::collections::HashMap;
use std::sync::Arc;

const EXPORT_PARAM_CSV_DELIMITER: &str = "csv_delimiter";
const EXPORT_PARAM_FORMAT: &str = "format";
const EXPORT_PARAM_MAX_COLUMNS: &str = "max_columns";
const EXPORT_PARAM_MAX_ESTIMATED_BYTES: &str = "max_estimated_bytes";
const EXPORT_PARAM_MAX_ROWS: &str = "max_rows";
const EXPORT_PARAM_MAX_SCHEMA_FIELDS: &str = "max_schema_fields";
const EXPORT_PARAM_OUTPUT_PATH: &str = "output_path";
const EXPORT_PARAM_OVERWRITE: &str = "overwrite";
const EXPORT_DEFAULT_FORMAT: &str = "csv";
pub(crate) const EXPORT_FORMAT_CSV: &str = "csv";
pub(crate) const EXPORT_FORMAT_EXCEL: &str = "excel";
pub(crate) const EXPORT_FORMAT_JSON: &str = "json";
pub(crate) const EXPORT_FORMAT_PARQUET: &str = "parquet";
/// Arrow IPC (`arrow`, `.ipc`, `.feather`); native only.
pub(crate) const EXPORT_FORMAT_ARROW: &str = "arrow";

fn row_count_for_debug(row_count: usize) -> Result<u64, ExecutorError> {
    u64::try_from(row_count).map_err(|_| {
        ExecutorError::TransformationFailed(
            "row count exceeds u64 range for debug logging".to_string(),
        )
    })
}

fn data_param_error(error: DataParamContractError) -> ExecutorError {
    ExecutorError::TransformationFailed(error.to_string())
}

fn deduplicate_keep_strategy(keep: DeduplicateKeep) -> UniqueKeepStrategy {
    match keep {
        DeduplicateKeep::First => UniqueKeepStrategy::First,
        DeduplicateKeep::Last => UniqueKeepStrategy::Last,
        DeduplicateKeep::None => UniqueKeepStrategy::None,
    }
}

/// Apply a filter transformation to a DataFrame
pub fn apply_filter_transformation(
    df: DataFrame,
    transformation: &Transformation,
) -> Result<DataFrame, ExecutorError> {
    use crate::debug::TransformationDebugger;

    let condition_expr = get_condition_expr(transformation)?;

    let initial_rows = df.height();

    let result = df
        .lazy()
        .filter(condition_expr)
        .collect_in_memory()
        .map_err(|e| ExecutorError::TransformationFailed(format!("Filter failed: {e}")))?;

    let final_rows = result.height();

    // Log WHERE clause evaluation
    if let Some(where_clause) = &transformation.where_clause {
        TransformationDebugger::log_where_clause_evaluation(
            where_clause,
            row_count_for_debug(initial_rows)?,
            row_count_for_debug(final_rows)?,
        );
    }

    Ok(result)
}

fn parse_optional_bool_param(
    params: &HashMap<String, String>,
    key: &str,
    default: bool,
    transform_name: &str,
) -> Result<bool, ExecutorError> {
    debug_assert_ne!(key.len(), 0, "bool parameter key must not be empty");
    debug_assert_ne!(
        transform_name.len(),
        0,
        "transform name must not be empty when parsing booleans"
    );

    match params.get(key) {
        Some(value) => value.parse::<bool>().map_err(|_| {
            ExecutorError::TransformationFailed(format!(
                "{transform_name} transformation has invalid '{key}' value '{value}'; expected 'true' or 'false'"
            ))
        }),
        None => Ok(default),
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn dataframe_to_json_array_string(df: &DataFrame) -> Result<String, ExecutorError> {
    let mut buffer = std::io::Cursor::new(Vec::new());
    let mut df_clone = df.clone();
    JsonWriter::new(&mut buffer)
        .with_json_format(JsonFormat::Json)
        .finish(&mut df_clone)
        .map_err(|e| {
            ExecutorError::TransformationFailed(format!("JSON serialization failed: {e}"))
        })?;
    let json = String::from_utf8(buffer.into_inner()).map_err(|e| {
        ExecutorError::TransformationFailed(format!("JSON output was not valid UTF-8: {e}"))
    })?;

    debug_assert!(
        serde_json::from_str::<serde_json::Value>(&json)
            .map(|value| value.is_array())
            .unwrap_or(false),
        "JSON export helper must produce a JSON array"
    );
    Ok(json)
}

/// Apply a sort transformation to a DataFrame
pub fn apply_sort_transformation(
    df: DataFrame,
    transformation: &Transformation,
) -> Result<DataFrame, ExecutorError> {
    let params = transformation.params.as_ref().ok_or_else(|| {
        ExecutorError::TransformationFailed("Sort transformation requires parameters".to_string())
    })?;
    let sort = parse_sort_params(params, &transformation.column).map_err(data_param_error)?;
    let sort_exprs: Vec<Expr> = sort
        .columns
        .iter()
        .map(|spec| col(spec.column.as_str()))
        .collect();
    let descending = sort
        .columns
        .iter()
        .map(|spec| spec.descending)
        .collect::<Vec<_>>();

    df.lazy()
        .sort_by_exprs(
            &sort_exprs,
            SortMultipleOptions::new()
                .with_order_descending_multi(descending)
                .with_nulls_last(sort.nulls_last)
                .with_maintain_order(true),
        )
        .collect_in_memory()
        .map_err(|e| ExecutorError::TransformationFailed(format!("Sort failed: {e}")))
}

/// Apply a deduplicate transformation to a DataFrame
pub fn apply_deduplicate_transformation(
    df: DataFrame,
    transformation: &Transformation,
) -> Result<DataFrame, ExecutorError> {
    debug_assert_ne!(
        transformation.type_name.as_str().trim().len(),
        0,
        "deduplicate transformation type must not be empty"
    );
    debug_assert_eq!(
        df.width(),
        df.get_column_names().len(),
        "DataFrame width must match columns"
    );

    let empty_params = HashMap::new();
    let params = transformation.params.as_ref().unwrap_or(&empty_params);
    let deduplicate = parse_deduplicate_params(params).map_err(data_param_error)?;
    let unique_keep = deduplicate_keep_strategy(deduplicate.keep);
    let available: Vec<&str> = df
        .get_column_names()
        .iter()
        .map(|name| name.as_str())
        .collect();
    ensure_deduplicate_columns_exist(&deduplicate.columns, &available)?;

    let dataframe = if deduplicate.columns.is_empty() {
        df.lazy()
            .unique_stable(None, unique_keep)
            .collect_in_memory()
    } else {
        let names: Arc<[PlSmallStr]> = deduplicate
            .columns
            .iter()
            .map(|column| PlSmallStr::from(column.as_str()))
            .collect();
        // Strict: a misspelled key must fail, not silently dedup on the other keys.
        let selector = Selector::ByName {
            names,
            strict: true,
        };
        df.lazy()
            .unique_stable(Some(selector), unique_keep)
            .collect_in_memory()
    };

    dataframe.map_err(|e| ExecutorError::TransformationFailed(format!("Deduplicate failed: {e}")))
}

/// Refuse a deduplicate column the frame does not have with the wording the rest of the
/// executor uses; Polars' strict selector reported `not found: "x" not found`.
pub(crate) fn ensure_deduplicate_columns_exist(
    columns: &[String],
    available: &[&str],
) -> Result<(), ExecutorError> {
    for column in columns {
        if !available.iter().any(|name| name == column) {
            return Err(ExecutorError::TransformationFailed(format!(
                "unable to find column \"{column}\"; valid columns: {available:?}"
            )));
        }
    }
    Ok(())
}

/// Validated export configuration extracted from transformation parameters.
/// Functional core: pure data extraction with no I/O or logging.
#[derive(Debug)]
pub struct ExportConfig {
    pub output_path: RelativeOutputPath,
    pub format: String,
    pub overwrite: bool,
    pub csv_separator: CsvDelimiter,
    pub limits: NativeFileSinkLimits,
}

pub(crate) fn resolve_export_format(params: &HashMap<String, String>) -> String {
    match params.get(EXPORT_PARAM_FORMAT) {
        // `io.output_format` accepts the Excel extensions as names, so an `Export` that uses
        // one means Excel too instead of failing as an unsupported export format.
        Some(format) => match format.to_lowercase().as_str() {
            "xlsx" | "xls" => EXPORT_FORMAT_EXCEL.to_string(),
            "ipc" | "feather" => EXPORT_FORMAT_ARROW.to_string(),
            other => other.to_string(),
        },
        None => EXPORT_DEFAULT_FORMAT.to_string(),
    }
}

fn parse_optional_usize_param(
    params: &HashMap<String, String>,
    key: &str,
    default: usize,
) -> Result<usize, ExecutorError> {
    match params.get(key) {
        Some(value) => value.parse::<usize>().map_err(|_| {
            ExecutorError::TransformationFailed(format!(
                "Export transformation has invalid '{key}' value '{value}'; expected a non-negative integer"
            ))
        }),
        None => Ok(default),
    }
}

fn export_limits_from_params(
    params: &HashMap<String, String>,
) -> Result<NativeFileSinkLimits, ExecutorError> {
    let defaults = NativeFileSinkLimits::default();
    Ok(NativeFileSinkLimits {
        max_rows: parse_positive_export_limit(params, EXPORT_PARAM_MAX_ROWS, defaults.max_rows)?,
        max_columns: parse_positive_export_limit(
            params,
            EXPORT_PARAM_MAX_COLUMNS,
            defaults.max_columns,
        )?,
        max_schema_fields: parse_positive_export_limit(
            params,
            EXPORT_PARAM_MAX_SCHEMA_FIELDS,
            defaults.max_schema_fields,
        )?,
        max_estimated_bytes: parse_positive_export_limit(
            params,
            EXPORT_PARAM_MAX_ESTIMATED_BYTES,
            defaults.max_estimated_bytes,
        )?,
    })
}

fn parse_positive_export_limit(
    params: &HashMap<String, String>,
    key: &str,
    default: usize,
) -> Result<usize, ExecutorError> {
    let value = parse_optional_usize_param(params, key, default)?;
    if value == 0 {
        return Err(ExecutorError::TransformationFailed(format!(
            "Export transformation has invalid '{key}' value '0'; expected a positive integer"
        )));
    }
    Ok(value)
}

fn is_supported_export_format(format: &str) -> bool {
    // `ipc` and `feather` are the Arrow IPC extensions' names; `resolve_export_format`
    // maps them to `arrow`, so Export accepts them like `xlsx` for `excel`.
    matches!(
        format,
        EXPORT_FORMAT_CSV
            | EXPORT_FORMAT_EXCEL
            | EXPORT_FORMAT_JSON
            | EXPORT_FORMAT_PARQUET
            | EXPORT_FORMAT_ARROW
            | "ipc"
            | "feather"
    )
}

pub(crate) fn redacted_output_path_error_reason(error: ExecutorError) -> String {
    match error {
        ExecutorError::OutputPathRejected { reason, .. } => {
            export_output_path_policy_reason(reason)
        }
        other => other.to_string(),
    }
}

fn export_output_path_policy_reason(reason: String) -> String {
    if reason.contains("existing output requires explicit overwrite policy") {
        return "existing output requires explicit overwrite policy; pass overwrite=true to replace it"
            .to_string();
    }
    reason
}

/// Extract and validate export configuration from transformation parameters.
/// Functional core: pure parameter extraction — no I/O, no logging.
pub fn build_export_config(transformation: &Transformation) -> Result<ExportConfig, ExecutorError> {
    let params = transformation.params.as_ref().ok_or_else(|| {
        ExecutorError::TransformationFailed("Export transformation requires parameters".to_string())
    })?;

    let output_path_text = params.get(EXPORT_PARAM_OUTPUT_PATH).ok_or_else(|| {
        ExecutorError::TransformationFailed(
            "Export transformation requires 'output_path' parameter".to_string(),
        )
    })?;
    let output_path = RelativeOutputPath::try_from(output_path_text.as_str()).map_err(|error| {
        let reason = redacted_output_path_error_reason(error);
        ExecutorError::TransformationFailed(format!(
            "Export transformation rejected output_path authority: {reason}"
        ))
    })?;

    let format = resolve_export_format(params);

    let is_overwrite = parse_optional_bool_param(params, EXPORT_PARAM_OVERWRITE, false, "Export")?;
    let limits = export_limits_from_params(params)?;

    let csv_separator = if format == EXPORT_FORMAT_CSV {
        let separator_text = params.get(EXPORT_PARAM_CSV_DELIMITER).ok_or_else(|| {
            ExecutorError::TransformationFailed(
                "CSV delimiter parameter is required for CSV exports".to_string(),
            )
        })?;
        CsvDelimiter::from_string(separator_text).map_err(|e| {
            ExecutorError::TransformationFailed(format!("Invalid CSV delimiter: {e}"))
        })?
    } else {
        CsvDelimiter::Comma
    };

    if !is_supported_export_format(format.as_str()) {
        return Err(ExecutorError::TransformationFailed(format!(
            "Unsupported export format: {format}"
        )));
    }

    debug_assert!(
        is_supported_export_format(format.as_str()),
        "export format must be validated before config construction"
    );

    Ok(ExportConfig {
        output_path,
        format,
        overwrite: is_overwrite,
        csv_separator,
        limits,
    })
}

/// Functional core: validate Export sink policy and DataFrame shape before writer effects.
pub fn validate_export_sink_policy(
    config: &ExportConfig,
    df: &DataFrame,
) -> Result<(), ExecutorError> {
    let shape = NativeFileSinkShape::from_dataframe(df);
    let target = DataFrameWriteTarget::new(&config.output_path, config.format.as_str())
        .with_overwrite(config.overwrite)
        .with_limits(config.limits);
    validate_native_file_sink_request(NativeFileSinkPolicyRequest::new(target, shape))?;
    Ok(())
}

/// Shell request emitted by the export transformation core.
#[derive(Debug, Clone, Copy)]
pub struct ExportSinkRequest<'a> {
    pub dataframe: &'a DataFrame,
    pub config: &'a ExportConfig,
}

/// Imperative export side-effect boundary. Only a successful publication returns
/// its effective CSV policy; errors must never be recorded as published effects.
pub trait ExportSink {
    fn export(
        &mut self,
        request: ExportSinkRequest<'_>,
    ) -> Result<seaglass_platform_core::download::payload::Exported<()>, ExecutorError>;
}

/// Apply an export transformation to a DataFrame using an explicit side-effect adapter.
pub fn apply_export_transformation_with_sink<S: ExportSink + ?Sized>(
    df: DataFrame,
    transformation: &Transformation,
    sink: &mut S,
) -> Result<DataFrame, ExecutorError> {
    export_dataframe_with_sink(&df, transformation, sink)?;
    Ok(df)
}

/// Validate and export the DataFrame at this transformation's position without
/// copying it or changing the value carried to subsequent transformations.
pub(crate) fn export_dataframe_with_sink<S: ExportSink + ?Sized>(
    df: &DataFrame,
    transformation: &Transformation,
    sink: &mut S,
) -> Result<seaglass_platform_core::download::payload::Exported<()>, ExecutorError> {
    let config = build_export_config(transformation)?;
    validate_export_sink_policy(&config, df)?;
    sink.export(ExportSinkRequest {
        dataframe: df,
        config: &config,
    })
}

/// Apply an export transformation to a DataFrame.
/// Compatibility shell: keeps current writer/download behavior through the default adapter.
pub fn apply_export_transformation(
    df: DataFrame,
    transformation: &Transformation,
) -> Result<DataFrame, ExecutorError> {
    let mut sink = crate::export_effects::DefaultExportSink;
    apply_export_transformation_with_sink(df, transformation, &mut sink)
}

/// Get condition expression from transformation WHERE clause.
///
/// Resolution order:
/// 1. `transformation.where_clause` (top-level field)
/// 2. `params["where_clause"]`
/// 3. `params["condition"]`
///
/// More than one non-blank source is refused as ambiguous.
fn get_condition_expr(transformation: &Transformation) -> Result<Expr, ExecutorError> {
    debug_assert_ne!(
        transformation.type_name.as_str().trim().len(),
        0,
        "filter transformation type must not be empty"
    );
    debug_assert!(
        transformation
            .params
            .as_ref()
            .map(|params| params.keys().all(|key| !key.trim().is_empty()))
            .unwrap_or(true),
        "filter parameter keys must not be empty"
    );

    let top_level = transformation
        .where_clause
        .as_deref()
        .filter(|s| !s.trim().is_empty());
    let params = transformation.params.as_ref();
    let condition = params
        .and_then(|p| p.get("condition").map(String::as_str))
        .filter(|s| !s.trim().is_empty());
    let alias = params
        .and_then(|p| p.get("where_clause").map(String::as_str))
        .filter(|s| !s.trim().is_empty());
    if condition.is_some() && alias.is_some() {
        return Err(ExecutorError::TransformationFailed(
            "Filter parameter 'where_clause': cannot be combined with 'condition'; set only one of them"
                .to_string(),
        ));
    }
    if top_level.is_some() && (condition.is_some() || alias.is_some()) {
        return Err(ExecutorError::TransformationFailed(
            "Filter parameter 'where_clause': cannot be combined with params.condition or params.where_clause; set one predicate"
                .to_string(),
        ));
    }

    let clause = top_level.or(alias).or(condition).ok_or_else(|| {
        ExecutorError::TransformationFailed(
            "Filter requires 'where_clause' field or 'condition' parameter".to_string(),
        )
    })?;

    let adapter = seaglass_sql::WhereClauseAdapter::new();
    adapter.parse_where_clause(clause).map_err(|e| {
        ExecutorError::TransformationFailed(format!("Failed to parse WHERE clause '{clause}': {e}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    const CSV_DELIMITER: &str = ",";
    const FIRST_ROW_VALUE: &str = "alice";
    const SECOND_ROW_VALUE: &str = "bob";
    const OVERSIZE_ROW_LIMIT: &str = "1";

    #[test]
    fn filter_condition_refuses_conflicting_predicate_sources() {
        let mut params_conflict = Transformation::new("Filter", "*", "filter");
        params_conflict.params = Some(HashMap::from([
            ("condition".to_string(), "id > 0".to_string()),
            ("where_clause".to_string(), "id > 1".to_string()),
        ]));
        let error = get_condition_expr(&params_conflict).expect_err("params conflict");
        assert!(error.to_string().contains("cannot be combined"), "{error}");

        let mut top_conflict = Transformation::new("Filter", "*", "filter");
        top_conflict.where_clause = Some("id > 0".to_string());
        top_conflict.params = Some(HashMap::from([(
            "condition".to_string(),
            "id > 1".to_string(),
        )]));
        let error = get_condition_expr(&top_conflict).expect_err("top-level conflict");
        assert!(
            error
                .to_string()
                .contains("params.condition or params.where_clause"),
            "{error}"
        );
    }

    #[test]
    fn excel_extension_aliases_resolve_to_the_excel_export_format() {
        let resolve = |format: &str| {
            let mut params = HashMap::new();
            params.insert(EXPORT_PARAM_FORMAT.to_string(), format.to_string());
            resolve_export_format(&params)
        };

        for alias in ["excel", "xlsx", "XLSX", "xls", "XLS"] {
            assert_eq!(resolve(alias), EXPORT_FORMAT_EXCEL, "{alias}");
        }
        assert_eq!(resolve("csv"), EXPORT_FORMAT_CSV);
        assert_eq!(resolve("Parquet"), EXPORT_FORMAT_PARQUET);
        assert_eq!(resolve("json"), EXPORT_FORMAT_JSON);
    }

    #[derive(Default)]
    struct RecordingExportSink {
        call_count: usize,
        observed_format: Option<String>,
        observed_output_path: Option<String>,
        observed_height: Option<usize>,
    }

    impl ExportSink for RecordingExportSink {
        fn export(
            &mut self,
            request: ExportSinkRequest<'_>,
        ) -> Result<seaglass_platform_core::download::payload::Exported<()>, ExecutorError>
        {
            self.call_count = self.call_count.saturating_add(1);
            self.observed_format = Some(request.config.format.clone());
            self.observed_output_path = Some(request.config.output_path.display().to_string());
            self.observed_height = Some(request.dataframe.height());
            Ok(seaglass_platform_core::download::payload::Exported::csv(
                (),
                seaglass_platform_core::download::payload::CsvFormulaPolicy::Escape,
            ))
        }
    }

    fn export_transformation(output_path_text: &str) -> Transformation {
        Transformation::new("Export", "", "test export").with_params(HashMap::from([
            (
                EXPORT_PARAM_OUTPUT_PATH.to_string(),
                output_path_text.to_string(),
            ),
            (
                EXPORT_PARAM_FORMAT.to_string(),
                EXPORT_FORMAT_CSV.to_string(),
            ),
            (
                EXPORT_PARAM_CSV_DELIMITER.to_string(),
                CSV_DELIMITER.to_string(),
            ),
        ]))
    }

    fn export_transformation_with_row_limit(
        output_path_text: &str,
        max_rows: &str,
    ) -> Transformation {
        let mut transformation = export_transformation(output_path_text);
        transformation.set_param(EXPORT_PARAM_MAX_ROWS.to_string(), max_rows.to_string());
        transformation
    }

    fn export_test_output_path(stem: &str) -> String {
        format!("target/tmp/{stem}-{}.csv", std::process::id())
    }

    fn remove_test_output_if_present(path: &str) {
        match std::fs::remove_file(path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => panic!("failed to remove stale export test output '{path}': {error}"),
        }
    }

    fn export_test_frame() -> DataFrame {
        df!("name" => [FIRST_ROW_VALUE, SECOND_ROW_VALUE]).expect("export test frame should build")
    }

    #[test]
    fn export_refuses_a_zero_sink_limit() {
        let transformation = export_transformation_with_row_limit("zero.csv", "0");
        let error =
            build_export_config(&transformation).expect_err("a zero Export row limit is invalid");
        assert!(
            error.to_string().contains("must be a positive integer")
                || error.to_string().contains("positive integer"),
            "{error}"
        );
    }

    #[test]
    fn export_transformation_with_sink_delegates_after_policy_accepts() {
        let output_path = export_test_output_path("export-policy-accepted");
        remove_test_output_if_present(&output_path);
        let transformation = export_transformation(&output_path);
        let input = export_test_frame();
        let input_height = input.height();
        let input_width = input.width();
        let mut sink = RecordingExportSink::default();

        let output = apply_export_transformation_with_sink(input, &transformation, &mut sink)
            .expect("valid export request should call the shell sink");

        assert_eq!(output.height(), input_height);
        assert_eq!(output.width(), input_width);
        assert_eq!(sink.call_count, 1);
        assert_eq!(sink.observed_format.as_deref(), Some(EXPORT_FORMAT_CSV));
        assert_eq!(
            sink.observed_output_path.as_deref(),
            Some(output_path.as_str())
        );
        assert_eq!(sink.observed_height, Some(input_height));
        assert!(
            !Path::new(&output_path).exists(),
            "recording sink must not create output files"
        );
    }

    #[test]
    fn export_transformation_rejects_oversize_before_sink_effect() {
        let output_path = export_test_output_path("export-policy-oversize");
        remove_test_output_if_present(&output_path);
        let transformation = export_transformation_with_row_limit(&output_path, OVERSIZE_ROW_LIMIT);
        let input = export_test_frame();
        let mut sink = RecordingExportSink::default();

        let error = apply_export_transformation_with_sink(input, &transformation, &mut sink)
            .expect_err("oversize export request should fail before shell sink");

        assert!(matches!(
            error,
            ExecutorError::OutputRowLimitExceeded { .. }
        ));
        assert_eq!(sink.call_count, 0);
        assert!(
            !Path::new(&output_path).exists(),
            "policy rejection must not create output files"
        );
    }
}
