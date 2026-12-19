//! Studio live-preview, cell-pinned diagnostic, diff-preview, and provider-catalog projections.

pub mod crossfilter;
pub mod cursors;
pub mod fifth;
pub mod first;
pub mod second;
pub mod sixth;
pub mod third;

#[cfg(test)]
mod collabtests;
#[cfg(test)]
mod fourth;
#[cfg(test)]
mod seventh;

pub use crossfilter::StudioChartCrossFilterState;
pub use cursors::{
    PresenceCursor, PresenceRegistry, PresenceWindow, DEFAULT_MAX_PRESENCE_PEERS,
    DEFAULT_PRESENCE_TTL_MS, HARD_MAX_PRESENCE_PEERS,
};
pub use fifth::{
    StudioColumnTypeDrift, StudioLineageContractReport, StudioLineageStep, StudioTableDiffSample,
    StudioTableDiffSummary,
};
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
pub use sixth::{
    project_column_lineage_trace, project_contract_violations_to_cell_diagnostics,
    project_lineage_contract_report, project_table_diff_summary,
};
#[cfg(not(target_arch = "wasm32"))]
pub use third::summarize_discovered_attestation;
pub use third::{
    project_diff_preview, project_provenance_from_receipt, project_streaming_telemetry_from_receipt,
};
