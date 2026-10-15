/// Input data evidence available to replay.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "value")]
pub enum PluginReplayInputEvidence {
    DataHash(String),
    FixtureReference(String),
}

/// Replay evidence gathered by shell code before runtime construction.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginReplayEvidence {
    pub receipt_identity: String,
    pub provider_name: String,
    pub provider_version: String,
    pub artifact_fingerprint: String,
    pub manifest_fingerprint: String,
    pub policy_fingerprint: String,
    pub runtime_budget_identity: String,
    pub input_schema_hash: String,
    pub input: PluginReplayInputEvidence,
    pub operation: String,
    pub endpoint_identity: Option<String>,
    pub capabilities: Vec<ProviderCapability>,
    pub trust_admitted: bool,
    pub policy_admitted: bool,
    pub compatibility_admitted: bool,
    pub budget_admitted: bool,
    pub policy_change_approved: bool,
    pub authority_replay_approved: bool,
}

/// Deterministically reconstructed replay request.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginReplayRequest {
    pub request_identity: String,
    pub receipt_identity: String,
    pub provider_name: String,
    pub provider_version: String,
    pub artifact_fingerprint: String,
    pub manifest_fingerprint: String,
    pub policy_fingerprint: String,
    pub runtime_budget_identity: String,
    pub input_schema_hash: String,
    pub input: PluginReplayInputEvidence,
    pub operation: String,
    pub endpoint_identity: Option<String>,
    pub capability_risk_classes: Vec<String>,
}

/// Replay eligibility diagnostic.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginReplayDiagnostic {
    pub code: String,
    pub message: String,
    pub next_step: String,
}

/// Replay eligibility result.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginReplayEligibility {
    pub admitted: bool,
    pub diagnostics: Vec<PluginReplayDiagnostic>,
    pub request: Option<PluginReplayRequest>,
}

/// Comparable replay status/receipt facts.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginReplayComparableReceipt {
    pub request_identity: String,
    pub receipt_identity: String,
    pub provider_name: String,
    pub operation: String,
    pub policy_fingerprint: String,
    pub input_schema_hash: String,
    pub input_identity: String,
}

/// Evaluate replay eligibility and reconstruct the replay request deterministically.
pub fn evaluate_plugin_replay(evidence: &PluginReplayEvidence) -> PluginReplayEligibility {
    let diagnostics = replay_diagnostics(evidence);
    if !diagnostics.is_empty() {
        return PluginReplayEligibility {
            admitted: false,
            diagnostics,
            request: None,
        };
    }
    PluginReplayEligibility {
        admitted: true,
        diagnostics: Vec::new(),
        request: Some(reconstruct_plugin_replay_request(evidence)),
    }
}

/// Reconstruct a replay request from complete evidence.
pub fn reconstruct_plugin_replay_request(evidence: &PluginReplayEvidence) -> PluginReplayRequest {
    let capability_risk_classes = replay_capability_risk_classes(&evidence.capabilities);
    let endpoint_identity = evidence
        .endpoint_identity
        .as_deref()
        .map(|endpoint| plugin_endpoint_identity(endpoint, None).redacted_identity);
    let mut request = PluginReplayRequest {
        request_identity: String::new(),
        receipt_identity: redaction_safe_observability_label(&evidence.receipt_identity),
        provider_name: redaction_safe_observability_label(&evidence.provider_name),
        provider_version: redaction_safe_observability_label(&evidence.provider_version),
        artifact_fingerprint: redaction_safe_observability_label(&evidence.artifact_fingerprint),
        manifest_fingerprint: redaction_safe_observability_label(&evidence.manifest_fingerprint),
        policy_fingerprint: redaction_safe_observability_label(&evidence.policy_fingerprint),
        runtime_budget_identity: redaction_safe_observability_label(
            &evidence.runtime_budget_identity,
        ),
        input_schema_hash: redaction_safe_observability_label(&evidence.input_schema_hash),
        input: redact_replay_input(&evidence.input),
        operation: redaction_safe_observability_label(&evidence.operation),
        endpoint_identity,
        capability_risk_classes,
    };
    request.request_identity = replay_request_identity(&request);
    request
}

/// Extract comparable receipt/status facts from a replay request.
pub fn comparable_plugin_replay_receipt(
    request: &PluginReplayRequest,
) -> PluginReplayComparableReceipt {
    PluginReplayComparableReceipt {
        request_identity: request.request_identity.clone(),
        receipt_identity: request.receipt_identity.clone(),
        provider_name: request.provider_name.clone(),
        operation: request.operation.clone(),
        policy_fingerprint: request.policy_fingerprint.clone(),
        input_schema_hash: request.input_schema_hash.clone(),
        input_identity: replay_input_identity(&request.input),
    }
}

fn replay_diagnostics(evidence: &PluginReplayEvidence) -> Vec<PluginReplayDiagnostic> {
    let mut diagnostics = Vec::new();
    if replay_required_text_missing(evidence) {
        diagnostics.push(replay_diagnostic(
            "plugin_replay_missing_evidence",
            "plugin replay evidence is missing required receipt, provider, artifact, policy, schema, operation, or input facts",
            "collect complete receipt, lockfile, policy, artifact, and input/schema evidence before replay",
        ));
    }
    if !evidence.trust_admitted {
        diagnostics.push(replay_diagnostic(
            "plugin_replay_trust_required",
            "plugin replay requires trust admission evidence",
            "re-evaluate trust before runtime replay",
        ));
    }
    if !evidence.policy_admitted {
        diagnostics.push(replay_diagnostic(
            "plugin_replay_policy_required",
            "plugin replay requires policy admission evidence",
            "re-evaluate policy before runtime replay",
        ));
    }
    if !evidence.compatibility_admitted {
        diagnostics.push(replay_diagnostic(
            "plugin_replay_compatibility_required",
            "plugin replay requires compatibility evidence",
            "run compatibility checks before runtime replay",
        ));
    }
    if !evidence.budget_admitted {
        diagnostics.push(replay_diagnostic(
            "plugin_replay_budget_required",
            "plugin replay requires runtime budget evidence",
            "validate runtime budgets before runtime replay",
        ));
    }
    if evidence.policy_fingerprint != evidence.runtime_budget_identity
        && evidence.policy_fingerprint.contains("changed")
        && !evidence.policy_change_approved
    {
        diagnostics.push(replay_diagnostic(
            "plugin_replay_policy_changed",
            "plugin replay policy changed without approval",
            "approve policy drift or replay against the original policy fingerprint",
        ));
    }
    if replay_has_authority(&evidence.capabilities) && !evidence.authority_replay_approved {
        diagnostics.push(replay_diagnostic(
            "plugin_replay_authority_not_safe",
            "plugin replay includes authority-bearing capabilities without replay approval",
            "use safe fixtures or approve authority replay explicitly",
        ));
    }
    diagnostics
}

fn replay_required_text_missing(evidence: &PluginReplayEvidence) -> bool {
    evidence.receipt_identity.trim().is_empty()
        || evidence.provider_name.trim().is_empty()
        || evidence.provider_version.trim().is_empty()
        || evidence.artifact_fingerprint.trim().is_empty()
        || evidence.manifest_fingerprint.trim().is_empty()
        || evidence.policy_fingerprint.trim().is_empty()
        || evidence.runtime_budget_identity.trim().is_empty()
        || evidence.input_schema_hash.trim().is_empty()
        || evidence.operation.trim().is_empty()
        || replay_input_identity(&evidence.input).trim().is_empty()
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "replay authority classification uses iterator and owned risk-label APIs that are not const"
    )
)]
fn replay_has_authority(capabilities: &[ProviderCapability]) -> bool {
    capabilities
        .iter()
        .any(|capability| observability_capability_risk_class(*capability) != "no_authority")
}

fn replay_capability_risk_classes(capabilities: &[ProviderCapability]) -> Vec<String> {
    let mut risk_classes = capabilities
        .iter()
        .map(|capability| observability_capability_risk_class(*capability))
        .collect::<Vec<_>>();
    risk_classes.sort();
    risk_classes.dedup();
    risk_classes
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "replay input redaction constructs owned evidence values through non-const APIs"
    )
)]
fn redact_replay_input(input: &PluginReplayInputEvidence) -> PluginReplayInputEvidence {
    match input {
        PluginReplayInputEvidence::DataHash(hash) => {
            PluginReplayInputEvidence::DataHash(redaction_safe_observability_label(hash))
        }
        PluginReplayInputEvidence::FixtureReference(reference) => {
            PluginReplayInputEvidence::FixtureReference(redaction_safe_observability_label(
                reference,
            ))
        }
    }
}

fn replay_request_identity(request: &PluginReplayRequest) -> String {
    match serde_json::to_vec(request) {
        Ok(bytes) => format!("plugin-replay:{}", blake3::hash(&bytes).to_hex()),
        Err(error) => format!(
            "plugin-replay-serialization-error:{}",
            blake3::hash(error.to_string().as_bytes()).to_hex()
        ),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "replay identity extraction clones owned evidence strings through non-const APIs"
    )
)]
fn replay_input_identity(input: &PluginReplayInputEvidence) -> String {
    match input {
        PluginReplayInputEvidence::DataHash(hash) => hash.clone(),
        PluginReplayInputEvidence::FixtureReference(reference) => reference.clone(),
    }
}

fn replay_diagnostic(code: &str, message: &str, next_step: &str) -> PluginReplayDiagnostic {
    PluginReplayDiagnostic {
        code: code.to_string(),
        message: message.to_string(),
        next_step: next_step.to_string(),
    }
}
