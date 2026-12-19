//! Typed HTTP DTOs for daemon `/offload/execute`, `/diff`, `/ai/profile`, and `/ai/synthesize`.

const fn default_none<T>() -> Option<T> {
    None
}

const fn default_empty_vec<T>() -> Vec<T> {
    Vec::new()
}

const fn default_empty_map<K, V>() -> std::collections::BTreeMap<K, V> {
    std::collections::BTreeMap::new()
}

const fn default_false() -> bool {
    false
}

const fn default_true() -> bool {
    true
}

const fn default_zero_u32() -> u32 {
    0
}

const fn default_zero_u64() -> u64 {
    0
}

const fn default_empty_string() -> String {
    String::new()
}

/// Output wire encoding negotiated with daemon `POST /offload/execute`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DaemonOffloadOutputFormatDto {
    ArrowIpc,
    #[default]
    Json,
    Csv,
}

/// Bounded tabular payload sent to daemon workbench and offload routes.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DaemonTabularInputDto {
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub input_csv: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub input_rows: Option<Vec<std::collections::BTreeMap<String, serde_json::Value>>>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub arrow_ipc_base64: Option<String>,
}

/// Request payload for `POST /offload/execute` (1:1 with daemon `OffloadExecuteRequest`).
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DaemonOffloadExecuteRequestDto {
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
    pub output_format: Option<DaemonOffloadOutputFormatDto>,
}

/// Column schema entry returned in daemon `POST /offload/execute` responses.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DaemonOffloadColumnSummaryDto {
    pub name: String,
    pub data_type: String,
}

/// Response payload for `POST /offload/execute` (1:1 with daemon `OffloadExecuteResponse`).
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DaemonOffloadExecuteResponseDto {
    #[serde(default = "default_empty_string")]
    pub schema_version: String,
    #[serde(default = "default_empty_string")]
    pub receipt_digest_b3: String,
    #[serde(default = "default_zero_u64")]
    pub rows_in: u64,
    #[serde(default = "default_zero_u64")]
    pub rows_out: u64,
    #[serde(default = "default_empty_vec")]
    pub columns: Vec<DaemonOffloadColumnSummaryDto>,
    #[serde(default)]
    pub output_format: DaemonOffloadOutputFormatDto,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub arrow_ipc_base64: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub output_csv: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub output_rows: Option<Vec<std::collections::BTreeMap<String, serde_json::Value>>>,
    #[serde(default = "default_false")]
    pub out_of_core_active: bool,
    #[serde(default = "default_zero_u64")]
    pub chunks_processed: u64,
    #[serde(default = "default_zero_u32")]
    pub chunk_rows: u32,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub max_memory_bytes: Option<u64>,
    #[serde(default = "default_empty_string")]
    pub execution_mode: String,
    #[serde(default = "default_true")]
    pub validation_passed: bool,
    #[serde(default = "default_zero_u64")]
    pub validation_error_count: u64,
}

/// Request payload for `POST /diff` (1:1 with daemon `TableDiffRequest`).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DaemonTableDiffRequestDto {
    pub left: DaemonTabularInputDto,
    pub right: DaemonTabularInputDto,
    #[serde(default = "default_empty_vec")]
    pub key_columns: Vec<String>,
    #[serde(default = "default_true")]
    pub redact_values: bool,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub max_sample_changes: Option<u32>,
}

/// Column type drift entry returned by `POST /diff`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DaemonTableDiffTypeChangeDto {
    pub column: String,
    pub left_type: String,
    pub right_type: String,
}

/// Redacted cell-level change sample returned by `POST /diff`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DaemonTableDiffCellChangeDto {
    pub row_key_hash: String,
    pub column: String,
    pub change_kind: String,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub left_preview: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub right_preview: Option<String>,
}

/// Response payload for `POST /diff` (`seaglass.table-diff.v1`).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DaemonTableDiffResponseDto {
    #[serde(default = "default_empty_string")]
    pub schema_version: String,
    #[serde(default = "default_empty_vec")]
    pub key_columns: Vec<String>,
    #[serde(default = "default_true", alias = "redact_values")]
    pub values_redacted: bool,
    #[serde(default = "default_false")]
    pub has_drift: bool,
    #[serde(default = "default_empty_vec")]
    pub added_columns: Vec<String>,
    #[serde(default = "default_empty_vec")]
    pub removed_columns: Vec<String>,
    #[serde(default = "default_empty_vec")]
    pub type_changes: Vec<DaemonTableDiffTypeChangeDto>,
    #[serde(default = "default_zero_u64")]
    pub left_rows: u64,
    #[serde(default = "default_zero_u64")]
    pub right_rows: u64,
    #[serde(default = "default_zero_u64")]
    pub added_rows: u64,
    #[serde(default = "default_zero_u64")]
    pub removed_rows: u64,
    #[serde(default = "default_zero_u64")]
    pub modified_rows: u64,
    #[serde(default = "default_zero_u64")]
    pub unchanged_rows: u64,
    #[serde(default = "default_empty_map")]
    pub column_mutation_counts: std::collections::BTreeMap<String, u64>,
    #[serde(default = "default_empty_vec")]
    pub sample_changes: Vec<DaemonTableDiffCellChangeDto>,
    #[serde(default = "default_empty_string")]
    pub receipt_digest_b3: String,
}

/// Request payload for `POST /ai/profile`.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DaemonSchemaProfileRequestDto {
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub input_csv: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub input_rows: Option<Vec<std::collections::BTreeMap<String, serde_json::Value>>>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub arrow_ipc_base64: Option<String>,
}

/// Zero-PII column profile entry returned by `POST /ai/profile`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DaemonColumnProfileEntryDto {
    pub name: String,
    pub data_type: String,
    pub row_count: u64,
    pub null_count: u64,
    pub null_rate_bps: u32,
    pub distinct_count: u64,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub min_len: Option<u32>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub max_len: Option<u32>,
}

/// Zero-PII schema profile response returned by `POST /ai/profile`.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DaemonSchemaProfileResponseDto {
    #[serde(default = "default_empty_string")]
    pub schema_version: String,
    #[serde(default = "default_zero_u64")]
    pub row_count: u64,
    #[serde(default = "default_zero_u32")]
    pub column_count: u32,
    #[serde(default = "default_true")]
    pub values_redacted: bool,
    #[serde(default = "default_empty_vec")]
    pub columns: Vec<DaemonColumnProfileEntryDto>,
    #[serde(default = "default_empty_string")]
    pub receipt_digest_b3: String,
}

/// Declarative synthesis operation sent to `POST /ai/synthesize`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum DaemonSynthesisOperationDto {
    Trim {
        column: String,
    },
    Uppercase {
        column: String,
    },
    FilterNonNull {
        column: String,
    },
    Cast {
        column: String,
        target_type: String,
    },
    ValidateNotNull {
        column: String,
        #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
        message: Option<String>,
    },
    ValidateRange {
        column: String,
        #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
        min: Option<f64>,
        #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
        max: Option<f64>,
        #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
        message: Option<String>,
    },
    Rename {
        column: String,
        new_name: String,
    },
    Select {
        #[serde(default = "default_empty_vec")]
        columns: Vec<String>,
    },
}

/// Request payload for `POST /ai/synthesize`.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DaemonSynthesizePipelineRequestDto {
    #[serde(default = "default_empty_vec")]
    pub input_columns: Vec<String>,
    #[serde(default = "default_empty_vec")]
    pub operations: Vec<DaemonSynthesisOperationDto>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub output_format: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub pipeline_name: Option<String>,
}

/// Verified Nickel pipeline response returned by `POST /ai/synthesize`.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DaemonSynthesizePipelineResponseDto {
    #[serde(default = "default_empty_string")]
    pub schema_version: String,
    #[serde(default = "default_empty_string")]
    pub pipeline_ncl: String,
    #[serde(default = "default_empty_string")]
    pub plan_digest_b3: String,
    #[serde(default = "default_false")]
    pub validation_passed: bool,
    #[serde(default = "default_empty_vec")]
    pub warnings: Vec<String>,
}
