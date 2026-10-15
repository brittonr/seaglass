#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Backend-neutral transformation registry behavior.
//!
//! This crate owns metadata-only registry mechanics: insertion, lookup,
//! deterministic inventory, and parameter presence validation. Backend-specific
//! execution traits and Polars expression builders live outside this crate.

pub use seaglass_registry_model::{
    append_idempotent_plugin_sink_declaration, create_overwrite_plugin_sink_declaration,
    dry_run_plugin_sink_declaration, evaluate_shared_sink_policy,
    idempotent_upsert_plugin_sink_declaration, operation_metadata_from_registry_metadata,
    sorted_transformation_metadata, sorted_transformation_metadata_by_category,
    transactional_plugin_sink_declaration, validate_capabilities, validate_data_plane_payload,
    validate_plugin_manifest, validate_transform_plan, AbiDataType, AbiDiagnostic, AbiError,
    AbiLimits, AbiValue, CacheDecision, CacheDenialReason, ComputationalComplexity,
    DataPlaneFormat, DataPlanePayload, DiagnosticSeverity, EndpointMetadata, EndpointMode, Example,
    ExecutionMode, ExecutionReceipt, ExecutionReceiptStatus, ExecutionTimeCategory, FieldSchema,
    MemoryHints, MemoryPressure, OperationMetadata, ParameterDef, ParameterType,
    ParameterValidation, PerformanceHints, PlanRequest, PlanResponse, PluginManifest,
    PluginSinkDeclaration, PluginSinkWriteMode, ProductKind, ProviderAdapterKind,
    ProviderCapability, ProviderMetadata, ProviderOperationId, RegistryColumnType,
    RegistryOutputMode, RunRequest, RunResponse, SharedSinkBoundsFacts, SharedSinkDenialClass,
    SharedSinkFormat, SharedSinkPolicyDecision, SharedSinkPolicyFacts, SharedSinkTargetFacts,
    SharedSinkTargetKind, SharedSinkWriteMode, SinkRequest, SinkResponse, SourceRequest,
    SourceResponse, TableSchema, TableSchemaRef, TransformPlan, TransformPlanOp, TransformPlanStep,
    TransformationCategory, TransformationMetadata, UiHint, ValidateRequest, ValidateResponse,
    ValidationRule, PLUGIN_ABI_VERSION,
};

/// Connector-neutral provider registry owner.
pub mod core;
pub use core::provider_registry::AbiProviderRegistry;

include!("parts/model.rs");
include!("parts/contracts.rs");
include!("parts/parameters.rs");
include!("parts/endpoint.rs");
include!("parts/registry.rs");
