//! Live preview execution and input decoding for the daemon.

/// Default bounded row count returned in a live preview response.
pub const DEFAULT_LIVE_PREVIEW_MAX_ROWS: u32 = 100;
/// Hard upper bound on rows serialized in a single live preview response.
pub const HARD_LIVE_PREVIEW_MAX_ROWS: u32 = 1_000;

const HARD_MAX_ROWS_U16: u16 = 1_000;

const fn default_none<T>() -> Option<T> {
    None
}

const fn default_empty_vec<T>() -> Vec<T> {
    Vec::new()
}

const fn default_true() -> bool {
    true
}

const fn default_max_rows() -> u32 {
    DEFAULT_LIVE_PREVIEW_MAX_ROWS
}

/// Request payload for daemon live preview evaluation.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LivePreviewRequest {
    /// Optional Nickel pipeline source override; when omitted, the daemon's loaded pipeline runs.
    /// Process-port configs are never read from this source.
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub pipeline_source: Option<String>,
    /// Optional inline CSV table input; when omitted, provider source endpoints supply rows.
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub input_csv: Option<String>,
    /// Optional structured JSON row input; mutually exclusive with `input_csv`.
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub input_rows: Option<Vec<std::collections::BTreeMap<String, serde_json::Value>>>,
    /// Run in dry-run mode (defaults to `true` for safe live preview).
    #[serde(default = "default_true")]
    pub dry_run: bool,
    /// Maximum preview rows to include in the response (clamped to `HARD_LIVE_PREVIEW_MAX_ROWS`).
    #[serde(default = "default_max_rows")]
    pub max_rows: u32,
}

impl Default for LivePreviewRequest {
    fn default() -> Self {
        Self {
            pipeline_source: None,
            input_csv: None,
            input_rows: None,
            dry_run: true,
            max_rows: DEFAULT_LIVE_PREVIEW_MAX_ROWS,
        }
    }
}

/// Column schema summary in a live preview response.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LivePreviewColumn {
    pub name: String,
    pub data_type: String,
}

/// Response returned by live preview evaluation.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LivePreviewResponse {
    #[serde(default = "default_empty_vec")]
    pub columns: Vec<LivePreviewColumn>,
    #[serde(default = "default_empty_vec")]
    pub rows: Vec<std::collections::BTreeMap<String, serde_json::Value>>,
    pub total_row_count: u32,
    pub truncated: bool,
    pub dry_run: bool,
    #[serde(default = "default_empty_vec")]
    pub diagnostics: Vec<super::second::LivePreviewDiagnostic>,
    #[serde(default = "default_empty_vec")]
    pub provenance_edges: Vec<super::second::LivePreviewProvenanceEdge>,
    pub validation_passed: bool,
    pub validation_error_count: u64,
    pub provider_source_count: u32,
    pub provider_transform_count: u32,
    pub provider_sink_count: u32,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub batches_processed: Option<u64>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub handoff_transport: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub projected_columns_count: Option<u64>,
}

/// Errors produced during live preview input decoding or execution.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LivePreviewError {
    #[error("invalid live preview input: {reason}")]
    InvalidInput { reason: String },
    #[error("live preview execution failed: {reason}")]
    Execution {
        reason: String,
        diagnostics: Vec<super::second::LivePreviewDiagnostic>,
    },
}

/// Bundled arguments for synchronous live preview evaluation.
pub struct LivePreviewEvalInput<'a> {
    pub pipeline: &'a seaglass_types::pipeline::Pipeline,
    pub input: Option<seaglass_runtime::RuntimeTable>,
    pub provider_host: Option<seaglass_runtime::process_ports::ProviderHostCapability>,
    pub execution_timestamp: chrono::DateTime<chrono::Utc>,
    pub is_dry_run: bool,
    pub max_rows: u32,
}

/// Execute a live preview synchronously on a blocking worker thread.
pub fn evaluate_live_preview_sync(
    eval: LivePreviewEvalInput<'_>,
) -> Result<LivePreviewResponse, LivePreviewError> {
    let bounded_rows = clamp_max_rows(eval.max_rows);
    debug_assert!(bounded_rows <= HARD_MAX_ROWS_U16);
    debug_assert_eq!(HARD_LIVE_PREVIEW_MAX_ROWS, u32::from(HARD_MAX_ROWS_U16));
    let mut options = seaglass_runtime::ExecutionOptions::new();
    options.dry_run = eval.is_dry_run;
    options.execution_timestamp = Some(eval.execution_timestamp);
    options.require_explicit_execution_timestamp = true;
    options.provider_host = eval.provider_host;

    let result = seaglass_runtime::execute_spec_with_optional_input(
        eval.pipeline.durable_spec(),
        eval.input,
        options,
    )
    .map_err(map_runtime_error)?;

    Ok(project_live_preview_response(
        &result,
        u32::from(bounded_rows),
        eval.is_dry_run,
    ))
}

/// Parse optional inline preview input (`input_csv` or `input_rows`) into a `RuntimeTable`.
pub fn parse_preview_input(
    input_csv: Option<&str>,
    input_rows: Option<&[std::collections::BTreeMap<String, serde_json::Value>]>,
) -> Result<Option<seaglass_runtime::RuntimeTable>, LivePreviewError> {
    match (input_csv, input_rows) {
        (Some(_), Some(_)) => Err(LivePreviewError::InvalidInput {
            reason: "specify at most one of input_csv or input_rows".to_string(),
        }),
        (Some(csv_text), None) => parse_csv_table(csv_text).map(Some),
        (None, Some(rows)) => build_table_from_json_rows(rows).map(Some),
        (None, None) => Ok(None),
    }
}

/// Project a completed `RuntimeExecutionResult` into a bounded `LivePreviewResponse`.
pub fn project_live_preview_response(
    result: &seaglass_runtime::RuntimeExecutionResult,
    max_rows: u32,
    is_dry_run: bool,
) -> LivePreviewResponse {
    let total_row_count = result.output.row_count();
    let bounded_rows = clamp_max_rows(max_rows);
    let is_truncated = total_row_count > u32::from(bounded_rows);
    let preview_table = result.output.head(usize::from(bounded_rows));
    let columns = preview_table
        .columns()
        .iter()
        .map(|column| LivePreviewColumn {
            name: column.name().to_string(),
            data_type: super::second::format_runtime_data_type(column.data_type()),
        })
        .collect();
    let rows = super::second::project_table_rows(&preview_table, bounded_rows);
    let diagnostics = super::second::extract_receipt_diagnostics(&result.receipt);
    let provenance_edges = super::second::extract_receipt_provenance(&result.receipt);
    let (batches_processed, handoff_transport, projected_columns_count) =
        summarize_receipt_streaming_telemetry(&result.receipt);
    debug_assert!(rows.len() <= usize::from(bounded_rows));
    debug_assert_eq!(is_truncated, total_row_count > u32::from(bounded_rows));
    LivePreviewResponse {
        columns,
        rows,
        total_row_count,
        truncated: is_truncated,
        dry_run: is_dry_run,
        diagnostics,
        provenance_edges,
        validation_passed: result.validation.error_count == 0,
        validation_error_count: u64::from(super::first::count_u32(result.validation.error_count)),
        provider_source_count: super::first::count_u32(result.receipt.provider_sources.len()),
        provider_transform_count: super::first::count_u32(result.receipt.provider_transforms.len()),
        provider_sink_count: super::first::count_u32(result.receipt.provider_sinks.len()),
        batches_processed,
        handoff_transport,
        projected_columns_count,
    }
}

fn summarize_receipt_streaming_telemetry(
    receipt: &seaglass_runtime::executor_compat::ExecutionReceipt,
) -> (Option<u64>, Option<String>, Option<u64>) {
    let mut batches: Option<u64> = None;
    let mut transport: Option<String> = None;
    let mut projected: Option<u64> = None;
    let mut fold = |b: Option<u64>, t: Option<&str>, p: Option<u64>| {
        if let Some(count) = b {
            batches = Some(batches.unwrap_or(0).saturating_add(count));
        }
        if transport.is_none() {
            if let Some(name) = t.filter(|value| !value.trim().is_empty()) {
                transport = Some(name.to_string());
            }
        }
        if let Some(cols) = p {
            projected = Some(projected.unwrap_or(0).saturating_add(cols));
        }
    };
    for item in &receipt.provider_sources {
        fold(
            item.batches_processed,
            item.handoff_transport.as_deref(),
            item.projected_columns_count,
        );
    }
    for item in &receipt.provider_transforms {
        fold(
            item.batches_processed,
            item.handoff_transport.as_deref(),
            item.projected_columns_count,
        );
    }
    for item in &receipt.provider_sinks {
        fold(
            item.batches_processed,
            item.handoff_transport.as_deref(),
            item.projected_columns_count,
        );
    }
    (batches, transport, projected)
}

pub(crate) fn clamp_max_rows(max_rows: u32) -> u16 {
    let capped = max_rows.min(u32::from(HARD_MAX_ROWS_U16));
    match u16::try_from(capped) {
        Ok(value) => value,
        Err(_) => HARD_MAX_ROWS_U16,
    }
}

fn parse_csv_table(csv_text: &str) -> Result<seaglass_runtime::RuntimeTable, LivePreviewError> {
    let parsed = crate::routes::process_data_plane::parse_input(
        crate::routes::process_data_plane::ParseInputRequest {
            data: csv_text.as_bytes(),
            format: seaglass_data_io::file_formats::FileFormat::Csv,
        },
    )
    .map_err(|error| LivePreviewError::InvalidInput {
        reason: error.to_string(),
    })?;
    seaglass_runtime::adapters::polars::data_frame_to_runtime_table(&parsed.dataframe).map_err(
        |error| LivePreviewError::InvalidInput {
            reason: error.to_string(),
        },
    )
}

fn build_table_from_json_rows(
    rows: &[std::collections::BTreeMap<String, serde_json::Value>],
) -> Result<seaglass_runtime::RuntimeTable, LivePreviewError> {
    if rows.is_empty() {
        return Ok(seaglass_runtime::RuntimeTable::empty());
    }
    let column_names = collect_json_column_names(rows);
    debug_assert!(!rows.is_empty());
    let mut columns = Vec::with_capacity(column_names.len());
    for name in column_names {
        let values: Vec<seaglass_runtime::RuntimeValue> = rows
            .iter()
            .map(|row| {
                row.get(&name)
                    .map(json_to_runtime_value)
                    .unwrap_or(seaglass_runtime::RuntimeValue::Null)
            })
            .collect();
        let column = seaglass_runtime::RuntimeColumn::new(name, values).map_err(|error| {
            LivePreviewError::InvalidInput {
                reason: error.to_string(),
            }
        })?;
        columns.push(column);
    }
    seaglass_runtime::RuntimeTable::new(columns).map_err(|error| LivePreviewError::InvalidInput {
        reason: error.to_string(),
    })
}

fn collect_json_column_names(
    rows: &[std::collections::BTreeMap<String, serde_json::Value>],
) -> Vec<String> {
    let mut seen = std::collections::BTreeSet::new();
    let total_keys: usize = rows.iter().map(std::collections::BTreeMap::len).sum();
    let mut ordered = Vec::with_capacity(total_keys);
    for row in rows {
        for key in row.keys() {
            if seen.insert(key.as_str()) {
                ordered.push(key.clone());
            }
        }
    }
    ordered
}

pub(crate) fn json_to_runtime_value(value: &serde_json::Value) -> seaglass_runtime::RuntimeValue {
    match value {
        serde_json::Value::Null => seaglass_runtime::RuntimeValue::Null,
        serde_json::Value::Bool(flag) => seaglass_runtime::RuntimeValue::Boolean(*flag),
        serde_json::Value::Number(number) => {
            if let Some(integer) = number.as_i64() {
                seaglass_runtime::RuntimeValue::Integer(integer)
            } else if let Some(float) = number.as_f64() {
                seaglass_runtime::RuntimeValue::Float(float)
            } else {
                seaglass_runtime::RuntimeValue::Text(number.to_string())
            }
        }
        serde_json::Value::String(text) => seaglass_runtime::RuntimeValue::Text(text.clone()),
        other => seaglass_runtime::RuntimeValue::Text(other.to_string()),
    }
}

fn map_runtime_error(error: seaglass_runtime::RuntimeError) -> LivePreviewError {
    match &error {
        seaglass_runtime::RuntimeError::ExecutionFailedWithReceipt { receipt, .. }
        | seaglass_runtime::RuntimeError::ExecutionFailedWithValidationReport { receipt, .. }
        | seaglass_runtime::RuntimeError::PipelineValidationWithReceipt { receipt, .. } => {
            LivePreviewError::Execution {
                reason: error.to_string(),
                diagnostics: super::second::extract_failure_diagnostics(receipt),
            }
        }
        _ => LivePreviewError::Execution {
            reason: error.to_string(),
            diagnostics: Vec::new(),
        },
    }
}
