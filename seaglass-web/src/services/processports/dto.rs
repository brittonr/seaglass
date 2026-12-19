//! Typed daemon HTTP DTOs for `/process-ports` and `/preview`.

const fn default_none<T>() -> Option<T> {
    None
}

const fn default_empty_vec<T>() -> Vec<T> {
    Vec::new()
}

const fn default_false() -> bool {
    false
}

const fn default_true() -> bool {
    true
}

const fn default_max_rows() -> u32 {
    100
}

const fn default_zero() -> u32 {
    0
}

/// Request payload for `POST /process-ports/attach`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DaemonAttachRequestDto {
    #[serde(default = "default_empty_vec")]
    pub config_paths: Vec<String>,
}

/// Response payload for `DELETE /process-ports`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DaemonDetachResponseDto {
    pub detached_provider_count: u32,
    #[serde(default = "default_empty_vec")]
    pub detached_providers: Vec<String>,
}

/// Concrete `TableSchema` column summary from `GET /process-ports`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DaemonProviderColumnDto {
    pub name: String,
    pub data_type: String,
    pub nullable: bool,
}

/// Endpoint summary from `GET /process-ports`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DaemonProviderEndpointDto {
    pub name: String,
    pub mode: String,
    pub display_name: String,
    pub description: String,
    #[serde(default = "default_empty_vec")]
    pub capabilities: Vec<String>,
    #[serde(default = "default_empty_vec")]
    pub columns: Vec<DaemonProviderColumnDto>,
    #[serde(default = "default_empty_vec")]
    pub parameter_names: Vec<String>,
}

/// Attached provider manifest summary from `GET /process-ports`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DaemonProviderManifestDto {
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
    pub source_endpoints: Vec<DaemonProviderEndpointDto>,
    #[serde(default = "default_empty_vec")]
    pub sink_endpoints: Vec<DaemonProviderEndpointDto>,
    #[serde(default = "default_empty_vec")]
    pub transform_endpoints: Vec<DaemonProviderEndpointDto>,
}

/// Catalog response returned by `GET /process-ports` and `POST /process-ports/attach`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DaemonProviderCatalogDto {
    pub attached: bool,
    pub provider_count: u32,
    #[serde(default = "default_empty_vec")]
    pub providers: Vec<DaemonProviderManifestDto>,
}

/// Request payload for `POST /preview`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DaemonLivePreviewRequestDto {
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub pipeline_source: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub input_csv: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub input_rows: Option<Vec<std::collections::BTreeMap<String, serde_json::Value>>>,
    #[serde(default = "default_true")]
    pub dry_run: bool,
    #[serde(default = "default_max_rows")]
    pub max_rows: u32,
}

impl Default for DaemonLivePreviewRequestDto {
    fn default() -> Self {
        Self {
            pipeline_source: None,
            input_csv: None,
            input_rows: None,
            dry_run: true,
            max_rows: default_max_rows(),
        }
    }
}

/// Column header summary in a daemon `POST /preview` response.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DaemonLivePreviewColumnDto {
    pub name: String,
    pub data_type: String,
}

/// Redacted cell-pinned diagnostic returned by daemon `POST /preview`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DaemonLivePreviewDiagnosticDto {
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

/// Cross-boundary cell lineage edge returned by daemon `POST /preview`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DaemonProvenanceEdgeDto {
    pub source_column: String,
    pub target_column: String,
    pub derivation_op: String,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
}

/// Response returned by daemon `POST /preview`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DaemonLivePreviewResponseDto {
    #[serde(default = "default_empty_vec")]
    pub columns: Vec<DaemonLivePreviewColumnDto>,
    #[serde(default = "default_empty_vec")]
    pub rows: Vec<std::collections::BTreeMap<String, serde_json::Value>>,
    pub total_row_count: u32,
    pub truncated: bool,
    pub dry_run: bool,
    #[serde(default = "default_empty_vec")]
    pub diagnostics: Vec<DaemonLivePreviewDiagnosticDto>,
    #[serde(default = "default_empty_vec")]
    pub provenance_edges: Vec<DaemonProvenanceEdgeDto>,
    pub validation_passed: bool,
    pub validation_error_count: u64,
    #[serde(default = "default_zero")]
    pub provider_source_count: u32,
    #[serde(default = "default_zero")]
    pub provider_transform_count: u32,
    #[serde(default = "default_zero")]
    pub provider_sink_count: u32,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub batches_processed: Option<u64>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub handoff_transport: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub projected_columns_count: Option<u64>,
}

/// Live binary attestation status for a discovered host-authorized process-port descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DaemonDiscoveredAttestationStatusDto {
    PinnedMatch,
    PinnedDrift,
    Unpinned,
    MissingBinary,
}

/// Discovered host-authorized process-port descriptor returned by `GET /process-ports/discover`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DaemonDiscoveredProcessPortEntryDto {
    pub config_path: String,
    #[serde(default = "default_empty_vec")]
    pub provider_names: Vec<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub executable_blake3_pinned: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub executable_blake3_live: Option<String>,
    pub attestation_status: DaemonDiscoveredAttestationStatusDto,
}

/// Response returned by `GET /process-ports/discover`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DaemonDiscoverProcessPortsResponseDto {
    pub discovered_count: u32,
    pub pinned_match_count: u32,
    pub pinned_drift_count: u32,
    pub unpinned_count: u32,
    pub missing_binary_count: u32,
    #[serde(default = "default_empty_vec")]
    pub entries: Vec<DaemonDiscoveredProcessPortEntryDto>,
}

/// Response returned by `POST /process-ports/reload`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DaemonReloadProcessPortsResponseDto {
    pub reloaded_count: u32,
    #[serde(default = "default_empty_vec")]
    pub providers: Vec<DaemonProviderManifestDto>,
    pub pinned_count: u32,
    pub drifted_count: u32,
}
