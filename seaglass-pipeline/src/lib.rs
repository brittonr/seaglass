#![allow(clippy::module_name_repetitions)]
//! Pipeline execution engine for Seaglass.
//!
//! This crate contains the pipeline executor, caching, validation,
//! streaming, parallel execution, memory tracking, and type inference.
//! It depends on `seaglass-types` for pipeline model types and
//! `seaglass-transformations` for transformation implementations.

#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

// Schema re-exports (internal convenience for crate::schema::* usage)
pub(crate) mod schema;

// Architectural boundary: no-op debug instrumentation (seaglass-core eliminated)
pub mod debug;

// Pipeline DAG (generic execution-graph compatibility adapter)
pub mod dag;

// Pipeline execution
pub mod artifact_provenance;
pub mod backend;
pub mod executor;
pub mod export_effects;
pub mod expression;
mod host;
pub mod logical;
pub mod mapping;
pub mod provider_boundary;
pub mod provider_execution {
    pub use crate::host::fifth::{apply_transform, apply_transform_chunked};
    pub use crate::host::first::{ProviderSinkError, ProviderSourceError, ProviderTransformError};
    pub use crate::host::fourth::{
        read_source, read_source_with_projection, validate_source, validate_transform,
    };
    pub use crate::host::second::dataframe_to_table_schema;
    pub use crate::host::sixth::{plan_sink, write_sink, write_sink_chunked, write_sink_with_plan};

    pub(crate) fn read_source_endpoints_parallel(
        endpoints: &std::collections::BTreeMap<
            String,
            seaglass_kernel::pipeline::config::ProviderEndpointSpec,
        >,
        host: &seaglass_registry_model::ProviderHostCapability,
    ) -> Result<
        Vec<(
            String,
            polars::prelude::DataFrame,
            seaglass_registry_model::ExecutionReceipt,
        )>,
        Box<crate::host::fanout::ParallelSourceFailure>,
    > {
        crate::host::fanout::read_source_endpoints_parallel(endpoints, host)
    }

    pub(crate) fn read_pipeline_source_detailed(
        pipeline: &crate::schema::Pipeline,
        endpoint: &seaglass_kernel::pipeline::config::ProviderEndpointSpec,
        host: &seaglass_registry_model::ProviderHostCapability,
        options: &crate::executor::ExecutionOptions,
    ) -> Result<
        (
            polars::prelude::DataFrame,
            seaglass_registry_model::ExecutionReceipt,
        ),
        ProviderSourceError,
    > {
        crate::host::fourth::read_pipeline_source_detailed(pipeline, endpoint, host, options)
    }

    pub(crate) fn apply_transform_detailed_with_batch(
        endpoint: &seaglass_kernel::pipeline::config::ProviderEndpointSpec,
        host: &seaglass_registry_model::ProviderHostCapability,
        input: &polars::prelude::DataFrame,
        node_id: &str,
        forced_batch_rows: Option<usize>,
    ) -> Result<
        (
            polars::prelude::DataFrame,
            seaglass_registry_model::ExecutionReceipt,
        ),
        ProviderTransformError,
    > {
        crate::host::fifth::apply_transform_detailed_with_batch(
            endpoint,
            host,
            input,
            node_id,
            forced_batch_rows,
        )
    }

    pub(crate) fn write_sink_with_plan_detailed_with_batch(
        endpoint: &seaglass_kernel::pipeline::config::ProviderEndpointSpec,
        host: &seaglass_registry_model::ProviderHostCapability,
        output: &polars::prelude::DataFrame,
        plan: &crate::executor::planner::ExecutionSinkPlan,
        forced_batch_rows: Option<usize>,
    ) -> Result<seaglass_registry_model::ExecutionReceipt, ProviderSinkError> {
        crate::host::sixth::write_sink_with_plan_detailed_with_batch(
            endpoint,
            host,
            output,
            plan,
            forced_batch_rows,
        )
    }
}
pub mod runtime;
pub mod transformation_bridge;
pub mod transformation_semantics;

// Caching
pub mod cache;

// Validation
pub mod validated_pipeline;
pub mod validation;

// Execution policies and streaming I/O helpers
pub mod lazy_execution;
pub mod parallel;
pub mod streaming;

// Memory management
pub mod memory;

// Analysis and tracking
pub mod node_comparison;
pub mod type_inference;

// Services (executor-dependent only: sample data, pipeline I/O)
pub mod services;

pub mod engine_owner {
    pub use crate::executor::{materialization_owner, ooc, output_policy_owner, planner_owner};
}

pub use crate::executor::ooc::{
    execute_chunked_parquet_to_parquet, first_eager_only_operator, plan_out_of_core_execution,
    rolling_dataframe_blake3, stream_lazy_frame_with_budget, LazyStreamRequest,
    OutOfCoreParquetRunResult, OutOfCorePlan, OutOfCorePlanRequest, OutOfCoreStreamResult,
    OutOfCoreTelemetry, ParquetChunkRunRequest, RollingFrameHasher, StreamingMemoryBudget,
};

pub mod logical_owner {
    pub use crate::logical::{BackendCapabilities, LogicalFeature, LogicalOperation, LogicalPlan};
}

pub mod transformation_owner {
    pub use crate::{transformation_bridge, transformation_semantics};
}

pub mod validation_owner {
    pub use crate::{validated_pipeline, validation};
}

pub mod streaming_owner {
    pub use crate::streaming;
}

pub mod cache_owner {
    pub use crate::cache;
}

// Keep the public pipeline model surface while importing each symbol from its real owner.
pub use seaglass_kernel::editor::ports as port;
pub use seaglass_kernel::editor::{
    CompatibilityFn, Edge, EditorNode, GraphError, Port, PortDirection, PortId, PortSpec, Position,
};
pub use seaglass_kernel::pipeline::input::{self as input_source, InputSource};
pub use seaglass_pipeline_runtime_state::{
    self as node_runtime_state, NodeRuntimeCacheState, NodeRuntimeStateError,
    NODE_RUNTIME_CACHE_STATE_OWNER,
};
pub use seaglass_types::errors::SchemaError;
pub mod config {
    pub use seaglass_kernel::pipeline::config::IoConfig;
    pub use seaglass_types::pipeline::config::ExecutionConfig;
    pub use seaglass_types::pipeline::config::Metadata;
    pub use seaglass_types::pipeline::config::ValidationConfig;
}

pub mod constants {
    pub use seaglass_types::pipeline::constants::DEBUG_SAMPLE_ROW_INDICES;
    pub use seaglass_types::pipeline::constants::DEFAULT_BATCH_SIZE;
    pub use seaglass_types::pipeline::constants::DEFAULT_CSV_DELIMITER;
    pub use seaglass_types::pipeline::constants::DEFAULT_LOG_LEVEL;
    pub use seaglass_types::pipeline::constants::DEFAULT_MAX_ERRORS;
    pub use seaglass_types::pipeline::constants::DEFAULT_MAX_WARNINGS;
    pub use seaglass_types::pipeline::constants::DEFAULT_MEMORY_LIMIT;
    pub use seaglass_types::pipeline::constants::DEFAULT_NODE_SPACING;
    pub use seaglass_types::pipeline::constants::DEFAULT_START_X;
    pub use seaglass_types::pipeline::constants::DEFAULT_START_Y;
    pub use seaglass_types::pipeline::constants::DEFAULT_TIMEOUT;
    pub use seaglass_types::pipeline::constants::DEFAULT_VERSION;
    pub use seaglass_types::pipeline::constants::SAMPLE_DATA_ROW_INDICES;
    pub use seaglass_types::pipeline::constants::SUPPORTED_INPUT_FORMATS;
    pub use seaglass_types::pipeline::constants::SUPPORTED_OUTPUT_FORMATS;
}

pub mod editor_group {
    pub use seaglass_types::pipeline::editor_group::plan_editor_node_group_operation;
    pub use seaglass_types::pipeline::editor_group::validate_editor_node_groups;
    pub use seaglass_types::pipeline::editor_group::EditorNodeGroup;
    pub use seaglass_types::pipeline::editor_group::EditorNodeGroupCommandPlan;
    pub use seaglass_types::pipeline::editor_group::EditorNodeGroupError;
    pub use seaglass_types::pipeline::editor_group::EditorNodeGroupOperation;
    pub use seaglass_types::pipeline::editor_group::GroupLayoutBounds;
}

pub mod editor_layout {
    pub use seaglass_types::pipeline::editor_layout::apply_editor_layout_placements;
    pub use seaglass_types::pipeline::editor_layout::auto_layout;
    pub use seaglass_types::pipeline::editor_layout::editor_layout_graph_facts;
    pub use seaglass_types::pipeline::editor_layout::try_auto_layout;
    pub use seaglass_ui_model::flow::editor_layout::compute_editor_layout;
    pub use seaglass_ui_model::flow::editor_layout::snap_to_grid;
    pub use seaglass_ui_model::flow::editor_layout::EditorLayoutEdgeFact;
    pub use seaglass_ui_model::flow::editor_layout::EditorLayoutError;
    pub use seaglass_ui_model::flow::editor_layout::EditorLayoutGraphFacts;
    pub use seaglass_ui_model::flow::editor_layout::EditorLayoutNodeFact;
    pub use seaglass_ui_model::flow::editor_layout::EditorLayoutPlacement;
    pub use seaglass_ui_model::flow::editor_layout::EditorLayoutPosition;
    pub use seaglass_ui_model::flow::editor_layout::GridCoordinatePx;
    pub use seaglass_ui_model::flow::editor_layout::GridSizePx;
    pub use seaglass_ui_model::flow::editor_layout::LayoutConfig;
    pub use seaglass_ui_model::flow::editor_layout::LayoutDirection;
    pub use seaglass_ui_model::flow::editor_layout::UNPOSITIONED;
}

pub mod editor_viewport {
    pub use seaglass_types::pipeline::editor_viewport::EditorViewport;
    pub use seaglass_types::pipeline::editor_viewport::MAX_ZOOM;
    pub use seaglass_types::pipeline::editor_viewport::MIN_ZOOM;
    pub use seaglass_types::pipeline::editor_viewport::ZOOM_STEP;
}

pub mod execution_capabilities {
    pub use seaglass_types::pipeline::execution_capabilities::canonical_execution_capabilities;
    pub use seaglass_types::pipeline::execution_capabilities::execution_capability_inventory;
    pub use seaglass_types::pipeline::execution_capabilities::validate_execution_capability_inventory;
    pub use seaglass_types::pipeline::execution_capabilities::ExecutionCapability;
    pub use seaglass_types::pipeline::execution_capabilities::ExecutionCapabilityAuditError;
    pub use seaglass_types::pipeline::execution_capabilities::ExecutionCapabilityStatus;
    pub use seaglass_types::pipeline::execution_capabilities::ExecutionCapabilitySurface;
}

pub mod execution_state {
    pub use seaglass_types::pipeline::execution_state::NodeExecutionState;
}
pub mod fingerprint {
    pub use seaglass_types::pipeline::fingerprint::ContentFingerprint;
    pub use seaglass_types::pipeline::fingerprint::NodeFingerprint;
    pub use seaglass_types::pipeline::fingerprint::PipelineIdentity;
    pub use seaglass_types::pipeline::fingerprint::ValidationFingerprint;
}

pub mod node {
    pub use seaglass_types::pipeline::node::dataframe_content_digest;
    pub use seaglass_types::pipeline::node::dataframe_content_digest_with_limits;
    pub use seaglass_types::pipeline::node::hash_dataframe;
    pub use seaglass_types::pipeline::node::stable_dataframe_dtype_label;
    pub use seaglass_types::pipeline::node::try_hash_dataframe;
    pub use seaglass_types::pipeline::node::DataFrameDigestError;
    pub use seaglass_types::pipeline::node::DataFrameDigestLimits;
    pub use seaglass_types::pipeline::node::Node;
    pub use seaglass_types::pipeline::node::MAX_NESTED_DIGEST_COLLECTION_LENGTH;
    pub use seaglass_types::pipeline::node::MAX_NESTED_DIGEST_DTYPE_DEPTH;
    pub use seaglass_types::pipeline::node::MAX_NESTED_DIGEST_DTYPE_NODES;
    pub use seaglass_types::pipeline::node::MAX_NESTED_DIGEST_TOTAL_VALUES;
    pub use seaglass_types::pipeline::node::MAX_NESTED_DIGEST_VALUE_DEPTH;
}

pub mod node_lookup {
    pub use seaglass_types::pipeline::node_lookup::available_input_source_options_from_nodes;
    pub use seaglass_types::pipeline::node_lookup::available_input_sources_from_nodes;
    pub use seaglass_types::pipeline::node_lookup::can_use_as_input_source_from_nodes;
    pub use seaglass_types::pipeline::node_lookup::connection_candidate_from_input_source;
    pub use seaglass_types::pipeline::node_lookup::display_name_to_source_id_from_nodes;
    pub use seaglass_types::pipeline::node_lookup::execution_order_indices_from_nodes;
    pub use seaglass_types::pipeline::node_lookup::input_source_candidates_from_nodes;
    pub use seaglass_types::pipeline::node_lookup::resolve_input_source_name_from_nodes;
    pub use seaglass_types::pipeline::node_lookup::resolve_input_source_option_from_nodes;
    pub use seaglass_types::pipeline::node_lookup::source_selection_to_input_source_from_nodes;
    pub use seaglass_types::pipeline::node_lookup::stable_source_value_from_input_source;
    pub use seaglass_types::pipeline::node_lookup::stable_source_value_to_input_source_from_nodes;
    pub use seaglass_types::pipeline::node_lookup::NodeConnectionCandidate;
    pub use seaglass_types::pipeline::node_lookup::NodeConnectionRejectionReason;
    pub use seaglass_types::pipeline::node_lookup::NodeLookupError;
    pub use seaglass_types::pipeline::node_lookup::NodeSourceOption;
}

pub mod node_role {
    pub use seaglass_kernel::pipeline::NodeRoleKind;
    pub use seaglass_types::pipeline::node_role::node_role_diagnostic;
    pub use seaglass_types::pipeline::node_role::node_role_diagnostics;
    pub use seaglass_types::pipeline::node_role::node_role_facts;
    pub use seaglass_types::pipeline::node_role::plan_role_connection;
    pub use seaglass_types::pipeline::node_role::NodeRoleAuthority;
    pub use seaglass_types::pipeline::node_role::NodeRoleDiagnostic;
    pub use seaglass_types::pipeline::node_role::NodeRoleError;
    pub use seaglass_types::pipeline::node_role::NodeRoleFacts;
    pub use seaglass_types::pipeline::node_role::NodeRoleMetadata;
    pub use seaglass_types::pipeline::node_role::NodeRoleOutputPolicy;
    pub use seaglass_types::pipeline::node_role::NodeRolePlan;
    pub use seaglass_types::pipeline::node_role::NodeRoleSchema;
}

pub mod pipeline {
    pub use seaglass_types::pipeline::pipeline::Pipeline;
}
pub mod pipeline_index {
    pub use seaglass_types::pipeline::pipeline_index::PipelineIndex;
}
pub mod pipeline_state {
    pub use seaglass_types::pipeline::pipeline_state::PipelineState;
}
pub mod pipeline_validation {
    pub use seaglass_types::pipeline::pipeline_validation::PipelineValidator;
}
pub mod refactor_session {
    pub use seaglass_types::pipeline::refactor_session::CompatibilityNote;
    pub use seaglass_types::pipeline::refactor_session::RefactorDiagnostic;
    pub use seaglass_types::pipeline::refactor_session::RefactorDiagnosticSeverity;
    pub use seaglass_types::pipeline::refactor_session::RefactorExecutionDisposition;
    pub use seaglass_types::pipeline::refactor_session::RefactorOperation;
    pub use seaglass_types::pipeline::refactor_session::RefactorReference;
    pub use seaglass_types::pipeline::refactor_session::RefactorReferenceKind;
    pub use seaglass_types::pipeline::refactor_session::RefactorReferenceMigration;
    pub use seaglass_types::pipeline::refactor_session::RefactorScope;
    pub use seaglass_types::pipeline::refactor_session::RefactorSessionKind;
    pub use seaglass_types::pipeline::refactor_session::RefactorSessionRecord;
    pub use seaglass_types::pipeline::refactor_session::RefactorSessionRecordError;
    pub use seaglass_types::pipeline::refactor_session::UnresolvedRefactorReason;
    pub use seaglass_types::pipeline::refactor_session::UnresolvedRefactorReference;
    pub use seaglass_types::pipeline::refactor_session::REFACTOR_SESSION_SCHEMA_VERSION;
}

pub mod remote_dependency_sync {
    pub use seaglass_types::pipeline::remote_dependency_sync::HashAddressedDependencyFingerprint;
    pub use seaglass_types::pipeline::remote_dependency_sync::HashAddressedRemoteDependency;
    pub use seaglass_types::pipeline::remote_dependency_sync::RemoteDependencyAvailability;
    pub use seaglass_types::pipeline::remote_dependency_sync::RemoteDependencyKind;
    pub use seaglass_types::pipeline::remote_dependency_sync::RemoteDependencySyncError;
    pub use seaglass_types::pipeline::remote_dependency_sync::RemoteDependencySyncPreconditions;
    pub use seaglass_types::pipeline::remote_dependency_sync::REMOTE_DEPENDENCY_SYNC_SCHEMA_VERSION;
}

pub mod schema_type_discovery {
    pub use seaglass_types::pipeline::schema_type_discovery::decode_schema_type_discovery_catalog_preserves;
    pub use seaglass_types::pipeline::schema_type_discovery::encode_schema_type_discovery_catalog_preserves;
    pub use seaglass_types::pipeline::schema_type_discovery::validate_schema_type_discovery_preserves_schema;
    pub use seaglass_types::pipeline::schema_type_discovery::DiscoveryColumn;
    pub use seaglass_types::pipeline::schema_type_discovery::DiscoverySchemaCompatibility;
    pub use seaglass_types::pipeline::schema_type_discovery::DiscoveryTableSchema;
    pub use seaglass_types::pipeline::schema_type_discovery::ProducedTableDiscoveryRecord;
    pub use seaglass_types::pipeline::schema_type_discovery::SchemaTypeDiscoveryCatalog;
    pub use seaglass_types::pipeline::schema_type_discovery::SchemaTypeDiscoveryError;
    pub use seaglass_types::pipeline::schema_type_discovery::SchemaTypeDiscoveryPreservesError;
    pub use seaglass_types::pipeline::schema_type_discovery::TranscriptExampleDiscoveryRecord;
    pub use seaglass_types::pipeline::schema_type_discovery::TransformationDiscoveryRecord;
    pub use seaglass_types::pipeline::schema_type_discovery::ValidationRuleDiscoveryRecord;
    pub use seaglass_types::pipeline::schema_type_discovery::SCHEMA_TYPE_DISCOVERY_PRESERVES_KIND;
    pub use seaglass_types::pipeline::schema_type_discovery::SCHEMA_TYPE_DISCOVERY_PRESERVES_SCHEMA;
    pub use seaglass_types::pipeline::schema_type_discovery::SCHEMA_TYPE_DISCOVERY_PRESERVES_VERSION;
    pub use seaglass_types::pipeline::schema_type_discovery::SCHEMA_TYPE_DISCOVERY_SCHEMA_VERSION;
}

pub mod transformation {
    pub use seaglass_types::pipeline::transformation::OutputMode;
    pub use seaglass_types::pipeline::transformation::Transformation;
}

pub mod transformation_parallel_plan {
    pub use seaglass_types::pipeline::transformation_parallel_plan::plan_parallel_transform_groups;
    pub use seaglass_types::pipeline::transformation_parallel_plan::ParallelSafety;
    pub use seaglass_types::pipeline::transformation_parallel_plan::ParallelTransformDowngradeReason;
    pub use seaglass_types::pipeline::transformation_parallel_plan::ParallelTransformGroup;
    pub use seaglass_types::pipeline::transformation_parallel_plan::ParallelTransformGroupKind;
    pub use seaglass_types::pipeline::transformation_parallel_plan::ParallelTransformOptions;
    pub use seaglass_types::pipeline::transformation_parallel_plan::TransformParallelFacts;
}
pub mod validation_error {
    pub use seaglass_types::pipeline::validation_error::AggregateLevelErrorParams;
    pub use seaglass_types::pipeline::validation_error::PipelineValidationError;
    pub use seaglass_types::pipeline::validation_error::RowLevelErrorParams;
    pub use seaglass_types::pipeline::validation_error::ValidationErrorRecord;
}

pub mod validation_item {
    pub use seaglass_types::pipeline::validation_item::apply_tag_colors;
    pub use seaglass_types::pipeline::validation_item::filter_validations_by_tag;
    pub use seaglass_types::pipeline::validation_item::filter_validations_by_tags;
    pub use seaglass_types::pipeline::validation_item::get_validation_summary_by_tag;
    pub use seaglass_types::pipeline::validation_item::TagColorMap;
    pub use seaglass_types::pipeline::validation_item::Validation;

    pub mod colors {
        pub use seaglass_types::pipeline::validation_item::colors::BUSINESS_RULE;
        pub use seaglass_types::pipeline::validation_item::colors::CRITICAL;
        pub use seaglass_types::pipeline::validation_item::colors::DATA_QUALITY;
        pub use seaglass_types::pipeline::validation_item::colors::INFO;
        pub use seaglass_types::pipeline::validation_item::colors::PII;
        pub use seaglass_types::pipeline::validation_item::colors::SECURITY;
        pub use seaglass_types::pipeline::validation_item::colors::SUCCESS;
        pub use seaglass_types::pipeline::validation_item::colors::WARNING;
    }

    pub mod tags {
        pub use seaglass_types::pipeline::validation_item::tags::get_tag_color;
        pub use seaglass_types::pipeline::validation_item::tags::BUSINESS_RULE;
        pub use seaglass_types::pipeline::validation_item::tags::COMPLETENESS;
        pub use seaglass_types::pipeline::validation_item::tags::CRITICAL;
        pub use seaglass_types::pipeline::validation_item::tags::DATA_QUALITY;
        pub use seaglass_types::pipeline::validation_item::tags::FORMAT;
        pub use seaglass_types::pipeline::validation_item::tags::PII;
        pub use seaglass_types::pipeline::validation_item::tags::RANGE;
        pub use seaglass_types::pipeline::validation_item::tags::REQUIRED;
        pub use seaglass_types::pipeline::validation_item::tags::SECURITY;
    }
}

pub mod validation_report {
    pub use seaglass_types::pipeline::validation_report::LogEntry;
    pub use seaglass_types::pipeline::validation_report::LogLevel;
    pub use seaglass_types::pipeline::validation_report::ValidationReport;
    pub use seaglass_types::pipeline::validation_report::ValidationReportBoundaryError;
    pub use seaglass_types::pipeline::validation_report::ValidationReportBoundaryOwner;
    pub use seaglass_types::pipeline::validation_report::ValidationReportIssueCounts;
    pub use seaglass_types::pipeline::validation_report::ValidationReportSummaryFacts;
}

pub mod validation_tags {
    pub use seaglass_ui_model::ValidationTagColorPolicy as TagColorConfig;
    pub use seaglass_ui_model::ValidationTagColorPolicyError;
}

// The former facade modules combined real pipeline layout/editor models with
// kernel vocabulary. Preserve their public paths using the respective owners.
pub mod editor_graph {
    pub use seaglass_kernel::editor::{
        Edge, EditorNode, GraphError, Port, PortDirection, PortId, PortSpec,
    };
    pub use seaglass_types::pipeline::editor_graph::EditorGraph;
}

pub mod position {
    pub use seaglass_kernel::editor::Position;
    pub use seaglass_types::pipeline::position::PositionCalculator;
}
pub use seaglass_kernel::pipeline::NodeRoleKind;
pub use seaglass_types::pipeline::editor_graph::EditorGraph;
pub use seaglass_types::pipeline::editor_viewport::EditorViewport;
pub use seaglass_types::pipeline::execution_capabilities::canonical_execution_capabilities;
pub use seaglass_types::pipeline::execution_capabilities::execution_capability_inventory;
pub use seaglass_types::pipeline::execution_capabilities::validate_execution_capability_inventory;
pub use seaglass_types::pipeline::execution_capabilities::ExecutionCapability;
pub use seaglass_types::pipeline::execution_capabilities::ExecutionCapabilityAuditError;
pub use seaglass_types::pipeline::execution_capabilities::ExecutionCapabilityStatus;
pub use seaglass_types::pipeline::execution_capabilities::ExecutionCapabilitySurface;
pub use seaglass_types::pipeline::execution_state::NodeExecutionState;
pub use seaglass_types::pipeline::fingerprint::ContentFingerprint;
pub use seaglass_types::pipeline::fingerprint::NodeFingerprint;
pub use seaglass_types::pipeline::fingerprint::PipelineIdentity;
pub use seaglass_types::pipeline::fingerprint::ValidationFingerprint;
pub use seaglass_types::pipeline::node::Node;
pub use seaglass_types::pipeline::node_lookup::available_input_source_options_from_nodes;
pub use seaglass_types::pipeline::node_lookup::available_input_sources_from_nodes;
pub use seaglass_types::pipeline::node_lookup::can_use_as_input_source_from_nodes;
pub use seaglass_types::pipeline::node_lookup::connection_candidate_from_input_source;
pub use seaglass_types::pipeline::node_lookup::display_name_to_source_id_from_nodes;
pub use seaglass_types::pipeline::node_lookup::execution_order_indices_from_nodes;
pub use seaglass_types::pipeline::node_lookup::input_source_candidates_from_nodes;
pub use seaglass_types::pipeline::node_lookup::resolve_input_source_name_from_nodes;
pub use seaglass_types::pipeline::node_lookup::resolve_input_source_option_from_nodes;
pub use seaglass_types::pipeline::node_lookup::source_selection_to_input_source_from_nodes;
pub use seaglass_types::pipeline::node_lookup::stable_source_value_from_input_source;
pub use seaglass_types::pipeline::node_lookup::stable_source_value_to_input_source_from_nodes;
pub use seaglass_types::pipeline::node_lookup::NodeConnectionCandidate;
pub use seaglass_types::pipeline::node_lookup::NodeConnectionRejectionReason;
pub use seaglass_types::pipeline::node_lookup::NodeLookupError;
pub use seaglass_types::pipeline::node_lookup::NodeSourceOption;
pub use seaglass_types::pipeline::node_role::node_role_diagnostic;
pub use seaglass_types::pipeline::node_role::node_role_diagnostics;
pub use seaglass_types::pipeline::node_role::node_role_facts;
pub use seaglass_types::pipeline::node_role::plan_role_connection;
pub use seaglass_types::pipeline::node_role::NodeRoleAuthority;
pub use seaglass_types::pipeline::node_role::NodeRoleDiagnostic;
pub use seaglass_types::pipeline::node_role::NodeRoleError;
pub use seaglass_types::pipeline::node_role::NodeRoleFacts;
pub use seaglass_types::pipeline::node_role::NodeRoleMetadata;
pub use seaglass_types::pipeline::node_role::NodeRoleOutputPolicy;
pub use seaglass_types::pipeline::node_role::NodeRolePlan;
pub use seaglass_types::pipeline::node_role::NodeRoleSchema;
pub use seaglass_types::pipeline::pipeline::Pipeline;
pub use seaglass_types::pipeline::pipeline_index::PipelineIndex;
pub use seaglass_types::pipeline::pipeline_state::PipelineState;
pub use seaglass_types::pipeline::refactor_session::CompatibilityNote;
pub use seaglass_types::pipeline::refactor_session::RefactorDiagnostic;
pub use seaglass_types::pipeline::refactor_session::RefactorDiagnosticSeverity;
pub use seaglass_types::pipeline::refactor_session::RefactorExecutionDisposition;
pub use seaglass_types::pipeline::refactor_session::RefactorOperation;
pub use seaglass_types::pipeline::refactor_session::RefactorReference;
pub use seaglass_types::pipeline::refactor_session::RefactorReferenceKind;
pub use seaglass_types::pipeline::refactor_session::RefactorReferenceMigration;
pub use seaglass_types::pipeline::refactor_session::RefactorScope;
pub use seaglass_types::pipeline::refactor_session::RefactorSessionKind;
pub use seaglass_types::pipeline::refactor_session::RefactorSessionRecord;
pub use seaglass_types::pipeline::refactor_session::RefactorSessionRecordError;
pub use seaglass_types::pipeline::refactor_session::UnresolvedRefactorReason;
pub use seaglass_types::pipeline::refactor_session::UnresolvedRefactorReference;
pub use seaglass_types::pipeline::refactor_session::REFACTOR_SESSION_SCHEMA_VERSION;
pub use seaglass_types::pipeline::remote_dependency_sync::HashAddressedDependencyFingerprint;
pub use seaglass_types::pipeline::remote_dependency_sync::HashAddressedRemoteDependency;
pub use seaglass_types::pipeline::remote_dependency_sync::RemoteDependencyAvailability;
pub use seaglass_types::pipeline::remote_dependency_sync::RemoteDependencyKind;
pub use seaglass_types::pipeline::remote_dependency_sync::RemoteDependencySyncError;
pub use seaglass_types::pipeline::remote_dependency_sync::RemoteDependencySyncPreconditions;
pub use seaglass_types::pipeline::remote_dependency_sync::REMOTE_DEPENDENCY_SYNC_SCHEMA_VERSION;
pub use seaglass_types::pipeline::schema_type_discovery::decode_schema_type_discovery_catalog_preserves;
pub use seaglass_types::pipeline::schema_type_discovery::encode_schema_type_discovery_catalog_preserves;
pub use seaglass_types::pipeline::schema_type_discovery::validate_schema_type_discovery_preserves_schema;
pub use seaglass_types::pipeline::schema_type_discovery::DiscoveryColumn;
pub use seaglass_types::pipeline::schema_type_discovery::DiscoverySchemaCompatibility;
pub use seaglass_types::pipeline::schema_type_discovery::DiscoveryTableSchema;
pub use seaglass_types::pipeline::schema_type_discovery::ProducedTableDiscoveryRecord;
pub use seaglass_types::pipeline::schema_type_discovery::SchemaTypeDiscoveryCatalog;
pub use seaglass_types::pipeline::schema_type_discovery::SchemaTypeDiscoveryError;
pub use seaglass_types::pipeline::schema_type_discovery::SchemaTypeDiscoveryPreservesError;
pub use seaglass_types::pipeline::schema_type_discovery::TranscriptExampleDiscoveryRecord;
pub use seaglass_types::pipeline::schema_type_discovery::TransformationDiscoveryRecord;
pub use seaglass_types::pipeline::schema_type_discovery::ValidationRuleDiscoveryRecord;
pub use seaglass_types::pipeline::schema_type_discovery::SCHEMA_TYPE_DISCOVERY_PRESERVES_KIND;
pub use seaglass_types::pipeline::schema_type_discovery::SCHEMA_TYPE_DISCOVERY_PRESERVES_SCHEMA;
pub use seaglass_types::pipeline::schema_type_discovery::SCHEMA_TYPE_DISCOVERY_PRESERVES_VERSION;
pub use seaglass_types::pipeline::schema_type_discovery::SCHEMA_TYPE_DISCOVERY_SCHEMA_VERSION;
pub use seaglass_types::pipeline::transformation::{OutputMode, Transformation};
pub use seaglass_types::pipeline::transformation_parallel_plan::plan_parallel_transform_groups;
pub use seaglass_types::pipeline::transformation_parallel_plan::ParallelSafety;
pub use seaglass_types::pipeline::transformation_parallel_plan::ParallelTransformDowngradeReason;
pub use seaglass_types::pipeline::transformation_parallel_plan::ParallelTransformGroup;
pub use seaglass_types::pipeline::transformation_parallel_plan::ParallelTransformGroupKind;
pub use seaglass_types::pipeline::transformation_parallel_plan::ParallelTransformOptions;
pub use seaglass_types::pipeline::transformation_parallel_plan::TransformParallelFacts;
pub use seaglass_types::pipeline::validation_error::ValidationErrorRecord;
pub use seaglass_types::pipeline::validation_item::Validation;
pub use seaglass_types::pipeline::validation_report::ValidationReport;
pub use seaglass_ui_model::ValidationTagColorPolicy as TagColorConfig;
