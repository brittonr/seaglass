//! Studio Process-Ports catalog, live preview, cell-pinned diagnostics, and provenance UI.

pub mod contractsections;
pub mod model;
pub mod panel;
pub mod sections;
pub mod state;
pub mod workbenchmodel;
pub mod workbenchsections;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod workbenchtests;

pub use model::{
    StudioAttestationSummaryDto, StudioAutocompleteEntry, StudioCellDiagnosticDto,
    StudioCellPinDto, StudioLivePreviewDto, StudioPreviewColumnDto, StudioPreviewRowDto,
    StudioProvenanceEdgeDto, StudioProviderColumnDto, StudioProviderEndpointDto,
    StudioProviderEntryDto, StudioStreamingTelemetryDto,
};
pub use panel::{StudioProcessPortsPanel, StudioProcessPortsPanelProps};
pub use state::StudioWorkbenchState;
pub use workbenchmodel::{
    DatalogContractSummaryDto, DatalogContractViolationDto, HybridOffloadStatusDto,
    NickelPatchHunkDto, NickelPatchPreviewDto, OffloadExecutionMode, TableDiffSummaryDto,
    TableDiffTypeChangeDto,
};
