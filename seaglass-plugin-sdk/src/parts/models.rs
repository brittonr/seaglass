#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PluginInspectReport {
    pub provider: ProviderOperationProviderReport,
    pub abi_version: String,
    pub adapter: ProviderAdapterKind,
    pub product_kind: seaglass_registry_model::ProductKind,
    pub support_status: seaglass_registry_model::ProductSupportStatus,
    pub capabilities: Vec<CapabilityStatus>,
    pub operations: Vec<PluginInspectOperationReport>,
    pub source_endpoints: Vec<PluginInspectEndpointReport>,
    pub sink_endpoints: Vec<PluginInspectEndpointReport>,
    pub requested_capabilities: Vec<ProviderCapability>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ProviderOperationProviderReport {
    pub name: String,
    pub version: String,
    pub display_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginInspectOperationReport {
    pub name: String,
    pub capabilities: Vec<ProviderCapability>,
    pub deterministic: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginInspectEndpointReport {
    pub name: String,
    pub mode: seaglass_registry_model::EndpointMode,
    pub capabilities: Vec<ProviderCapability>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ConformanceLayerDiagnostics {
    pub layer: String,
    pub diagnostics: Vec<ConformanceDiagnostic>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LayeredConformanceReport {
    pub installable: bool,
    pub layers: Vec<ConformanceLayerDiagnostics>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PluginConformanceFixture {
    pub manifest: PluginManifest,
    pub validate_response: ValidateResponse,
    pub plan_response: PlanResponse,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginConformancePolicy {
    pub limits: AbiLimits,
    pub allowed_capabilities: Vec<ProviderCapability>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SdkAuthoringScaffold {
    pub template_version: String,
    pub provider_name: String,
    pub manifest: PluginManifest,
    pub fixture: PluginConformanceFixture,
    pub commands: Vec<String>,
    pub next_steps: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SdkDiagnosticExplanation {
    pub code: String,
    pub known: bool,
    pub layer: String,
    pub next_step: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SdkAbiSchemaInventory {
    pub template_version: String,
    pub abi_version: String,
    pub manifest_fields: Vec<String>,
    pub fixture_fields: Vec<String>,
    pub capability_names: Vec<String>,
    pub diagnostic_codes: Vec<String>,
    pub command_limits: SdkAuthoringCommandLimits,
    pub commands: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SdkAuthoringCommandLimits {
    pub max_name_bytes: u32,
    pub max_parameters: u32,
    pub max_plan_depth: u32,
    pub max_plan_steps: u32,
    pub max_payload_bytes: u64,
    pub max_rows: u64,
    pub max_endpoint_bytes: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SdkTemplateDriftReport {
    pub valid: bool,
    pub missing_tokens: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ConformanceDiagnostic {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginConformanceReport {
    pub installable: bool,
    pub diagnostics: Vec<ConformanceDiagnostic>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginOperatorStatusReport {
    pub provider: ProviderOperationProviderReport,
    pub abi_version: String,
    pub adapter: ProviderAdapterKind,
    pub product_kind: seaglass_registry_model::ProductKind,
    pub support_status: seaglass_registry_model::ProductSupportStatus,
    pub manifest_state: OperatorState,
    pub lockfile_state: OperatorState,
    pub policy: OperatorPolicyStatus,
    pub capability_groups: Vec<OperatorCapabilityGroup>,
    pub operations: Vec<PluginInspectOperationReport>,
    pub source_endpoints: Vec<PluginInspectEndpointReport>,
    pub sink_endpoints: Vec<PluginInspectEndpointReport>,
    pub admission: OperatorState,
    pub last_receipt: OperatorReceiptSummary,
    pub diagnostics: Vec<OperatorStatusDiagnostic>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OperatorState {
    pub state: String,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OperatorPolicyStatus {
    pub fingerprint: String,
    pub allowed_capabilities: Vec<ProviderCapability>,
    pub denied_capabilities: Vec<ProviderCapability>,
    pub runtime_budget_identity: OperatorState,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OperatorCapabilityGroup {
    pub risk: CapabilityRisk,
    pub authority_bearing: bool,
    pub capabilities: Vec<ProviderCapability>,
    pub next_step: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OperatorReceiptSummary {
    pub state: String,
    pub provider: Option<String>,
    pub operation: Option<String>,
    pub mode: Option<ExecutionMode>,
    pub product_kind: Option<seaglass_registry_model::ProductKind>,
    pub status: Option<ExecutionReceiptStatus>,
    pub artifact_fingerprint: Option<String>,
    pub manifest_fingerprint: Option<String>,
    pub policy_fingerprint: Option<String>,
    pub runtime_budget_identity: Option<String>,
    pub adapter_fingerprint: Option<String>,
    pub endpoint_ref: Option<String>,
    pub cache_decision: Option<String>,
    pub cache_denial_reason: Option<CacheDenialReason>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct InstalledProviderIdentityStatus {
    pub name: String,
    pub version: Option<String>,
    pub display_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct InstalledPluginStatusInput {
    pub provider_name: String,
    pub provider_version: Option<String>,
    pub display_name: Option<String>,
    pub manifest: Option<PluginManifest>,
    pub lockfile_state: OperatorState,
    pub host_policy: Option<HostPluginPolicy>,
    pub adapter_state: OperatorState,
    pub admission: OperatorState,
    pub last_receipt: Option<ExecutionReceipt>,
    pub diagnostics: Vec<OperatorStatusDiagnostic>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct InstalledPluginStatusReport {
    pub provider: InstalledProviderIdentityStatus,
    pub abi_version: Option<String>,
    pub adapter: Option<ProviderAdapterKind>,
    pub product_kind: Option<seaglass_registry_model::ProductKind>,
    pub support_status: Option<seaglass_registry_model::ProductSupportStatus>,
    pub manifest_state: OperatorState,
    pub lockfile_state: OperatorState,
    pub policy_state: OperatorState,
    pub runtime_budget_identity: OperatorState,
    pub adapter_state: OperatorState,
    pub capability_groups: Vec<OperatorCapabilityGroup>,
    pub admission: OperatorState,
    pub last_receipt: OperatorReceiptSummary,
    pub cache_state: OperatorState,
    pub diagnostics: Vec<OperatorStatusDiagnostic>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OperatorStatusDiagnostic {
    pub code: String,
    pub message: String,
    pub next_step: String,
}
