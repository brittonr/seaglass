//! DTOs, constants, and fail-closed budget/path validation for `POST /offload/execute`.

/// Canonical response schema version for browser-to-daemon offload execution.
pub const OFFLOAD_SCHEMA_VERSION: &str = "seaglass.offload-execute.v1";
/// Maximum request body bytes accepted by `POST /offload/execute` (64 MiB).
pub const MAX_OFFLOAD_REQUEST_BYTES: u32 = 67_108_864;
/// Default chunk row count when streaming/chunked offload is requested.
pub const DEFAULT_OFFLOAD_CHUNK_ROWS: u32 = 50_000;
/// Hard upper bound on caller-supplied `chunk_rows`.
pub const MAX_OFFLOAD_CHUNK_ROWS: u32 = 1_000_000;
/// Minimum caller-supplied memory budget (1 MiB).
pub const MIN_OFFLOAD_MEMORY_BYTES: u64 = 1_048_576;
/// Maximum caller-supplied memory budget (4 GiB).
pub const MAX_OFFLOAD_MEMORY_BYTES: u64 = 4_294_967_296;

/// Response header carrying the canonical BLAKE3 offload receipt digest.
pub const HEADER_RECEIPT_DIGEST: &str = "x-seaglass-receipt-digest";
/// Response header carrying the number of output rows produced.
pub const HEADER_ROWS_OUT: &str = "x-seaglass-rows-out";
/// Response header reporting whether out-of-core chunked execution was active.
pub const HEADER_OUT_OF_CORE_ACTIVE: &str = "x-seaglass-out-of-core-active";
/// Response header reporting the number of chunks processed.
pub const HEADER_CHUNKS_PROCESSED: &str = "x-seaglass-chunks-processed";
/// Optional request header carrying base64-encoded Nickel pipeline source for binary offload calls.
pub const HEADER_PIPELINE_BASE64: &str = "x-seaglass-pipeline-base64";
/// Optional request header carrying `chunk_rows` for binary offload calls.
pub const HEADER_CHUNK_ROWS: &str = "x-seaglass-chunk-rows";
/// Optional request header carrying `max_memory_bytes` for binary offload calls.
pub const HEADER_MAX_MEMORY_BYTES: &str = "x-seaglass-max-memory-bytes";

const fn default_none<T>() -> Option<T> {
    None
}

const fn default_empty_vec<T>() -> Vec<T> {
    Vec::new()
}

/// Output wire encoding negotiated for `POST /offload/execute`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OffloadOutputFormat {
    ArrowIpc,
    Json,
    Csv,
}

/// Structured JSON request payload for `POST /offload/execute`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OffloadExecuteRequest {
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub pipeline_source: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub input_csv: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub input_rows: Option<Vec<std::collections::BTreeMap<String, serde_json::Value>>>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub arrow_ipc_base64: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub chunk_rows: Option<u32>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub max_memory_bytes: Option<u64>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub output_format: Option<OffloadOutputFormat>,
}

/// Column schema entry reported in offload responses.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OffloadColumnSummary {
    pub name: String,
    pub data_type: String,
}

/// JSON envelope returned by `POST /offload/execute` when `Accept: application/json` (or default).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct OffloadExecuteResponse {
    pub schema_version: String,
    pub receipt_digest_b3: String,
    pub rows_in: u64,
    pub rows_out: u64,
    #[serde(default = "default_empty_vec")]
    pub columns: Vec<OffloadColumnSummary>,
    pub output_format: OffloadOutputFormat,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub arrow_ipc_base64: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub output_csv: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub output_rows: Option<Vec<std::collections::BTreeMap<String, serde_json::Value>>>,
    pub out_of_core_active: bool,
    pub chunks_processed: u64,
    pub chunk_rows: u32,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub max_memory_bytes: Option<u64>,
    pub execution_mode: String,
    pub validation_passed: bool,
    pub validation_error_count: u64,
}

/// Errors produced by `POST /offload/execute` admission, execution, or serialization.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum OffloadError {
    #[error("offload payload length {actual_bytes} exceeds maximum {max_bytes} bytes")]
    BodyTooLarge {
        actual_bytes: usize,
        max_bytes: usize,
    },
    #[error("forbidden offload host path: {reason}")]
    Forbidden { reason: String },
    #[error("invalid offload request: {reason}")]
    InvalidInput { reason: String },
    #[error("pipeline evaluation failed: {reason}")]
    PipelineEvaluation { reason: String },
    #[error("offload execution failed: {reason}")]
    Execution { reason: String },
    #[error("offload serialization failed: {reason}")]
    Serialization { reason: String },
}

/// Validated offload resource budget parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OffloadBudget {
    pub chunk_rows: u32,
    pub explicit_chunk_rows: bool,
    pub max_memory_bytes: Option<u64>,
}

/// Negotiate offload output format from HTTP `Accept` media type and request override.
pub fn resolve_output_format(
    accept: Option<&str>,
    requested: Option<OffloadOutputFormat>,
) -> OffloadOutputFormat {
    if let Some(mime) = accept {
        if mime == super::codec::MIME_ARROW_FILE
            || mime == super::codec::MIME_ARROW_STREAM
            || mime == "application/octet-stream"
        {
            return OffloadOutputFormat::ArrowIpc;
        }
        if mime == super::codec::MIME_CSV {
            return OffloadOutputFormat::Csv;
        }
        if mime == super::codec::MIME_JSON {
            return requested.unwrap_or(OffloadOutputFormat::Json);
        }
    }
    requested.unwrap_or(OffloadOutputFormat::ArrowIpc)
}

/// Validate caller-supplied `chunk_rows` and `max_memory_bytes` budgets fail-closed.
pub fn validate_budget(
    chunk_rows: Option<u32>,
    max_memory_bytes: Option<u64>,
) -> Result<OffloadBudget, OffloadError> {
    let resolved_chunk_rows = match chunk_rows {
        Some(0) => {
            return Err(OffloadError::InvalidInput {
                reason: "chunk_rows must be at least 1".to_string(),
            });
        }
        Some(rows) if rows > MAX_OFFLOAD_CHUNK_ROWS => {
            return Err(OffloadError::InvalidInput {
                reason: format!("chunk_rows {rows} exceeds maximum {MAX_OFFLOAD_CHUNK_ROWS}"),
            });
        }
        Some(rows) => rows,
        None => DEFAULT_OFFLOAD_CHUNK_ROWS,
    };
    if let Some(mem) = max_memory_bytes {
        if !(MIN_OFFLOAD_MEMORY_BYTES..=MAX_OFFLOAD_MEMORY_BYTES).contains(&mem) {
            return Err(OffloadError::InvalidInput {
                reason: format!(
                    "max_memory_bytes {mem} must be within {MIN_OFFLOAD_MEMORY_BYTES}..={MAX_OFFLOAD_MEMORY_BYTES}"
                ),
            });
        }
    }
    debug_assert!(resolved_chunk_rows >= 1);
    debug_assert!(resolved_chunk_rows <= MAX_OFFLOAD_CHUNK_ROWS);
    Ok(OffloadBudget {
        chunk_rows: resolved_chunk_rows,
        explicit_chunk_rows: chunk_rows.is_some(),
        max_memory_bytes,
    })
}

/// Reject any pipeline that attempts to read or write host filesystem paths during offload.
pub fn validate_offload_pipeline_paths(
    pipeline: &seaglass_types::pipeline::Pipeline,
) -> Result<(), OffloadError> {
    if !pipeline.io.input_files().is_empty() {
        return Err(OffloadError::Forbidden {
            reason: "offload pipeline must not declare host io.input_files".to_string(),
        });
    }
    if pipeline.io.output_file().is_some() {
        return Err(OffloadError::Forbidden {
            reason: "offload pipeline must not declare host io.output_file".to_string(),
        });
    }
    if pipeline.validation.rejected_output.is_some() {
        return Err(OffloadError::Forbidden {
            reason: "offload pipeline must not declare host validation.rejected_output".to_string(),
        });
    }
    for node in &pipeline.pipeline {
        for transform in &node.transformations {
            if matches!(
                transform.type_name,
                seaglass_types::parsed::TransformationType::Export
            ) {
                return Err(OffloadError::Forbidden {
                    reason: format!(
                        "node '{}' contains disallowed host Export transformation",
                        node.id
                    ),
                });
            }
        }
    }
    debug_assert_eq!(pipeline.io.input_files().len(), 0);
    debug_assert!(pipeline.io.output_file().is_none());
    Ok(())
}
