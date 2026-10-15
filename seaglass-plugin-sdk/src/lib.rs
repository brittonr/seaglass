#![cfg_attr(dylint, feature(register_tool), register_tool(tigerstyle))]

//! Author-facing helpers derived from the canonical Seaglass plugin ABI model.

pub use seaglass_registry_model::{
    append_idempotent_plugin_sink_declaration, capability_risk, capability_status,
    classify_extension_surface, create_overwrite_plugin_sink_declaration,
    default_abi_version_policy, dry_run_plugin_sink_declaration, evaluate_abi_version,
    evaluate_cache_eligibility, idempotent_upsert_plugin_sink_declaration,
    migrate_manifest_abi_version, redact_plugin_status_value, runtime_budget_policy_identity,
    summarize_plugin_status, transactional_plugin_sink_declaration,
    validate_and_lower_declarative_plan, validate_and_lower_declarative_plan_with_schema,
    validate_capabilities, validate_plugin_manifest, validate_runtime_budgets,
    validate_transform_plan, AbiDataType, AbiDiagnostic, AbiError, AbiErrorCode, AbiLimits,
    AbiValue, AbiVersionDecision, AbiVersionDiagnostic, AbiVersionSupportState, CacheDecision,
    CacheDenialReason, CacheEligibility, CapabilityRisk, CapabilityStatus,
    DeclarativePluginRuntimePolicy, DiagnosticSeverity, EndpointMetadata, ExecutionMode,
    ExecutionReceipt, ExecutionReceiptStatus, FieldName, FieldSchema, HostLoweredTransformPlanOp,
    HostPluginPolicy, OperationMetadata, ParameterField, ParameterSchema, ParameterValueType,
    PlanExpression, PlanResponse, PluginManifest, PluginRuntimeBudgets, PluginSinkDeclaration,
    PluginSinkWriteMode, PluginStatusSummary, ProviderAdapterKind, ProviderCapability,
    ProviderMetadata, ProviderOperationId, TableSchema, TableSchemaRef, TransformPlan,
    TransformPlanOp, TransformPlanOpKind, TransformPlanStep, ValidateResponse,
    DEPRECATED_PLUGIN_ABI_VERSION, PLUGIN_ABI_VERSION, REMOVED_PLUGIN_ABI_VERSION,
};

const DEFAULT_MAX_NAME_BYTES: u32 = 128;
const DEFAULT_MAX_PARAMETERS: u32 = 32;
const DEFAULT_MAX_PLAN_DEPTH: u32 = 16;
const DEFAULT_MAX_PLAN_STEPS: u32 = 256;
const DEFAULT_MAX_PAYLOAD_BYTES: u64 = 1_048_576;
const DEFAULT_MAX_ROWS: u64 = 10_000;
const DEFAULT_MAX_ENDPOINT_BYTES: u32 = 512;
const POLICY_FINGERPRINT_PREFIX: &str = "plugin-status-policy:blake3:";
const STATUS_PRESENT: &str = "present";
const STATUS_NOT_PROVIDED: &str = "not_provided";
const STATUS_ACCEPTED: &str = "accepted";
const STATUS_REJECTED: &str = "rejected";
const STATUS_UNAVAILABLE: &str = "unavailable";
const STATUS_NOT_CONFIGURED: &str = "not_configured";
const STATUS_STALE: &str = "stale";
const STATUS_TEXT_HEADER: &str = "Plugin status";
const INSTALLED_STATUS_TEXT_HEADER: &str = "Installed plugin status";
const SDK_AUTHORING_TEMPLATE_VERSION: &str = "seaglass.plugin-sdk.template.v1";
const SDK_AUTHORING_DEFAULT_OPERATION: &str = "add_literal_column";
const SDK_AUTHORING_DEFAULT_PROVIDER_VERSION: &str = "0.1.0";
const SDK_AUTHORING_DEFAULT_INPUT_FIELD: &str = "input_value";
const SDK_AUTHORING_DEFAULT_OUTPUT_FIELD: &str = "sdk_generated";
const SDK_AUTHORING_DEFAULT_LITERAL: &str = "created-by-sdk";
const SDK_AUTHORING_DEFAULT_STEP_ID: &str = "sdk-step-add-literal";
const SDK_AUTHORING_REQUIRED_COMMANDS: [&str; 6] = [
    "init",
    "fixture",
    "validate",
    "conformance",
    "status",
    "explain",
];
const SDK_AUTHORING_FIXTURE_FIELDS: [&str; 3] = ["manifest", "validate_response", "plan_response"];
const SDK_AUTHORING_MANIFEST_FIELDS: [&str; 5] = [
    "abi_version",
    "provider",
    "operations",
    "source_endpoints",
    "sink_endpoints",
];
const SDK_AUTHORING_DIAGNOSTIC_CODES: [&str; 15] = [
    "abi_version_compatible",
    "abi_version_deprecated",
    "abi_version_removed",
    "abi_version_downgrade_rejected",
    "abi_version_future_unknown",
    "abi_version_malformed",
    "invalid_manifest",
    "denied_manifest_capability",
    "denied_validate_capability",
    "invalid_validate_response",
    "validate_response_error",
    "invalid_plan_bounds",
    "invalid_plan_policy",
    "missing_plan_response",
    "plan_response_error",
];

pub const SDK_ABI_VERSION: &str = PLUGIN_ABI_VERSION;

include!("parts/builders.rs");
include!("parts/models.rs");
include!("parts/plans.rs");
include!("parts/authoring.rs");
include!("parts/status.rs");
include!("parts/installed.rs");
include!("parts/operator.rs");
include!("parts/conformance.rs");
include!("parts/validation.rs");

#[cfg(test)]
mod tests {
    include!("parts/tests/core.rs");
    include!("parts/tests/status.rs");
}
