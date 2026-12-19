//! Pipeline domain types — pure data structures shared across workspace crates.
//!
//! These types define the core pipeline model: transformations, validations,
//! positions, input sources, and configuration. No execution logic, no I/O.

#[path = "config.rs"]
mod runtime_settings;
pub mod config {
    pub use super::runtime_settings::*;
}
pub mod constants;
#[path = "dag.rs"]
mod dependency_sort;
pub mod dag {
    pub use super::dependency_sort::*;
}
#[path = "editor/graph.rs"]
mod canvas_model;
pub mod editor_graph {
    pub use super::canvas_model::*;
}
#[path = "editor/layout.rs"]
mod canvas_arrange;
pub mod editor_layout {
    pub use super::canvas_arrange::*;
}
#[path = "editor/group.rs"]
mod canvas_groups;
pub mod editor_group {
    pub use super::canvas_groups::*;
}
#[path = "editor/viewport.rs"]
mod camera;
pub mod editor_viewport {
    pub use super::camera::*;
}
#[path = "execution/capabilities.rs"]
mod runtime_features;
pub mod execution_capabilities {
    pub use super::runtime_features::*;
}
#[path = "execution/state.rs"]
mod runtime_status;
pub mod execution_state {
    pub use super::runtime_status::*;
}
pub mod factory;
#[path = "fingerprint.rs"]
mod stable_hashes;
pub mod fingerprint {
    pub use super::stable_hashes::*;
}
#[path = "input/source.rs"]
pub mod input_source;
#[path = "node.rs"]
mod step;
pub mod node {
    pub use super::step::*;
}
#[path = "node/lookup.rs"]
mod source_lookup;
pub mod node_lookup {
    pub use super::source_lookup::*;
}
pub mod node_runtime_state {
    pub use seaglass_pipeline_runtime_state::*;
}
#[path = "node/role.rs"]
mod role_facts;
pub mod node_role {
    pub use super::role_facts::*;
}
#[path = "node/comparison.rs"]
mod diffing;
pub mod node_comparison {
    pub use super::diffing::*;
}
#[path = "node/run_stamp.rs"]
mod execution_memo;
pub mod node_run_stamp {
    pub use super::execution_memo::*;
}
#[path = "pipeline.rs"]
mod spec;
pub mod pipeline {
    pub use super::spec::*;
}
#[path = "pipeline/index.rs"]
mod lookup;
pub mod pipeline_index {
    pub use super::lookup::*;
}
#[path = "pipeline/state.rs"]
mod lifecycle;
pub mod pipeline_state {
    pub use super::lifecycle::*;
}
#[path = "pipeline/validation.rs"]
mod rules;
pub mod pipeline_validation {
    pub use super::rules::*;
}
#[path = "position.rs"]
mod coordinates;
pub mod port;
pub mod position {
    pub use super::coordinates::*;
}
#[path = "refactor/session.rs"]
mod change_log;
pub mod refactor_session {
    pub use super::change_log::*;
}
#[path = "remote/dependency/sync.rs"]
mod external_inputs;
pub mod remote_dependency_sync {
    pub use super::external_inputs::*;
}
#[path = "schema/type/discovery.rs"]
mod known_outputs;
pub mod schema_type_discovery {
    pub use super::known_outputs::*;
}
#[path = "transformation.rs"]
mod operation;
pub mod transformation {
    pub use super::operation::*;
}
#[path = "transformation/parallel/plan.rs"]
mod parallel_transform_planner;
pub mod transformation_parallel_plan {
    pub use super::parallel_transform_planner::*;
}
#[path = "validation/error.rs"]
mod rule_failure;
pub mod validation_error {
    pub use super::rule_failure::*;
}
#[path = "validation/item.rs"]
mod rule;
pub mod validation_item {
    pub use super::rule::*;
}
#[path = "validation/report.rs"]
mod rule_summary;
pub mod validation_report {
    pub use super::rule_summary::*;
}
#[path = "validation/tags.rs"]
pub mod validation_tags;

// Re-export commonly-used types for convenience
pub use config::{
    InputEndpoint, OutputEndpoint, ProviderEndpointSpec, ProviderEndpointRequest,
    ProviderParameter, ProviderParameterRef,
};
pub use editor_graph::{Edge, EditorGraph, EditorNode, GraphError};
pub use editor_viewport::EditorViewport;
pub use execution_capabilities::{
    canonical_execution_capabilities, execution_capability_inventory,
    validate_execution_capability_inventory, ExecutionCapability, ExecutionCapabilityAuditError,
    ExecutionCapabilityStatus, ExecutionCapabilitySurface,
};
pub use execution_state::NodeExecutionState;
pub use fingerprint::{
    ContentFingerprint, NodeFingerprint, PipelineIdentity, ValidationFingerprint,
};
pub use input_source::InputSource;
pub use seaglass_kernel::pipeline::{NodeId, NodeIdError};
pub use node::Node;
pub use node_lookup::{
    available_input_source_options_from_nodes, available_input_sources_from_nodes,
    can_use_as_input_source_from_nodes, connection_candidate_from_input_source,
    display_name_to_source_id_from_nodes, execution_order_indices_from_nodes,
    input_source_candidates_from_nodes, resolve_input_source_name_from_nodes,
    resolve_input_source_option_from_nodes, source_selection_to_input_source_from_nodes,
    stable_source_value_from_input_source, stable_source_value_to_input_source_from_nodes,
    NodeConnectionCandidate, NodeConnectionRejectionReason, NodeLookupError, NodeSourceOption,
};
pub use node_role::{
    node_role_diagnostic, node_role_diagnostics, node_role_facts, plan_role_connection,
    NodeRoleAuthority, NodeRoleDiagnostic, NodeRoleError, NodeRoleFacts, NodeRoleKind,
    NodeRoleMetadata, NodeRoleOutputPolicy, NodeRolePlan, NodeRoleSchema,
};
pub use node_run_stamp::{NodeRunInputs, NodeRunStamp};
pub use node_runtime_state::{
    NodeRuntimeCacheState, NodeRuntimeStateError, NODE_RUNTIME_CACHE_STATE_OWNER,
};
pub use pipeline::Pipeline;
pub use pipeline_index::PipelineIndex;
pub use pipeline_state::PipelineState;
pub use port::{CompatibilityFn, Port, PortDirection, PortId, PortSpec};
pub use position::Position;
pub use refactor_session::{
    CompatibilityNote, RefactorDiagnostic, RefactorDiagnosticSeverity,
    RefactorExecutionDisposition, RefactorOperation, RefactorReference, RefactorReferenceKind,
    RefactorReferenceMigration, RefactorScope, RefactorSessionKind, RefactorSessionRecord,
    RefactorSessionRecordError, UnresolvedRefactorReason, UnresolvedRefactorReference,
    REFACTOR_SESSION_SCHEMA_VERSION,
};
pub use remote_dependency_sync::{
    HashAddressedDependencyFingerprint, HashAddressedRemoteDependency,
    RemoteDependencyAvailability, RemoteDependencyKind, RemoteDependencySyncError,
    RemoteDependencySyncPreconditions, REMOTE_DEPENDENCY_SYNC_SCHEMA_VERSION,
};
pub use schema_type_discovery::{
    decode_schema_type_discovery_catalog_preserves, encode_schema_type_discovery_catalog_preserves,
    validate_schema_type_discovery_preserves_schema, DiscoveryColumn, DiscoverySchemaCompatibility,
    DiscoveryTableSchema, ProducedTableDiscoveryRecord, SchemaTypeDiscoveryCatalog,
    SchemaTypeDiscoveryError, SchemaTypeDiscoveryPreservesError, TranscriptExampleDiscoveryRecord,
    TransformationDiscoveryRecord, ValidationRuleDiscoveryRecord,
    SCHEMA_TYPE_DISCOVERY_PRESERVES_KIND, SCHEMA_TYPE_DISCOVERY_PRESERVES_SCHEMA,
    SCHEMA_TYPE_DISCOVERY_PRESERVES_VERSION, SCHEMA_TYPE_DISCOVERY_SCHEMA_VERSION,
};
pub use transformation::{OutputMode, Transformation};
pub use transformation_parallel_plan::{
    plan_parallel_transform_groups, ParallelSafety, ParallelTransformDowngradeReason,
    ParallelTransformGroup, ParallelTransformGroupKind, ParallelTransformOptions,
    TransformParallelFacts,
};
pub use validation_error::ValidationErrorRecord;
pub use validation_item::Validation;
pub use validation_report::ValidationReport;
pub use validation_tags::TagColorConfig;
