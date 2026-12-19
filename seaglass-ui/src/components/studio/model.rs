//! Typed DTOs for the Studio Process-Ports & Live Preview panel.

const fn default_none<T>() -> Option<T> {
    None
}

const fn default_empty_vec<T>() -> Vec<T> {
    Vec::new()
}

const fn default_false() -> bool {
    false
}

/// Exact 0-based grid coordinate pinning a diagnostic to a preview cell.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct StudioCellPinDto {
    pub row_index: u64,
    pub column: String,
}

/// Redacted cell-pinned diagnostic rendered in Studio preview panels.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StudioCellDiagnosticDto {
    pub provider: String,
    pub operation: String,
    pub phase: String,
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

impl StudioCellDiagnosticDto {
    /// Return the grid coordinate when both `row_index` and `column` are present.
    pub fn cell_pin(&self) -> Option<StudioCellPinDto> {
        let row_index = self.row_index?;
        let column = self.column.as_ref()?.clone();
        Some(StudioCellPinDto { row_index, column })
    }
}

/// Cross-boundary column derivation edge (`source_column -> target_column` via `derivation_op`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StudioProvenanceEdgeDto {
    pub source_column: String,
    pub target_column: String,
    pub derivation_op: String,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
}

/// Concrete `TableSchema` column projected for Studio autocomplete.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StudioProviderColumnDto {
    pub name: String,
    pub data_type: String,
    pub nullable: bool,
}

/// Attached provider endpoint summary displayed in Studio catalog & autocomplete.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StudioProviderEndpointDto {
    pub name: String,
    pub mode: String,
    pub display_name: String,
    pub description: String,
    #[serde(default = "default_empty_vec")]
    pub capabilities: Vec<String>,
    #[serde(default = "default_empty_vec")]
    pub columns: Vec<StudioProviderColumnDto>,
    #[serde(default = "default_empty_vec")]
    pub parameter_names: Vec<String>,
}

/// Attached provider manifest summary including binary attestation status.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StudioProviderEntryDto {
    pub name: String,
    pub version: String,
    pub display_name: String,
    pub description: String,
    #[serde(default = "default_empty_vec")]
    pub capabilities: Vec<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub executable_blake3: Option<String>,
    #[serde(default = "default_false")]
    pub attestation_pinned: bool,
    #[serde(default = "default_empty_vec")]
    pub source_endpoints: Vec<StudioProviderEndpointDto>,
    #[serde(default = "default_empty_vec")]
    pub sink_endpoints: Vec<StudioProviderEndpointDto>,
    #[serde(default = "default_empty_vec")]
    pub transform_endpoints: Vec<StudioProviderEndpointDto>,
}

impl StudioProviderEntryDto {
    /// Return a short redacted prefix of the pinned BLAKE3 digest for compact UI badges.
    pub fn digest_prefix(&self) -> Option<&str> {
        let digest = self.executable_blake3.as_deref()?;
        if digest.len() >= 12 {
            digest.get(..12)
        } else if !digest.is_empty() {
            Some(digest)
        } else {
            None
        }
    }
}

/// Flattened provider endpoint + schema column entry for Studio autocomplete lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudioAutocompleteEntry {
    pub provider: String,
    pub endpoint: String,
    pub mode: String,
    pub column: String,
    pub data_type: String,
    pub nullable: bool,
}

/// Column header summary in a Studio live preview table.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StudioPreviewColumnDto {
    pub name: String,
    pub data_type: String,
}

/// One bounded preview row projected for Studio grid rendering.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StudioPreviewRowDto {
    pub row_index: u64,
    pub cells: std::collections::BTreeMap<String, String>,
}

/// Bounded live preview payload with cell-pinned diagnostics and provenance lineage.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StudioLivePreviewDto {
    #[serde(default = "default_empty_vec")]
    pub columns: Vec<StudioPreviewColumnDto>,
    #[serde(default = "default_empty_vec")]
    pub rows: Vec<StudioPreviewRowDto>,
    pub total_row_count: u32,
    pub truncated: bool,
    pub dry_run: bool,
    #[serde(default = "default_empty_vec")]
    pub diagnostics: Vec<StudioCellDiagnosticDto>,
    #[serde(default = "default_empty_vec")]
    pub provenance_edges: Vec<StudioProvenanceEdgeDto>,
    pub validation_passed: bool,
    pub validation_error_count: u64,
}

/// Aggregated streaming batch, handoff transport, and column-projection telemetry for Studio UI.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StudioStreamingTelemetryDto {
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub batches_processed: Option<u64>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub handoff_transport: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub projected_columns_count: Option<u64>,
}

/// Discovered and reloaded process-port binary attestation counts surfaced in Studio UI.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StudioAttestationSummaryDto {
    pub discovered_count: u32,
    pub reloaded_count: u32,
    pub pinned_match_count: u32,
    pub pinned_drift_count: u32,
    pub unpinned_count: u32,
    pub missing_binary_count: u32,
}
