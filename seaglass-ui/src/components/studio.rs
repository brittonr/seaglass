//! Studio Process-Ports catalog, live preview, cell-pinned diagnostics, and provenance UI.

pub mod model;
pub mod panel;
pub mod sections;
pub mod state;

#[cfg(test)]
mod tests;

pub use model::{
    StudioAttestationSummaryDto, StudioAutocompleteEntry, StudioCellDiagnosticDto,
    StudioCellPinDto, StudioLivePreviewDto, StudioPreviewColumnDto, StudioPreviewRowDto,
    StudioProvenanceEdgeDto, StudioProviderColumnDto, StudioProviderEndpointDto,
    StudioProviderEntryDto, StudioStreamingTelemetryDto,
};
pub use panel::{StudioProcessPortsPanel, StudioProcessPortsPanelProps};
pub use state::StudioWorkbenchState;
