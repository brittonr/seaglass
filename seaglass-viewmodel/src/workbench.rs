//! Studio live-preview, cell-pinned diagnostic, diff-preview, and provider-catalog projections.

pub mod first;
pub mod second;
pub mod third;

#[cfg(test)]
mod fourth;

pub use first::{
    StudioAttestationSummary, StudioCellChange, StudioCellDiagnostic, StudioCellPin,
    StudioDiagnosticPhase, StudioDiffPreview, StudioLivePreview, StudioPreviewColumn,
    StudioPreviewRow, StudioProvenanceEdge, StudioProviderCatalogEntry, StudioProviderColumn,
    StudioProviderEndpoint, StudioRowDiff, StudioRowDiffKind, StudioStreamingTelemetry,
    DEFAULT_STUDIO_PREVIEW_MAX_ROWS, HARD_STUDIO_PREVIEW_MAX_ROWS,
};
pub use second::{
    project_diagnostics_from_failure, project_diagnostics_from_receipt, project_live_preview,
    project_provider_catalog, project_provider_catalog_with_attestation,
};
#[cfg(not(target_arch = "wasm32"))]
pub use third::summarize_discovered_attestation;
pub use third::{
    project_diff_preview, project_provenance_from_receipt, project_streaming_telemetry_from_receipt,
};
