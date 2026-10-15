/// Semantic version of the provider ABI model emitted by this crate.
pub const PLUGIN_ABI_VERSION: &str = "seaglass.plugin-abi.v1";
pub const PLUGIN_ABI_VERSION_MAJOR: u32 = 1;
pub const PLUGIN_ABI_VERSION_PREFIX: &str = "seaglass.plugin-abi.v";
pub const DEPRECATED_PLUGIN_ABI_VERSION: &str = "seaglass.plugin-abi.v0.9";
pub const REMOVED_PLUGIN_ABI_VERSION: &str = "seaglass.plugin-abi.v0";
pub const ABI_DEPRECATION_REMOVAL_MILESTONE: &str = "before-public-plugin-runtime";

/// Stable ABI support state vocabulary shared by conformance, docs, and status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AbiVersionSupportState {
    Current,
    Compatible,
    Deprecated,
    Removed,
    DowngradeRejected,
    FutureUnknown,
    Malformed,
}

/// One stable diagnostic emitted by ABI version policy evaluation.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AbiVersionDiagnostic {
    pub code: String,
    pub message: String,
    pub next_step: String,
}

/// Result of evaluating a declared plugin ABI version against host policy.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AbiVersionDecision {
    pub declared_version: String,
    pub state: AbiVersionSupportState,
    pub accepted: bool,
    pub diagnostics: Vec<AbiVersionDiagnostic>,
}

/// Host-supported ABI compatibility window.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AbiVersionPolicy {
    pub current: String,
    pub compatible: Vec<String>,
    pub deprecated: Vec<AbiDeprecatedVersion>,
    pub removed: Vec<String>,
}

/// Deprecated ABI metadata with an explicit removal milestone.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AbiDeprecatedVersion {
    pub version: String,
    pub removal_milestone: String,
}

impl Default for AbiVersionPolicy {
    fn default() -> Self {
        Self {
            current: PLUGIN_ABI_VERSION.to_string(),
            compatible: Vec::new(),
            deprecated: vec![AbiDeprecatedVersion {
                version: DEPRECATED_PLUGIN_ABI_VERSION.to_string(),
                removal_milestone: ABI_DEPRECATION_REMOVAL_MILESTONE.to_string(),
            }],
            removed: vec![REMOVED_PLUGIN_ABI_VERSION.to_string()],
        }
    }
}

pub fn default_abi_version_policy() -> AbiVersionPolicy {
    AbiVersionPolicy::default()
}

pub fn evaluate_abi_version(
    declared_version: &str,
    policy: &AbiVersionPolicy,
) -> AbiVersionDecision {
    let declared = declared_version.trim();
    if declared.is_empty() {
        return abi_version_rejected(declared, AbiVersionSupportState::Malformed);
    }
    if declared == policy.current {
        return AbiVersionDecision {
            declared_version: declared.to_string(),
            state: AbiVersionSupportState::Current,
            accepted: true,
            diagnostics: Vec::new(),
        };
    }
    if policy.compatible.iter().any(|version| version == declared) {
        return abi_version_accepted_with_diagnostic(
            declared,
            AbiVersionSupportState::Compatible,
            "abi_version_compatible",
            "ABI version is accepted by the host compatibility window",
            "run deterministic migration helpers before publishing upgraded artifacts",
        );
    }
    if let Some(deprecated) = policy
        .deprecated
        .iter()
        .find(|deprecated| deprecated.version == declared)
    {
        let message = format!(
            "ABI version is deprecated and will be removed at {}",
            deprecated.removal_milestone
        );
        return abi_version_accepted_with_diagnostic(
            declared,
            AbiVersionSupportState::Deprecated,
            "abi_version_deprecated",
            &message,
            "migrate the provider manifest to the current ABI version",
        );
    }
    if policy.removed.iter().any(|version| version == declared) {
        return abi_version_rejected(declared, AbiVersionSupportState::Removed);
    }

    match parse_abi_version_major(declared) {
        Some(major) if major < PLUGIN_ABI_VERSION_MAJOR => {
            abi_version_rejected(declared, AbiVersionSupportState::DowngradeRejected)
        }
        Some(major) if major > PLUGIN_ABI_VERSION_MAJOR => {
            abi_version_rejected(declared, AbiVersionSupportState::FutureUnknown)
        }
        Some(_) => abi_version_rejected(declared, AbiVersionSupportState::Malformed),
        None => abi_version_rejected(declared, AbiVersionSupportState::Malformed),
    }
}

fn abi_version_accepted_with_diagnostic(
    declared_version: &str,
    state: AbiVersionSupportState,
    code: &str,
    message: &str,
    next_step: &str,
) -> AbiVersionDecision {
    AbiVersionDecision {
        declared_version: declared_version.to_string(),
        state,
        accepted: true,
        diagnostics: vec![AbiVersionDiagnostic {
            code: code.to_string(),
            message: message.to_string(),
            next_step: next_step.to_string(),
        }],
    }
}

fn abi_version_rejected(
    declared_version: &str,
    state: AbiVersionSupportState,
) -> AbiVersionDecision {
    let (code, message, next_step) = abi_version_rejection_text(state);
    AbiVersionDecision {
        declared_version: declared_version.to_string(),
        state,
        accepted: false,
        diagnostics: vec![AbiVersionDiagnostic {
            code: code.to_string(),
            message: message.to_string(),
            next_step: next_step.to_string(),
        }],
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new ABI support states must fail compilation until stable rejection guidance is defined"
    )
)]
fn abi_version_rejection_text(
    state: AbiVersionSupportState,
) -> (&'static str, &'static str, &'static str) {
    match state {
        AbiVersionSupportState::Removed => (
            "abi_version_removed",
            "ABI version has been removed from the host compatibility window",
            "upgrade the provider manifest to the current ABI version",
        ),
        AbiVersionSupportState::DowngradeRejected => (
            "abi_version_downgrade_rejected",
            "ABI version is older than the host compatibility window",
            "run a supported migration helper before admission",
        ),
        AbiVersionSupportState::FutureUnknown => (
            "abi_version_future_unknown",
            "ABI version is newer than this host understands",
            "upgrade Seaglass or use a provider built for the current ABI",
        ),
        AbiVersionSupportState::Malformed => (
            "abi_version_malformed",
            "ABI version does not match the canonical seaglass.plugin-abi.vN shape",
            "fix the manifest ABI version field",
        ),
        AbiVersionSupportState::Current
        | AbiVersionSupportState::Compatible
        | AbiVersionSupportState::Deprecated => (
            "abi_version_unexpected_state",
            "ABI version reached an unexpected rejection state",
            "report the ABI policy mismatch",
        ),
    }
}

fn parse_abi_version_major(version: &str) -> Option<u32> {
    let suffix = version.strip_prefix(PLUGIN_ABI_VERSION_PREFIX)?;
    suffix.parse::<u32>().ok()
}

/// Stable provider identifier.
pub type ProviderName = String;

/// Stable operation identifier scoped by a provider.
pub type OperationName = String;

/// Canonical provider-qualified operation identity.
#[derive(
    Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct ProviderOperationId {
    pub provider: ProviderName,
    pub operation: OperationName,
}

impl ProviderOperationId {
    pub fn new(provider: &str, operation: &str) -> Self {
        Self {
            provider: provider.to_string(),
            operation: operation.to_string(),
        }
    }

    pub fn canonical_name(&self) -> String {
        format!("{}/{}", self.provider, self.operation)
    }
}

impl std::fmt::Display for ProviderOperationId {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.canonical_name())
    }
}

/// Stable schema field identifier.
pub type FieldName = String;

/// UTF-8 JSON-ish parameter map used by validation and planning requests.
pub type AbiParameterMap = std::collections::BTreeMap<String, AbiValue>;

/// Backend-neutral scalar/list/object value vocabulary for ABI payloads.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum AbiValue {
    Null,
    Bool(bool),
    I64(i64),
    F64(f64),
    String(String),
    Array(Vec<AbiValue>),
    Object(std::collections::BTreeMap<String, AbiValue>),
}
