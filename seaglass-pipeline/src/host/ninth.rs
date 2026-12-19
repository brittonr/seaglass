const fn default_none<T>() -> Option<T> {
    None
}

const fn default_empty_vec<T>() -> Vec<T> {
    Vec::new()
}

/// Redaction-safe diagnostic emitted by a host-authorized provider endpoint.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ProviderDiagnosticReceipt {
    /// Diagnostic severity (`info`, `warning`, or `error`).
    pub severity: String,
    /// Redaction-safe diagnostic code.
    pub code: String,
    /// Redaction-safe diagnostic message.
    pub message: String,
    /// Optional redaction-safe diagnostic path or locator.
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Optional 0-based row coordinate pinned by the provider (zero PII).
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub row_index: Option<u64>,
    /// Optional redaction-safe column name pinned by the provider.
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub column: Option<String>,
    /// Optional redaction-safe rule identifier pinned by the provider.
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    /// Optional redaction-safe fix hint (never cell values or filesystem paths).
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub fix_hint: Option<String>,
}

/// Redaction-safe cross-boundary column/cell lineage edge surfaced in audit receipts and reports.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ProviderProvenanceEdgeReceipt {
    /// Redaction-safe source column name.
    pub source_column: String,
    /// Redaction-safe target column name.
    pub target_column: String,
    /// Redaction-safe derivation operation identifier.
    pub derivation_op: String,
    /// Optional redaction-safe rule identifier.
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
}

/// Redaction-safe provider transform receipt metadata surfaced in audit receipts and reports.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ProviderTransformReceipt {
    /// Provider name (redaction-checked).
    pub provider: String,
    /// Transform operation or endpoint name (redaction-checked).
    pub operation: String,
    /// Provider receipt status (`planned`, `succeeded`, `failed`, or `denied`).
    pub status: String,
    /// Redacted endpoint reference, when reported by the provider.
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub endpoint_ref: Option<String>,
    /// Canonical lowercase BLAKE3-256 output data digest, when reported by the provider.
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub output_data_hash: Option<String>,
    /// Redacted diagnostics emitted by the provider transform.
    #[serde(default = "default_empty_vec", skip_serializing_if = "Vec::is_empty")]
    pub diagnostics: Vec<ProviderDiagnosticReceipt>,
    /// Redacted cross-boundary cell/column provenance edges emitted by the provider transform.
    #[serde(default = "default_empty_vec", skip_serializing_if = "Vec::is_empty")]
    pub provenance_edges: Vec<ProviderProvenanceEdgeReceipt>,
    /// Optional count of streamed batches processed during chunked transform execution.
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub batches_processed: Option<u64>,
    /// Optional redaction-safe data-plane handoff transport identifier (e.g. `file_0600`, `memfd_sealed`).
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub handoff_transport: Option<String>,
    /// Optional count of projected columns pushed down during execution.
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub projected_columns_count: Option<u64>,
}

/// Redaction-safe provider source receipt metadata surfaced in audit receipts and reports.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ProviderSourceReceipt {
    /// Provider name (redaction-checked).
    pub provider: String,
    /// Source operation or endpoint name (redaction-checked).
    pub operation: String,
    /// Provider receipt status (`planned`, `succeeded`, `failed`, or `denied`).
    pub status: String,
    /// Redacted endpoint reference, when reported by the provider.
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub endpoint_ref: Option<String>,
    /// Canonical lowercase BLAKE3-256 output data digest, when reported by the provider.
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub output_data_hash: Option<String>,
    /// Redacted diagnostics emitted by the provider source.
    #[serde(default = "default_empty_vec", skip_serializing_if = "Vec::is_empty")]
    pub diagnostics: Vec<ProviderDiagnosticReceipt>,
    /// Redacted cross-boundary cell/column provenance edges emitted by the provider source.
    #[serde(default = "default_empty_vec", skip_serializing_if = "Vec::is_empty")]
    pub provenance_edges: Vec<ProviderProvenanceEdgeReceipt>,
    /// Optional count of streamed batches processed during chunked source execution.
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub batches_processed: Option<u64>,
    /// Optional redaction-safe data-plane handoff transport identifier (e.g. `file_0600`, `memfd_sealed`).
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub handoff_transport: Option<String>,
    /// Optional count of projected columns pushed down to the provider source.
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub projected_columns_count: Option<u64>,
}

/// Redaction-safe provider sink receipt metadata surfaced in audit receipts and reports.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ProviderSinkReceipt {
    /// Provider name (redaction-checked).
    pub provider: String,
    /// Sink operation or endpoint name (redaction-checked).
    pub operation: String,
    /// Provider receipt status (`planned`, `succeeded`, `failed`, or `denied`).
    pub status: String,
    /// Redacted endpoint reference, when reported by the provider.
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub endpoint_ref: Option<String>,
    /// Canonical lowercase BLAKE3-256 output data digest, when reported by the provider.
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub output_data_hash: Option<String>,
    /// Redaction-safe idempotency key, when reported by the provider.
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub idempotency_key: Option<String>,
    /// Redaction-safe transaction reference, when reported by the provider.
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub transaction_ref: Option<String>,
    /// Redacted diagnostics emitted by the provider sink.
    #[serde(default = "default_empty_vec", skip_serializing_if = "Vec::is_empty")]
    pub diagnostics: Vec<ProviderDiagnosticReceipt>,
    /// Redacted cross-boundary cell/column provenance edges emitted by the provider sink.
    #[serde(default = "default_empty_vec", skip_serializing_if = "Vec::is_empty")]
    pub provenance_edges: Vec<ProviderProvenanceEdgeReceipt>,
    /// Optional count of streamed batches processed during chunked sink execution.
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub batches_processed: Option<u64>,
    /// Optional redaction-safe data-plane handoff transport identifier (e.g. `file_0600`, `memfd_sealed`).
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub handoff_transport: Option<String>,
    /// Optional count of projected columns carried into sink execution.
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub projected_columns_count: Option<u64>,
}

const MAX_AGGREGATED_PROVENANCE_EDGES: usize = 4096;

/// Aggregate and deduplicate redacted cell/column provenance edges across all provider receipts
/// in deterministic pipeline order (sources -> transforms -> sinks).
pub fn collect_provider_provenance_edges(
    provider_sources: &[ProviderSourceReceipt],
    provider_transforms: &[ProviderTransformReceipt],
    provider_sinks: &[ProviderSinkReceipt],
) -> Vec<ProviderProvenanceEdgeReceipt> {
    debug_assert!(MAX_AGGREGATED_PROVENANCE_EDGES > 0);
    let mut collected = Vec::new();
    let all_edges = provider_sources
        .iter()
        .flat_map(|receipt| receipt.provenance_edges.iter())
        .chain(
            provider_transforms
                .iter()
                .flat_map(|receipt| receipt.provenance_edges.iter()),
        )
        .chain(
            provider_sinks
                .iter()
                .flat_map(|receipt| receipt.provenance_edges.iter()),
        );
    for edge in all_edges {
        if collected.len() >= MAX_AGGREGATED_PROVENANCE_EDGES {
            break;
        }
        if !collected.contains(edge) {
            collected.push(edge.clone());
        }
    }
    debug_assert!(collected.len() <= MAX_AGGREGATED_PROVENANCE_EDGES);
    collected
}

/// Failure returned by provider sink execution, retaining a verified-identity
/// unsuccessful receipt (`failed`/`denied`) so audit receipts keep its diagnostics.
#[derive(Debug)]
pub struct ProviderSinkError {
    pub error: crate::executor::ExecutorError,
    pub receipt: Option<Box<seaglass_registry_model::ExecutionReceipt>>,
}

impl From<crate::executor::ExecutorError> for ProviderSinkError {
    fn from(error: crate::executor::ExecutorError) -> Self {
        Self {
            error,
            receipt: None,
        }
    }
}

/// Failure returned by provider source execution, retaining a verified-identity
/// unsuccessful receipt (`failed`/`denied`) so audit receipts keep its diagnostics.
#[derive(Debug)]
pub struct ProviderSourceError {
    pub error: crate::executor::ExecutorError,
    pub receipt: Option<Box<seaglass_registry_model::ExecutionReceipt>>,
}

impl From<crate::executor::ExecutorError> for ProviderSourceError {
    fn from(error: crate::executor::ExecutorError) -> Self {
        Self {
            error,
            receipt: None,
        }
    }
}

/// Failure returned by provider transform execution, retaining a verified-identity
/// unsuccessful receipt (`failed`/`denied`) so audit receipts keep its diagnostics.
#[derive(Debug)]
pub struct ProviderTransformError {
    pub error: crate::executor::ExecutorError,
    pub receipt: Option<Box<seaglass_registry_model::ExecutionReceipt>>,
}

impl From<crate::executor::ExecutorError> for ProviderTransformError {
    fn from(error: crate::executor::ExecutorError) -> Self {
        Self {
            error,
            receipt: None,
        }
    }
}
