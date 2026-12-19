//! DTOs for `POST /diff` and MCP tool `seaglass_diff_tables` aligned with `seaglass_runtime::diff`.

/// Canonical receipt schema version for semantic table diffs.
pub const TABLE_DIFF_VERSION: &str = seaglass_runtime::diff::TABLE_DIFF_SCHEMA_VERSION;
/// Default maximum sample cell changes included in a diff response.
pub const DEFAULT_MAX_SAMPLE_CHANGES: u32 = 64;
/// Hard cap on sample cell changes included in a single diff response.
pub const HARD_MAX_SAMPLE_CHANGES: u32 = 200;

const fn default_none<T>() -> Option<T> {
    None
}

const fn default_empty_vec<T>() -> Vec<T> {
    Vec::new()
}

const fn default_empty_map<K, V>() -> std::collections::BTreeMap<K, V> {
    std::collections::BTreeMap::new()
}

const fn default_true() -> bool {
    true
}

const fn default_max_sample_changes() -> u32 {
    DEFAULT_MAX_SAMPLE_CHANGES
}

/// Request payload for `POST /diff` and MCP tool `seaglass_diff_tables`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TableDiffRequest {
    pub left: super::codec::TabularInput,
    pub right: super::codec::TabularInput,
    #[serde(default = "default_empty_vec")]
    pub key_columns: Vec<String>,
    #[serde(default = "default_true")]
    pub redact_values: bool,
    #[serde(default = "default_max_sample_changes")]
    pub max_sample_changes: u32,
}

/// Column type drift entry between left and right tables.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ColumnTypeChange {
    pub column: String,
    pub left_type: String,
    pub right_type: String,
}

/// Bounded cell-level change sample (raw values omitted when `redact_values` is `true`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TableDiffCellChange {
    pub row_key_hash: String,
    pub column: String,
    pub change_kind: String,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub left_preview: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub right_preview: Option<String>,
}

/// Canonical semantic table diff response sealed with `seaglass_runtime::diff`'s BLAKE3 receipt.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TableDiffResponse {
    pub schema_version: String,
    #[serde(default = "default_empty_vec")]
    pub key_columns: Vec<String>,
    pub values_redacted: bool,
    pub has_drift: bool,
    #[serde(default = "default_empty_vec")]
    pub added_columns: Vec<String>,
    #[serde(default = "default_empty_vec")]
    pub removed_columns: Vec<String>,
    #[serde(default = "default_empty_vec")]
    pub type_changes: Vec<ColumnTypeChange>,
    pub left_rows: u64,
    pub right_rows: u64,
    pub added_rows: u64,
    pub removed_rows: u64,
    pub modified_rows: u64,
    pub unchanged_rows: u64,
    #[serde(default = "default_empty_map")]
    pub column_mutation_counts: std::collections::BTreeMap<String, u64>,
    #[serde(default = "default_empty_vec")]
    pub sample_changes: Vec<TableDiffCellChange>,
    pub receipt_digest_b3: String,
}
