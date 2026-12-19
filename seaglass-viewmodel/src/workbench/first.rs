//! Serializable Studio projection models for live previews, cell-pinned diagnostics, and diffs.

/// Default bounded row count projected into Studio live previews.
pub const DEFAULT_STUDIO_PREVIEW_MAX_ROWS: u32 = 100;
/// Hard upper bound on rows projected into a Studio live preview or diff preview.
pub const HARD_STUDIO_PREVIEW_MAX_ROWS: u32 = 1_000;

const fn default_none<T>() -> Option<T> {
    None
}

const fn default_empty_vec<T>() -> Vec<T> {
    Vec::new()
}

const fn default_false() -> bool {
    false
}

/// Pipeline phase that emitted a provider diagnostic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StudioDiagnosticPhase {
    Source,
    Transform,
    Sink,
}

/// Exact 0-based grid coordinate pinning a diagnostic to one preview cell.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct StudioCellPin {
    pub row_index: u64,
    pub column: String,
}

/// Redacted provider diagnostic projected for Studio grid cell pinning and quick-fix hints.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StudioCellDiagnostic {
    pub provider: String,
    pub operation: String,
    pub phase: StudioDiagnosticPhase,
    pub severity: String,
    pub code: String,
    pub message: String,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub row_index: Option<u64>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub column: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub fix_hint: Option<String>,
}

impl StudioCellDiagnostic {
    /// Return the grid cell coordinate when both `row_index` and `column` are present.
    pub fn cell_pin(&self) -> Option<StudioCellPin> {
        let row_index = self.row_index?;
        let column = self.column.as_ref()?.clone();
        Some(StudioCellPin { row_index, column })
    }
}

/// Column header metadata for a Studio live preview table.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StudioPreviewColumn {
    pub name: String,
    pub data_type: String,
}

/// One bounded preview row projected for Studio grid rendering.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StudioPreviewRow {
    pub row_index: u64,
    pub cells: std::collections::BTreeMap<String, String>,
}

/// Cross-boundary cell lineage edge projected for Studio provenance tracing.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StudioProvenanceEdge {
    pub source_column: String,
    pub target_column: String,
    pub derivation_op: String,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
}

/// Aggregated streaming and column-projection telemetry across provider receipts.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StudioStreamingTelemetry {
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub batches_processed: Option<u64>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub handoff_transport: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub projected_columns_count: Option<u64>,
}

/// Summary of discovered or reloaded process-port binary attestation counts.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StudioAttestationSummary {
    pub discovered_count: u32,
    pub reloaded_count: u32,
    pub pinned_match_count: u32,
    pub pinned_drift_count: u32,
    pub unpinned_count: u32,
    pub missing_binary_count: u32,
}

/// Complete Studio live preview projection combining bounded rows and redacted diagnostics.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StudioLivePreview {
    #[serde(default = "default_empty_vec")]
    pub columns: Vec<StudioPreviewColumn>,
    #[serde(default = "default_empty_vec")]
    pub rows: Vec<StudioPreviewRow>,
    pub total_row_count: u32,
    pub is_truncated: bool,
    pub is_dry_run: bool,
    #[serde(default = "default_empty_vec")]
    pub diagnostics: Vec<StudioCellDiagnostic>,
    #[serde(default = "default_empty_vec")]
    pub provenance_edges: Vec<StudioProvenanceEdge>,
    pub pinned_diagnostic_count: u32,
    pub error_diagnostic_count: u32,
    pub warning_diagnostic_count: u32,
    pub is_validation_passed: bool,
    pub validation_error_count: u64,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub streaming_telemetry: Option<StudioStreamingTelemetry>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub attestation_summary: Option<StudioAttestationSummary>,
}

impl StudioLivePreview {
    /// Attach discovered or reloaded attestation counts to this live preview projection.
    pub fn with_attestation_summary(mut self, summary: StudioAttestationSummary) -> Self {
        self.attestation_summary = Some(summary);
        self
    }
    /// Return all diagnostics pinned to one specific `(row_index, column)` grid cell.
    pub fn diagnostics_for_cell(&self, row_index: u64, column: &str) -> Vec<&StudioCellDiagnostic> {
        self.diagnostics
            .iter()
            .filter(|item| {
                item.row_index == Some(row_index) && item.column.as_deref() == Some(column)
            })
            .collect()
    }

    /// Return all diagnostics pinned to one specific 0-based `row_index`.
    pub fn diagnostics_for_row(&self, row_index: u64) -> Vec<&StudioCellDiagnostic> {
        self.diagnostics
            .iter()
            .filter(|item| item.row_index == Some(row_index))
            .collect()
    }

    /// Return table-level diagnostics that are not pinned to a concrete `(row_index, column)`.
    pub fn unpinned_diagnostics(&self) -> Vec<&StudioCellDiagnostic> {
        self.diagnostics
            .iter()
            .filter(|item| item.cell_pin().is_none())
            .collect()
    }

    /// Return provenance edges whose `target_column` matches `column`.
    pub fn provenance_for_column(&self, column: &str) -> Vec<&StudioProvenanceEdge> {
        self.provenance_edges
            .iter()
            .filter(|edge| edge.target_column == column)
            .collect()
    }
}

/// One cell-level value delta between baseline and live preview tables.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StudioCellChange {
    pub column: String,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}

/// Row-level classification in a Studio diff preview.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StudioRowDiffKind {
    Added,
    Removed,
    Modified,
    Unchanged,
}

/// Diff summary for one row, including cell deltas and diagnostics pinned to that row.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StudioRowDiff {
    pub row_index: u64,
    pub kind: StudioRowDiffKind,
    #[serde(default = "default_empty_vec")]
    pub changed_cells: Vec<StudioCellChange>,
    #[serde(default = "default_empty_vec")]
    pub pinned_diagnostics: Vec<StudioCellDiagnostic>,
}

/// Studio diff preview comparing a baseline table against a newly evaluated live preview.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StudioDiffPreview {
    #[serde(default = "default_empty_vec")]
    pub added_columns: Vec<String>,
    #[serde(default = "default_empty_vec")]
    pub removed_columns: Vec<String>,
    pub added_row_count: u32,
    pub removed_row_count: u32,
    pub modified_row_count: u32,
    pub unchanged_row_count: u32,
    pub is_truncated: bool,
    #[serde(default = "default_empty_vec")]
    pub rows: Vec<StudioRowDiff>,
}

/// Concrete `TableSchema` column summary projected for Studio autocomplete.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StudioProviderColumn {
    pub name: String,
    pub data_type: String,
    pub nullable: bool,
}

/// Attached provider endpoint summary projected for Studio autocomplete and validation.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct StudioProviderEndpoint {
    pub name: String,
    pub mode: seaglass_registry_model::EndpointMode,
    pub display_name: String,
    pub description: String,
    #[serde(default = "default_empty_vec")]
    pub capabilities: Vec<seaglass_registry_model::ProviderCapability>,
    pub table_schema_ref: seaglass_registry_model::TableSchemaRef,
    #[serde(default = "default_empty_vec")]
    pub columns: Vec<StudioProviderColumn>,
    #[serde(default = "default_empty_vec")]
    pub parameter_names: Vec<String>,
}

/// Attached provider manifest summary projected for Studio autocomplete and capability badges.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct StudioProviderCatalogEntry {
    pub name: String,
    pub version: String,
    pub display_name: String,
    pub description: String,
    pub adapter: seaglass_registry_model::ProviderAdapterKind,
    #[serde(default = "default_empty_vec")]
    pub capabilities: Vec<seaglass_registry_model::ProviderCapability>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub executable_blake3: Option<String>,
    #[serde(default = "default_false")]
    pub attestation_pinned: bool,
    #[serde(default = "default_empty_vec")]
    pub source_endpoints: Vec<StudioProviderEndpoint>,
    #[serde(default = "default_empty_vec")]
    pub sink_endpoints: Vec<StudioProviderEndpoint>,
    #[serde(default = "default_empty_vec")]
    pub transform_endpoints: Vec<StudioProviderEndpoint>,
}

pub(crate) const fn format_runtime_data_type(
    data_type: seaglass_runtime::RuntimeDataType,
) -> &'static str {
    match data_type {
        seaglass_runtime::RuntimeDataType::Null => "null",
        seaglass_runtime::RuntimeDataType::Boolean => "boolean",
        seaglass_runtime::RuntimeDataType::Integer => "integer",
        seaglass_runtime::RuntimeDataType::Float => "float",
        seaglass_runtime::RuntimeDataType::Text => "text",
    }
}

pub(crate) const fn format_abi_data_type(
    data_type: &seaglass_registry_model::AbiDataType,
) -> &'static str {
    match data_type {
        seaglass_registry_model::AbiDataType::Utf8 => "utf8",
        seaglass_registry_model::AbiDataType::Int64 => "int64",
        seaglass_registry_model::AbiDataType::Float64 => "float64",
        seaglass_registry_model::AbiDataType::Boolean => "boolean",
        seaglass_registry_model::AbiDataType::Date => "date",
        seaglass_registry_model::AbiDataType::DateTime => "datetime",
        seaglass_registry_model::AbiDataType::Time => "time",
        seaglass_registry_model::AbiDataType::Duration => "duration",
        seaglass_registry_model::AbiDataType::Binary => "binary",
        seaglass_registry_model::AbiDataType::List(_) => "list",
        seaglass_registry_model::AbiDataType::Struct(_) => "struct",
        seaglass_registry_model::AbiDataType::Unknown => "unknown",
    }
}
