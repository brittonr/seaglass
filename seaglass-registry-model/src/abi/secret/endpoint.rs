const SECRET_REDACTION_HASH_PREFIX_CHARS: usize = 16;
const SECRET_HANDLE_MAX_CHARS: usize = 128;

/// Sensitive value class recognized by plugin-facing redaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginSensitiveValueClass {
    Safe,
    Secret,
    Credential,
    Token,
    Header,
    Url,
    DatabaseUrl,
    ObjectStorePath,
    Endpoint,
    Payload,
}

/// Secret handle scope metadata.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginSecretHandle {
    pub id: String,
    pub scope: String,
    pub purpose: String,
}

/// Endpoint identity split into redacted stable identity plus safe display.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginEndpointIdentity {
    pub redacted_identity: String,
    pub safe_display: String,
    pub value_class: PluginSensitiveValueClass,
}

/// Validation diagnostic for secret/endpoint handling.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginSecretDiagnostic {
    pub code: String,
    pub message: String,
    pub next_step: String,
}

/// Admission facts required before a shell resolves a secret handle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginSecretResolutionAdmission {
    pub trust_admitted: bool,
    pub policy_admitted: bool,
    pub credential_capability_admitted: bool,
    pub budget_admitted: bool,
}

/// Pure validation decision for secret resolution sequencing.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginSecretResolutionDecision {
    pub admitted: bool,
    pub diagnostics: Vec<PluginSecretDiagnostic>,
}

/// Plugin-facing rendered surface class.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginRenderedSurfaceKind {
    Status,
    Diagnostic,
    Receipt,
    Log,
    CacheIdentity,
    UiState,
}

/// One rendered field after shared redaction.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginRenderedSurfaceField {
    pub key: String,
    pub value: String,
    pub value_class: PluginSensitiveValueClass,
}

/// Rendered plugin-facing surface with redacted values.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginRenderedSurface {
    pub kind: PluginRenderedSurfaceKind,
    pub fields: Vec<PluginRenderedSurfaceField>,
}

/// Validate that an ABI request uses a handle, not a raw secret value.
pub fn validate_plugin_secret_handle(
    handle: &PluginSecretHandle,
) -> Result<(), PluginSecretDiagnostic> {
    if handle.id.trim().is_empty() || handle.id.len() > SECRET_HANDLE_MAX_CHARS {
        return Err(secret_diagnostic(
            "plugin_secret_handle_malformed",
            "plugin secret handle id is missing or too large",
            "pass a stable handle id instead of a raw secret value",
        ));
    }
    if classify_plugin_sensitive_value(&handle.id) != PluginSensitiveValueClass::Safe {
        return Err(secret_diagnostic(
            "plugin_secret_handle_contains_secret",
            "plugin secret handle id is secret-shaped",
            "store raw credentials in the shell-owned secret manager and pass only handles",
        ));
    }
    if handle.scope.trim().is_empty() || handle.purpose.trim().is_empty() {
        return Err(secret_diagnostic(
            "plugin_secret_handle_scope_missing",
            "plugin secret handle scope or purpose is missing",
            "attach scope metadata before runtime admission",
        ));
    }
    Ok(())
}

/// Build an endpoint identity without exposing the raw endpoint reference.
pub fn plugin_endpoint_identity(
    raw_reference: &str,
    safe_label: Option<&str>,
) -> PluginEndpointIdentity {
    let value_class = classify_plugin_sensitive_value(raw_reference);
    let safe_display = safe_label
        .filter(|label| classify_plugin_sensitive_value(label) == PluginSensitiveValueClass::Safe)
        .map(str::to_string)
        .unwrap_or_else(|| redact_plugin_sensitive_value(raw_reference).value);
    PluginEndpointIdentity {
        redacted_identity: redact_plugin_sensitive_value(raw_reference).value,
        safe_display,
        value_class,
    }
}

/// Classify one plugin-facing value for redaction.
pub fn classify_plugin_sensitive_value(value: &str) -> PluginSensitiveValueClass {
    let lower = value.to_ascii_lowercase();
    if lower.contains("payload") || value.contains('{') || value.contains('}') {
        return PluginSensitiveValueClass::Payload;
    }
    if lower.contains("authorization") || lower.contains("bearer") || lower.contains("header:") {
        return PluginSensitiveValueClass::Header;
    }
    if is_database_reference(&lower) {
        return PluginSensitiveValueClass::DatabaseUrl;
    }
    if lower.starts_with("s3://") || lower.starts_with("gs://") || lower.starts_with("az://") {
        return PluginSensitiveValueClass::ObjectStorePath;
    }
    if lower.contains("://") || lower.contains("endpoint") {
        return PluginSensitiveValueClass::Endpoint;
    }
    if lower.contains("credential") || lower.contains("password") || lower.contains("passwd") {
        return PluginSensitiveValueClass::Credential;
    }
    if lower.contains("token") || lower.contains("api_key") || lower.contains("apikey") {
        return PluginSensitiveValueClass::Token;
    }
    if lower.contains("secret") {
        return PluginSensitiveValueClass::Secret;
    }
    PluginSensitiveValueClass::Safe
}

fn is_database_reference(lower: &str) -> bool {
    if lower.contains("database_url") {
        return true;
    }
    if lower.starts_with("postgres://") {
        return true;
    }
    if lower.starts_with("postgresql://") {
        return true;
    }
    if lower.starts_with("mysql://") {
        return true;
    }
    lower.starts_with("duckdb://")
}

/// Redact a sensitive value with a deterministic BLAKE3-backed handle.
pub fn redact_plugin_sensitive_value(value: &str) -> PluginRenderedSurfaceField {
    let value_class = classify_plugin_sensitive_value(value);
    let rendered = if value_class == PluginSensitiveValueClass::Safe {
        value.to_string()
    } else {
        format!(
            "redacted:{:?}:{}",
            value_class,
            secret_redaction_hash_prefix(value)
        )
        .to_ascii_lowercase()
    };
    PluginRenderedSurfaceField {
        key: "value".to_string(),
        value: rendered.clone(),
        value_class,
    }
}

/// Validate that shells only resolve handles after every admission layer succeeds.
pub fn validate_plugin_secret_resolution(
    handle: &PluginSecretHandle,
    admission: PluginSecretResolutionAdmission,
) -> PluginSecretResolutionDecision {
    if let Err(diagnostic) = validate_plugin_secret_handle(handle) {
        return PluginSecretResolutionDecision {
            admitted: false,
            diagnostics: vec![diagnostic],
        };
    }
    if !admission.trust_admitted {
        return secret_resolution_denied("plugin_secret_resolution_trust_required");
    }
    if !admission.policy_admitted {
        return secret_resolution_denied("plugin_secret_resolution_policy_required");
    }
    if !admission.credential_capability_admitted {
        return secret_resolution_denied("plugin_secret_resolution_capability_required");
    }
    if !admission.budget_admitted {
        return secret_resolution_denied("plugin_secret_resolution_budget_required");
    }
    PluginSecretResolutionDecision {
        admitted: true,
        diagnostics: Vec::new(),
    }
}

/// Render a plugin-facing surface after classifying and redacting every value.
pub fn render_plugin_surface(
    kind: PluginRenderedSurfaceKind,
    fields: &[(&str, &str)],
) -> PluginRenderedSurface {
    PluginRenderedSurface {
        kind,
        fields: fields
            .iter()
            .map(|(key, value)| {
                let redacted = redact_plugin_sensitive_value(value);
                PluginRenderedSurfaceField {
                    key: redaction_safe_observability_label(key),
                    value: redacted.value,
                    value_class: redacted.value_class,
                }
            })
            .collect(),
    }
}

fn secret_resolution_denied(code: &str) -> PluginSecretResolutionDecision {
    PluginSecretResolutionDecision {
        admitted: false,
        diagnostics: vec![secret_resolution_diagnostic(code)],
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "secret denial guidance constructs owned diagnostic text through non-const APIs"
    )
)]
fn secret_resolution_diagnostic(code: &str) -> PluginSecretDiagnostic {
    match code {
        "plugin_secret_resolution_trust_required" => secret_diagnostic(
            code,
            "secret resolution requires admitted trust evidence",
            "complete trust admission before resolving secret handles",
        ),
        "plugin_secret_resolution_policy_required" => secret_diagnostic(
            code,
            "secret resolution requires policy admission",
            "approve policy before resolving secret handles",
        ),
        "plugin_secret_resolution_capability_required" => secret_diagnostic(
            code,
            "secret resolution requires credential capability admission",
            "grant credential capability explicitly before resolution",
        ),
        "plugin_secret_resolution_budget_required" => secret_diagnostic(
            code,
            "secret resolution requires runtime budget admission",
            "validate runtime budgets before resolution",
        ),
        _ => secret_diagnostic(
            "plugin_secret_resolution_denied",
            "secret resolution denied",
            "review secret resolution diagnostics before runtime execution",
        ),
    }
}

fn secret_redaction_hash_prefix(value: &str) -> String {
    blake3::hash(value.as_bytes()).to_hex().to_string()[..SECRET_REDACTION_HASH_PREFIX_CHARS]
        .to_string()
}

fn secret_diagnostic(code: &str, message: &str, next_step: &str) -> PluginSecretDiagnostic {
    PluginSecretDiagnostic {
        code: code.to_string(),
        message: message.to_string(),
        next_step: next_step.to_string(),
    }
}
