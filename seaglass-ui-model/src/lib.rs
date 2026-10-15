#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::excessive_file_length,
        tigerstyle::underscore_in_module_filename,
        tigerstyle::non_trait_imports,
        tigerstyle::path_segment_repetition,
        tigerstyle::numeric_units,
        tigerstyle::assertion_density,
        tigerstyle::ambiguous_params,
        tigerstyle::borrowed_argument_types,
        tigerstyle::unbounded_collection_growth,
        reason = "UI model pure layout modules preserve UI-domain names and bounded fixture-derived collections"
    )
)]
//! UI vocabulary model types for Seaglass.
//!
//! This crate owns UI-facing shared vocabulary that does not require pipeline
//! execution, document storage, or Polars DataFrame dependencies.

mod bulk;
pub mod docking;
mod gestures;
mod levels;
mod node_diagnostics;
mod placement;
mod provenance;
pub mod shortcuts;
mod timeline;
#[path = "validation/tag/colors.rs"]
mod validation_tag_colors;
mod viewport;

pub mod flow;
pub mod history;
pub mod keybindings {
    pub use crate::shortcuts::*;
}
pub mod notifications;
pub mod pipeline;
pub mod severity;
#[path = "ui/actions.rs"]
pub mod ui_actions;

pub use bulk::{
    plan_bulk_node_operation, BulkFailurePolicy, BulkGraphFacts, BulkNodeOperation, BulkNodePlan,
    BulkNodePlanAction, BulkNodePlanDiagnostic, BulkNodePlanError, BulkNodePlanRequest,
};
pub use levels::Severity;
pub use node_diagnostics::{
    present_node_diagnostics, ExternalNodeDiagnosticFact, NodeBlockedDiagnostic,
    NodeCacheDiagnostic, NodeDiagnosticBadge, NodeDiagnosticFacts, NodeDiagnosticPresentation,
    NodeDiagnosticSeverity, NodeExecutionDiagnostic, NodeSchemaDiagnostic,
    NodeValidationDiagnostic,
};
pub use pipeline::{
    apply_node_selection_intent, NodeSelectionEvent, NodeSelectionIntent, NodeSelectionNoopReason,
    NodeSelectionOrigin, NodeSelectionOutcome, NodeSelectionState, PipelineUiState,
    PipelineUiStateError,
};
pub use provenance::{
    present_node_provenance, NodeArtifactProvenance, NodeCacheProvenance, NodeCacheStatus,
    NodeExecutionProvenance, NodeProvenanceBadge, NodeProvenanceError, NodeProvenanceFacts,
    NodeProvenanceFreshness, NodeProvenancePresentation, NodeProvenanceRow, NodeProvenanceTone,
    NodeReceiptProvenance, NodeSchemaProvenance, NodeShapeProvenance, NodeValidationProvenance,
};
pub use validation_tag_colors::{ValidationTagColorPolicy, ValidationTagColorPolicyError};
