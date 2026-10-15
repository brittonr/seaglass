/// Built-in plugin policy profile names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PluginPolicyProfileName {
    CustomDenyAll,
    LocalOnly,
    CiSafe,
    ProductionReadonly,
    ProductionSource,
    ProductionSink,
}

/// Checked runtime policy profile artifact generated from typed Nickel source.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginPolicyProfile {
    pub name: PluginPolicyProfileName,
    pub display_name: String,
    pub allowed_product_kinds: Vec<ProductKind>,
    pub allowed_capabilities: Vec<ProviderCapability>,
    pub runtime_budgets: PluginRuntimeBudgets,
    pub cache_read: bool,
    pub cache_write: bool,
    pub require_trust: bool,
    pub require_provenance: bool,
}

/// Profile validation/admission diagnostic.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginPolicyProfileDiagnostic {
    pub code: String,
    pub message: String,
    pub next_step: String,
}

/// Profile validation result.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginPolicyProfileValidation {
    pub accepted: bool,
    pub diagnostics: Vec<PluginPolicyProfileDiagnostic>,
}

/// Profile admission report for status, receipts, lockfiles, and conformance.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginPolicyProfileReport {
    pub name: PluginPolicyProfileName,
    pub fingerprint: String,
    pub display_name: String,
}

/// Return checked built-in profile artifacts consumed by runtime Rust code.
pub fn builtin_plugin_policy_profiles() -> Vec<PluginPolicyProfile> {
    vec![
        policy_profile(
            PluginPolicyProfileName::CustomDenyAll,
            "custom deny all",
            Vec::new(),
            Vec::new(),
            false,
            false,
            true,
            true,
        ),
        policy_profile(
            PluginPolicyProfileName::LocalOnly,
            "local only",
            vec![ProductKind::DeclarativeTransformPlanProvider],
            vec![ProviderCapability::PureTransformPlan],
            false,
            false,
            true,
            false,
        ),
        policy_profile(
            PluginPolicyProfileName::CiSafe,
            "CI safe",
            vec![ProductKind::DeclarativeTransformPlanProvider],
            vec![ProviderCapability::PureTransformPlan],
            false,
            false,
            true,
            true,
        ),
        policy_profile(
            PluginPolicyProfileName::ProductionReadonly,
            "production readonly",
            vec![
                ProductKind::DeclarativeTransformPlanProvider,
                ProductKind::SourceProvider,
            ],
            vec![
                ProviderCapability::PureTransformPlan,
                ProviderCapability::SourceRead,
            ],
            true,
            false,
            true,
            true,
        ),
        policy_profile(
            PluginPolicyProfileName::ProductionSource,
            "production source",
            vec![
                ProductKind::DeclarativeTransformPlanProvider,
                ProductKind::SourceProvider,
            ],
            vec![
                ProviderCapability::PureTransformPlan,
                ProviderCapability::SourceRead,
                ProviderCapability::CredentialRef,
            ],
            true,
            false,
            true,
            true,
        ),
        policy_profile(
            PluginPolicyProfileName::ProductionSink,
            "production sink",
            vec![
                ProductKind::DeclarativeTransformPlanProvider,
                ProductKind::SinkProvider,
            ],
            vec![
                ProviderCapability::PureTransformPlan,
                ProviderCapability::SinkWrite,
                ProviderCapability::CredentialRef,
                ProviderCapability::TransactionalWrite,
            ],
            true,
            true,
            true,
            true,
        ),
    ]
}

/// Validate one checked runtime profile artifact.
pub fn validate_plugin_policy_profile(
    profile: &PluginPolicyProfile,
) -> PluginPolicyProfileValidation {
    let mut diagnostics = Vec::new();
    if profile.display_name.trim().is_empty() {
        diagnostics.push(profile_diagnostic(
            "plugin_policy_profile_missing_name",
            "plugin policy profile display name is missing",
            "set a stable display name before generating runtime artifacts",
        ));
    }
    if !profile.require_trust {
        diagnostics.push(profile_diagnostic(
            "plugin_policy_profile_trust_required",
            "plugin policy profile must require trust evidence",
            "set require_trust to true for all runtime profiles",
        ));
    }
    if validate_runtime_budgets(profile.runtime_budgets).is_err() {
        diagnostics.push(profile_diagnostic(
            "plugin_policy_profile_budget_invalid",
            "plugin policy profile runtime budgets are invalid",
            "generate nonzero timeout, fuel, memory, and output budgets",
        ));
    }
    if profile
        .allowed_capabilities
        .contains(&ProviderCapability::Network)
    {
        diagnostics.push(profile_diagnostic(
            "plugin_policy_profile_network_denied",
            "built-in plugin policy profiles must not grant network by default",
            "use an explicit custom reviewed profile for network authority",
        ));
    }
    if profile
        .allowed_capabilities
        .contains(&ProviderCapability::FilesystemWrite)
    {
        diagnostics.push(profile_diagnostic(
            "plugin_policy_profile_filesystem_write_denied",
            "built-in plugin policy profiles must not grant filesystem write by default",
            "use sink-specific reviewed authority instead of ambient filesystem write",
        ));
    }
    PluginPolicyProfileValidation {
        accepted: diagnostics.is_empty(),
        diagnostics,
    }
}

/// Admit a product/capability request through the selected profile.
pub fn admit_plugin_policy_profile_request(
    profile: &PluginPolicyProfile,
    product_kind: ProductKind,
    requested_capabilities: &[ProviderCapability],
) -> PluginPolicyProfileValidation {
    let validation = validate_plugin_policy_profile(profile);
    if !validation.accepted {
        return validation;
    }
    let mut diagnostics = Vec::new();
    if !profile.allowed_product_kinds.contains(&product_kind) {
        diagnostics.push(profile_diagnostic(
            "plugin_policy_profile_product_denied",
            "plugin policy profile denies the requested product kind",
            "select a profile that explicitly allows the product kind",
        ));
    }
    for capability in requested_capabilities {
        if !profile.allowed_capabilities.contains(capability) {
            diagnostics.push(profile_diagnostic(
                "plugin_policy_profile_capability_denied",
                "plugin policy profile denies a requested capability",
                "select a more specific profile or remove the requested capability",
            ));
        }
    }
    PluginPolicyProfileValidation {
        accepted: diagnostics.is_empty(),
        diagnostics,
    }
}

/// Compute the deterministic BLAKE3 profile fingerprint used in status and receipts.
pub fn plugin_policy_profile_fingerprint(profile: &PluginPolicyProfile) -> String {
    match serde_json::to_vec(profile) {
        Ok(bytes) => format!("plugin-policy-profile:{}", blake3::hash(&bytes).to_hex()),
        Err(error) => format!(
            "plugin-policy-profile-serialization-error:{}",
            blake3::hash(error.to_string().as_bytes()).to_hex()
        ),
    }
}

/// Build selected profile reporting fields for status, receipts, and conformance.
pub fn plugin_policy_profile_report(profile: &PluginPolicyProfile) -> PluginPolicyProfileReport {
    PluginPolicyProfileReport {
        name: profile.name,
        fingerprint: plugin_policy_profile_fingerprint(profile),
        display_name: profile.display_name.clone(),
    }
}

fn policy_profile(
    name: PluginPolicyProfileName,
    display_name: &str,
    allowed_product_kinds: Vec<ProductKind>,
    allowed_capabilities: Vec<ProviderCapability>,
    cache_read: bool,
    cache_write: bool,
    require_trust: bool,
    require_provenance: bool,
) -> PluginPolicyProfile {
    PluginPolicyProfile {
        name,
        display_name: display_name.to_string(),
        allowed_product_kinds,
        allowed_capabilities,
        runtime_budgets: PluginRuntimeBudgets {
            timeout_ms: Some(PLUGIN_POLICY_PROFILE_TIMEOUT_MS),
            fuel_units: Some(PLUGIN_POLICY_PROFILE_FUEL_UNITS),
            memory_bytes: Some(PLUGIN_POLICY_PROFILE_MEMORY_BYTES),
            output_bytes: Some(PLUGIN_POLICY_PROFILE_OUTPUT_BYTES),
        },
        cache_read,
        cache_write,
        require_trust,
        require_provenance,
    }
}

const PLUGIN_POLICY_PROFILE_TIMEOUT_MS: u32 = 30_000;
const PLUGIN_POLICY_PROFILE_FUEL_UNITS: u64 = 1_000_000;
const PLUGIN_POLICY_PROFILE_MEMORY_BYTES: u64 = 134_217_728;
const PLUGIN_POLICY_PROFILE_OUTPUT_BYTES: u64 = 16_777_216;

fn profile_diagnostic(code: &str, message: &str, next_step: &str) -> PluginPolicyProfileDiagnostic {
    PluginPolicyProfileDiagnostic {
        code: code.to_string(),
        message: message.to_string(),
        next_step: next_step.to_string(),
    }
}
