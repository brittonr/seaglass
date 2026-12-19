//! Serializable Studio projection models for semantic table diffs, lineage, and Datalog contracts.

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

/// Column type drift summary projected for Studio schema-change badges.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StudioColumnTypeDrift {
    pub column: String,
    pub left_type: String,
    pub right_type: String,
}

/// One bounded cell-level change sample projected from a semantic table diff report.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StudioTableDiffSample {
    pub row_key_hash: String,
    pub column: String,
    pub change_kind: String,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub left_preview: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub right_preview: Option<String>,
}

/// Serializable Studio projection of a `seaglass.table-diff.v1` semantic table diff report.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StudioTableDiffSummary {
    pub schema_version: String,
    pub has_drift: bool,
    #[serde(default = "default_true")]
    pub redact_values: bool,
    #[serde(default = "default_empty_vec")]
    pub key_columns: Vec<String>,
    #[serde(default = "default_empty_vec")]
    pub added_columns: Vec<String>,
    #[serde(default = "default_empty_vec")]
    pub removed_columns: Vec<String>,
    #[serde(default = "default_empty_vec")]
    pub type_changes: Vec<StudioColumnTypeDrift>,
    pub left_rows: u64,
    pub right_rows: u64,
    pub added_rows: u64,
    pub removed_rows: u64,
    pub modified_rows: u64,
    pub unchanged_rows: u64,
    #[serde(default = "default_empty_map")]
    pub column_mutation_counts: std::collections::BTreeMap<String, u64>,
    #[serde(default = "default_empty_vec")]
    pub sample_changes: Vec<StudioTableDiffSample>,
    pub receipt_digest_b3: String,
}

/// Unified native + process-port lineage edge projected for Studio cell-origin tracing.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StudioLineageStep {
    pub stage_id: String,
    pub source_column: String,
    pub target_column: String,
    pub operation: String,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
}

/// Studio projection combining unified lineage edges and Datalog contract violation diagnostics.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StudioLineageContractReport {
    pub schema_version: String,
    pub passed: bool,
    pub evaluated_rule_count: u32,
    pub violation_count: u64,
    #[serde(default = "default_empty_vec")]
    pub lineage_edges: Vec<StudioLineageStep>,
    #[serde(default = "default_empty_vec")]
    pub pinned_diagnostics: Vec<super::first::StudioCellDiagnostic>,
    pub receipt_digest_b3: String,
}

impl StudioLineageContractReport {
    /// Return all contract diagnostics pinned to a concrete `(row_index, column)` cell.
    pub fn diagnostics_for_cell(
        &self,
        row_index: u64,
        column: &str,
    ) -> Vec<&super::first::StudioCellDiagnostic> {
        self.pinned_diagnostics
            .iter()
            .filter(|diag| {
                diag.row_index == Some(row_index) && diag.column.as_deref() == Some(column)
            })
            .collect()
    }
}
