/// Host-owned data-plane artifact reference or bounded inline payload.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DataPlanePayload {
    pub format: DataPlaneFormat,
    pub bytes: Option<Vec<u8>>,
    pub artifact_ref: Option<String>,
    pub row_count: Option<u64>,
    pub byte_count: u64,
    pub schema_hash: String,
    pub data_hash: String,
}

/// Supported data-plane formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataPlaneFormat {
    ArrowIpc,
    Parquet,
}

/// Shared host-enforced ABI limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AbiLimits {
    pub max_name_bytes: u32,
    pub max_parameters: u32,
    pub max_plan_depth: u32,
    pub max_plan_steps: u32,
    pub max_payload_bytes: u64,
    pub max_rows: u64,
    pub max_endpoint_bytes: u32,
}

/// Stable normalized error produced at the ABI boundary.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AbiError {
    pub code: AbiErrorCode,
    pub message: String,
    pub provider: Option<ProviderName>,
    pub operation: Option<OperationName>,
}

/// ABI error categories.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AbiErrorCode {
    InvalidManifest,
    InvalidParameters,
    InvalidSchema,
    CapabilityDenied,
    LimitExceeded,
    UnsupportedOperation,
    ProviderFailed,
    OutputValidationFailed,
}

/// Validation/planning diagnostic.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AbiDiagnostic {
    pub severity: DiagnosticSeverity,
    pub code: String,
    pub message: String,
    pub path: Option<String>,
}

/// Diagnostic severity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

/// Receipt emitted by host-owned execution or a bounded materialized provider.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ExecutionReceipt {
    pub provider: ProviderName,
    pub provider_version: String,
    pub abi_version: String,
    pub operation: OperationName,
    pub mode: ExecutionMode,
    pub product_kind: Option<ProductKind>,
    pub artifact_fingerprint: Option<String>,
    pub manifest_fingerprint: Option<String>,
    pub policy_fingerprint: Option<String>,
    pub runtime_budget_identity: Option<String>,
    pub adapter_fingerprint: Option<String>,
    pub params_hash: String,
    pub input_schema_hash: Option<String>,
    pub input_data_hash: Option<String>,
    pub plan_hash: Option<String>,
    pub runner_hash: Option<String>,
    pub output_schema_hash: Option<String>,
    pub output_data_hash: Option<String>,
    pub capabilities_used: Vec<ProviderCapability>,
    pub cache_decision: CacheDecision,
    pub cache_denial_reason: Option<CacheDenialReason>,
    pub endpoint_ref: Option<String>,
    pub credential_ref_hash: Option<String>,
    pub idempotency_key: Option<String>,
    pub transaction_ref: Option<String>,
    #[serde(default)]
    pub status: ExecutionReceiptStatus,
    #[serde(default = "empty_abi_diagnostics")]
    pub diagnostics: Vec<AbiDiagnostic>,
}

fn empty_abi_diagnostics() -> Vec<AbiDiagnostic> {
    Vec::new()
}

/// Which ABI path produced a receipt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionMode {
    PlanLowered,
    MaterializedRun,
    SourceRead,
    SinkWrite,
}

/// Cache decision recorded in execution receipts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CacheDecision {
    NotEligible,
    Miss,
    Hit,
    Stored,
    Bypassed,
}

/// Receipt status recorded without embedding raw provider payloads.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionReceiptStatus {
    Planned,
    #[default]
    Succeeded,
    Failed,
    Denied,
}

/// Stable reason a provider call is not eligible for cache reuse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CacheDenialReason {
    MissingCacheSafeCapability,
    AuthorityBearingCapabilityRequiresExplicitPolicy,
    CacheMutationRequiresExplicitPolicy,
}

/// Pure cache-eligibility result used by host shells before cache lookup/write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CacheEligibility {
    pub decision: CacheDecision,
    pub denial_reason: Option<CacheDenialReason>,
}

impl CacheEligibility {
    pub const fn eligible_miss() -> Self {
        Self {
            decision: CacheDecision::Miss,
            denial_reason: None,
        }
    }

    pub const fn denied(reason: CacheDenialReason) -> Self {
        Self {
            decision: CacheDecision::NotEligible,
            denial_reason: Some(reason),
        }
    }
}

/// Fail-closed cache eligibility for provider capabilities.
pub fn evaluate_cache_eligibility(
    capabilities: &[ProviderCapability],
    explicitly_cache_safe: bool,
) -> CacheEligibility {
    if capabilities.is_empty() {
        return CacheEligibility::denied(CacheDenialReason::MissingCacheSafeCapability);
    }
    if capabilities
        .iter()
        .all(|capability| *capability == ProviderCapability::PureTransformPlan)
    {
        return CacheEligibility::eligible_miss();
    }
    if explicitly_cache_safe {
        return CacheEligibility::eligible_miss();
    }
    if capabilities.iter().any(is_cache_mutating_capability) {
        return CacheEligibility::denied(CacheDenialReason::CacheMutationRequiresExplicitPolicy);
    }
    CacheEligibility::denied(CacheDenialReason::AuthorityBearingCapabilityRequiresExplicitPolicy)
}

fn is_cache_mutating_capability(capability: &ProviderCapability) -> bool {
    matches!(capability, ProviderCapability::CacheWrite)
}
