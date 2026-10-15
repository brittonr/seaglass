const BLAKE3_HEX_BYTES: usize = 64;

/// Host-owned artifact identity recorded in a plugin install lockfile.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginArtifactLock {
    pub reference: String,
    pub blake3_hash: String,
}

/// Optional authenticity metadata that complements, but never replaces, hash checks.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginProvenance {
    pub source: Option<String>,
    pub signer: Option<String>,
    pub signature_ref: Option<String>,
    pub build_id: Option<String>,
}

/// Signature state pinned in the lockfile and replayed by trust admission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginSignatureState {
    Verified,
    Missing,
    Malformed,
    Mismatch,
    Revoked,
}

/// Revocation and freshness state supplied by the host shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginRevocationState {
    Active,
    Stale,
    Revoked,
}

/// Operator-visible plugin lifecycle state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginLifecycleState {
    Active,
    Disabled,
    Quarantined,
    Revoked,
    RollbackPending,
    RolledBack,
    FailedRollback,
}

/// Operator action evaluated by the pure lifecycle state machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginLifecycleAction {
    Activate,
    Disable,
    Quarantine,
    Revoke,
    RequestRollback,
    CompleteRollback,
    FailRollback,
}

/// Stable lifecycle diagnostic used by status, receipts, and admission denials.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginLifecycleDiagnostic {
    pub code: String,
    pub message: String,
    pub next_step: String,
}

/// Preserved evidence references for quarantine and rollback audit output.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginLifecycleEvidence {
    pub receipt_ids: Vec<String>,
    pub diagnostic_codes: Vec<String>,
    pub previous_provider_version: Option<String>,
    pub restored_provider_version: Option<String>,
    pub rollback_correlation_id: Option<String>,
}

/// Result of a lifecycle transition request.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginLifecycleTransitionDecision {
    pub accepted: bool,
    pub from: PluginLifecycleState,
    pub to: PluginLifecycleState,
    pub diagnostics: Vec<PluginLifecycleDiagnostic>,
    pub evidence: PluginLifecycleEvidence,
}

/// Rollback request over already-evaluated trust facts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PluginRollbackRequest<'a> {
    pub current_record: &'a PluginInstallRecord,
    pub target_record: &'a PluginInstallRecord,
    pub target_trust: &'a PluginTrustDecision,
    pub rollback_allowed: bool,
    pub rollback_correlation_id: &'a str,
    pub preserved_receipt_ids: &'a [&'a str],
    pub preserved_diagnostic_codes: &'a [&'a str],
}

/// Rollback eligibility decision.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginRollbackDecision {
    pub eligible: bool,
    pub target_state: PluginLifecycleState,
    pub diagnostics: Vec<PluginLifecycleDiagnostic>,
    pub evidence: PluginLifecycleEvidence,
}

/// Signature identity pinned in a plugin lockfile.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginSignatureLock {
    pub identity: String,
    pub signing_key_identity: String,
    pub state: PluginSignatureState,
}

/// Typed plugin/provider install approval record.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginInstallRecord {
    pub provider_name: ProviderName,
    pub provider_version: String,
    pub abi_version: String,
    pub artifact: PluginArtifactLock,
    pub manifest_blake3_hash: String,
    pub allowed_capabilities: Vec<ProviderCapability>,
    pub policy_fingerprint: String,
    pub runtime_budget_identity: String,
    pub product_kind: ProductKind,
    pub adapter: ProviderAdapterKind,
    pub signature: PluginSignatureLock,
    pub support_status: ProductSupportStatus,
    pub revocation_state: PluginRevocationState,
    pub lifecycle_state: PluginLifecycleState,
    pub provenance: Option<PluginProvenance>,
    pub owner: String,
    pub review_notes: String,
}

/// Facts produced by the imperative loader shell before plugin code is invoked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PluginArtifactFacts<'a> {
    pub blake3_hash: &'a str,
}

/// Explicit facts required to admit one locked plugin manifest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PluginInstallAdmission<'a> {
    pub record: &'a PluginInstallRecord,
    pub manifest: &'a PluginManifest,
    pub artifact: PluginArtifactFacts<'a>,
    pub expected_policy_fingerprint: &'a str,
}

/// Complete pure trust evidence for install/admission review.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PluginTrustEvidence<'a> {
    pub record: &'a PluginInstallRecord,
    pub manifest: &'a PluginManifest,
    pub artifact: PluginArtifactFacts<'a>,
    pub manifest_blake3_hash: &'a str,
    pub expected_policy_fingerprint: &'a str,
    pub runtime_budget_identity: &'a str,
    pub signature_identity: &'a str,
    pub signing_key_identity: &'a str,
    pub signature_state: PluginSignatureState,
    pub revocation_state: PluginRevocationState,
    pub previous_record: Option<&'a PluginInstallRecord>,
}

/// Stable trust admission state for status, receipts, and review UX.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginTrustDecisionState {
    Admitted,
    Rejected,
    Stale,
    Revoked,
    Unsigned,
    Tampered,
    PolicyMismatch,
    UpdateReviewRequired,
    Unsupported,
}

/// One stable trust diagnostic.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginTrustDiagnostic {
    pub code: String,
    pub message: String,
    pub next_step: String,
}

/// Result of evaluating trust evidence.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginTrustDecision {
    pub state: PluginTrustDecisionState,
    pub admitted: bool,
    pub diagnostics: Vec<PluginTrustDiagnostic>,
}

/// Pure BLAKE3 helper for shell code that has already read artifact bytes.
pub fn artifact_blake3_hex(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

/// Pure BLAKE3 helper for decoded manifest metadata.
pub fn manifest_blake3_hex(manifest: &PluginManifest) -> Result<String, AbiError> {
    let bytes = serde_json::to_vec(manifest).map_err(|error| {
        lockfile_error(
            AbiErrorCode::InvalidManifest,
            &format!("manifest serialization failed before trust hashing: {error}"),
        )
    })?;
    Ok(blake3::hash(&bytes).to_hex().to_string())
}

/// Build redaction-safe lifecycle evidence from already selected receipt/diagnostic identities.
pub fn plugin_lifecycle_evidence(
    receipt_ids: &[&str],
    diagnostic_codes: &[&str],
    previous_provider_version: Option<&str>,
    restored_provider_version: Option<&str>,
    rollback_correlation_id: Option<&str>,
) -> PluginLifecycleEvidence {
    PluginLifecycleEvidence {
        receipt_ids: receipt_ids
            .iter()
            .map(|value| (*value).to_string())
            .collect(),
        diagnostic_codes: diagnostic_codes
            .iter()
            .map(|value| (*value).to_string())
            .collect(),
        previous_provider_version: previous_provider_version.map(str::to_string),
        restored_provider_version: restored_provider_version.map(str::to_string),
        rollback_correlation_id: rollback_correlation_id.map(str::to_string),
    }
}

/// Validate one lifecycle transition without mutating shell state.
pub fn evaluate_plugin_lifecycle_transition(
    from: PluginLifecycleState,
    action: PluginLifecycleAction,
    evidence: PluginLifecycleEvidence,
) -> PluginLifecycleTransitionDecision {
    if let Some(to) = lifecycle_transition_target(from, action) {
        return PluginLifecycleTransitionDecision {
            accepted: true,
            from,
            to,
            diagnostics: Vec::new(),
            evidence,
        };
    }
    PluginLifecycleTransitionDecision {
        accepted: false,
        from,
        to: from,
        diagnostics: vec![plugin_lifecycle_diagnostic(
            "plugin_lifecycle_transition_denied",
            "plugin lifecycle transition is not allowed from the current state",
            "choose an operator action valid for the current lifecycle state",
        )],
        evidence,
    }
}

/// Fail closed before runtime startup when lifecycle state blocks admission.
pub fn validate_lifecycle_allows_admission(state: PluginLifecycleState) -> Result<(), AbiError> {
    if let Some(diagnostic) = lifecycle_admission_diagnostic(state) {
        return Err(lockfile_error(
            AbiErrorCode::InvalidManifest,
            &format!("{}: {}", diagnostic.code, diagnostic.message),
        ));
    }
    Ok(())
}

/// Return the lifecycle admission diagnostic for blocked states.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new lifecycle states must fail compilation until admission guidance is defined"
    )
)]
pub fn lifecycle_admission_diagnostic(
    state: PluginLifecycleState,
) -> Option<PluginLifecycleDiagnostic> {
    match state {
        PluginLifecycleState::Active | PluginLifecycleState::RolledBack => None,
        PluginLifecycleState::Disabled => Some(plugin_lifecycle_diagnostic(
            "plugin_lifecycle_disabled",
            "plugin lifecycle state is disabled",
            "enable the plugin only after operator review",
        )),
        PluginLifecycleState::Quarantined => Some(plugin_lifecycle_diagnostic(
            "plugin_lifecycle_quarantined",
            "plugin lifecycle state is quarantined",
            "diagnose preserved evidence or request rollback before admission",
        )),
        PluginLifecycleState::Revoked => Some(plugin_lifecycle_diagnostic(
            "plugin_lifecycle_revoked",
            "plugin lifecycle state is revoked",
            "install a trusted replacement or request a reviewed rollback",
        )),
        PluginLifecycleState::RollbackPending => Some(plugin_lifecycle_diagnostic(
            "plugin_lifecycle_rollback_pending",
            "plugin rollback is pending",
            "complete or fail the rollback before admission",
        )),
        PluginLifecycleState::FailedRollback => Some(plugin_lifecycle_diagnostic(
            "plugin_lifecycle_failed_rollback",
            "plugin rollback previously failed",
            "preserve evidence and restart rollback review before admission",
        )),
    }
}

/// Evaluate rollback to a previous trusted lockfile record.
pub fn evaluate_plugin_rollback(request: PluginRollbackRequest<'_>) -> PluginRollbackDecision {
    let evidence = plugin_lifecycle_evidence(
        request.preserved_receipt_ids,
        request.preserved_diagnostic_codes,
        Some(&request.current_record.provider_version),
        Some(&request.target_record.provider_version),
        Some(request.rollback_correlation_id),
    );
    if !request.rollback_allowed {
        return rollback_denied("plugin_rollback_policy_denied", evidence);
    }
    if request.rollback_correlation_id.trim().is_empty()
        || request.preserved_receipt_ids.is_empty()
        || request.preserved_diagnostic_codes.is_empty()
    {
        return rollback_denied("plugin_rollback_evidence_missing", evidence);
    }
    if !request.target_trust.admitted {
        return rollback_denied("plugin_rollback_target_untrusted", evidence);
    }
    if request.current_record.provider_name != request.target_record.provider_name {
        return rollback_denied("plugin_rollback_provider_mismatch", evidence);
    }
    if request.current_record.provider_version == request.target_record.provider_version {
        return rollback_denied("plugin_rollback_target_not_previous", evidence);
    }
    if validate_plugin_install_record(request.target_record).is_err() {
        return rollback_denied("plugin_rollback_target_invalid", evidence);
    }
    PluginRollbackDecision {
        eligible: true,
        target_state: PluginLifecycleState::RolledBack,
        diagnostics: Vec::new(),
        evidence,
    }
}

/// Validate the checked representation of one install lockfile row.
pub fn validate_plugin_install_record(record: &PluginInstallRecord) -> Result<(), AbiError> {
    require_non_empty(&record.provider_name, "provider name")?;
    require_non_empty(&record.provider_version, "provider version")?;
    require_non_empty(&record.abi_version, "ABI version")?;
    require_non_empty(&record.artifact.reference, "artifact reference")?;
    require_blake3_hex(&record.artifact.blake3_hash)?;
    require_blake3_hex(&record.manifest_blake3_hash)?;
    require_non_empty(&record.policy_fingerprint, "policy fingerprint")?;
    require_non_empty(&record.runtime_budget_identity, "runtime budget identity")?;
    require_verified_signature(&record.signature)?;
    require_non_empty(&record.owner, "owner")?;
    validate_capabilities(&record.allowed_capabilities, &record.allowed_capabilities)
}

/// Fail closed if the computed artifact hash differs from the lockfile row.
pub fn verify_locked_artifact_hash(
    record: &PluginInstallRecord,
    actual_blake3_hash: &str,
) -> Result<(), AbiError> {
    require_blake3_hex(actual_blake3_hash)?;
    if record.artifact.blake3_hash != actual_blake3_hash {
        return Err(lockfile_error(
            AbiErrorCode::InvalidManifest,
            "artifact BLAKE3 hash does not match plugin install lockfile",
        ));
    }
    Ok(())
}

/// Fail closed if the decoded manifest hash differs from the lockfile row.
pub fn verify_locked_manifest_hash(
    record: &PluginInstallRecord,
    actual_blake3_hash: &str,
) -> Result<(), AbiError> {
    require_blake3_hex(actual_blake3_hash)?;
    if record.manifest_blake3_hash != actual_blake3_hash {
        return Err(lockfile_error(
            AbiErrorCode::InvalidManifest,
            "manifest BLAKE3 hash does not match plugin install lockfile",
        ));
    }
    Ok(())
}

/// Compare an already-loaded manifest to the approved lockfile before execution.
pub fn validate_manifest_matches_lockfile(
    record: &PluginInstallRecord,
    manifest: &PluginManifest,
) -> Result<(), AbiError> {
    if manifest.provider.name != record.provider_name {
        return Err(lockfile_error(
            AbiErrorCode::InvalidManifest,
            "manifest provider name does not match plugin install lockfile",
        ));
    }
    if manifest.provider.version != record.provider_version {
        return Err(lockfile_error(
            AbiErrorCode::InvalidManifest,
            "manifest provider version does not match plugin install lockfile",
        ));
    }
    if manifest.abi_version != record.abi_version {
        return Err(lockfile_error(
            AbiErrorCode::InvalidManifest,
            "manifest ABI version does not match plugin install lockfile",
        ));
    }
    if manifest.provider.adapter != record.adapter {
        return Err(lockfile_error(
            AbiErrorCode::InvalidManifest,
            "manifest adapter kind does not match plugin install lockfile",
        ));
    }

    let manifest_kind = classify_extension_surface(&ExtensionSurfaceFacts::provider(
        manifest.provider.adapter,
        manifest.provider.capabilities.clone(),
    ));
    if manifest_kind != record.product_kind {
        return Err(lockfile_error(
            AbiErrorCode::InvalidManifest,
            "manifest product kind does not match plugin install lockfile",
        ));
    }

    validate_capabilities(
        &manifest.provider.capabilities,
        &record.allowed_capabilities,
    )
}

/// Admit a plugin only after lockfile, hash, policy, signature, and manifest facts all agree.
pub fn admit_locked_plugin(admission: PluginInstallAdmission<'_>) -> Result<(), AbiError> {
    validate_lifecycle_allows_admission(admission.record.lifecycle_state)?;
    validate_plugin_install_record(admission.record)?;
    verify_locked_artifact_hash(admission.record, admission.artifact.blake3_hash)?;
    if admission.record.policy_fingerprint != admission.expected_policy_fingerprint {
        return Err(lockfile_error(
            AbiErrorCode::InvalidManifest,
            "runtime policy fingerprint does not match plugin install lockfile",
        ));
    }
    validate_manifest_matches_lockfile(admission.record, admission.manifest)?;
    let manifest_hash = manifest_blake3_hex(admission.manifest)?;
    verify_locked_manifest_hash(admission.record, &manifest_hash)
}

/// Evaluate complete trust evidence without reading files, clocks, or networks.
pub fn evaluate_plugin_trust(evidence: PluginTrustEvidence<'_>) -> PluginTrustDecision {
    if let Some(diagnostic) = lifecycle_admission_diagnostic(evidence.record.lifecycle_state) {
        return PluginTrustDecision {
            state: PluginTrustDecisionState::Rejected,
            admitted: false,
            diagnostics: vec![PluginTrustDiagnostic {
                code: diagnostic.code,
                message: diagnostic.message,
                next_step: diagnostic.next_step,
            }],
        };
    }
    if evidence.signature_state == PluginSignatureState::Missing {
        return trust_denied(PluginTrustDecisionState::Unsigned);
    }
    if matches!(
        evidence.signature_state,
        PluginSignatureState::Malformed | PluginSignatureState::Mismatch
    ) {
        return trust_denied(PluginTrustDecisionState::Tampered);
    }
    if evidence.signature_state == PluginSignatureState::Revoked
        || evidence.revocation_state == PluginRevocationState::Revoked
    {
        return trust_denied(PluginTrustDecisionState::Revoked);
    }
    if evidence.revocation_state == PluginRevocationState::Stale {
        return trust_denied(PluginTrustDecisionState::Stale);
    }
    if validate_plugin_install_record(evidence.record).is_err() {
        return trust_denied(PluginTrustDecisionState::Unsupported);
    }
    if verify_locked_artifact_hash(evidence.record, evidence.artifact.blake3_hash).is_err() {
        return trust_denied(PluginTrustDecisionState::Tampered);
    }
    if verify_locked_manifest_hash(evidence.record, evidence.manifest_blake3_hash).is_err() {
        return trust_denied(PluginTrustDecisionState::Tampered);
    }
    if evidence.record.policy_fingerprint != evidence.expected_policy_fingerprint {
        return trust_denied(PluginTrustDecisionState::PolicyMismatch);
    }
    if evidence.record.runtime_budget_identity != evidence.runtime_budget_identity {
        return trust_denied(PluginTrustDecisionState::PolicyMismatch);
    }
    if evidence.record.signature.identity != evidence.signature_identity
        || evidence.record.signature.signing_key_identity != evidence.signing_key_identity
    {
        return trust_denied(PluginTrustDecisionState::Tampered);
    }
    if validate_manifest_matches_lockfile(evidence.record, evidence.manifest).is_err() {
        return trust_denied(PluginTrustDecisionState::Tampered);
    }
    if let Some(previous) = evidence.previous_record {
        if trust_identity_changed(previous, evidence.record) {
            return trust_denied(PluginTrustDecisionState::UpdateReviewRequired);
        }
    }
    PluginTrustDecision {
        state: PluginTrustDecisionState::Admitted,
        admitted: true,
        diagnostics: Vec::new(),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "trust identity compares owned lockfile collections and strings through non-const equality APIs"
    )
)]
fn trust_identity_changed(previous: &PluginInstallRecord, current: &PluginInstallRecord) -> bool {
    previous.provider_version != current.provider_version
        || previous.abi_version != current.abi_version
        || previous.artifact.blake3_hash != current.artifact.blake3_hash
        || previous.manifest_blake3_hash != current.manifest_blake3_hash
        || previous.allowed_capabilities != current.allowed_capabilities
        || previous.policy_fingerprint != current.policy_fingerprint
        || previous.runtime_budget_identity != current.runtime_budget_identity
        || previous.signature != current.signature
}

const fn lifecycle_transition_target(
    from: PluginLifecycleState,
    action: PluginLifecycleAction,
) -> Option<PluginLifecycleState> {
    match (from, action) {
        (PluginLifecycleState::Active, PluginLifecycleAction::Disable) => {
            Some(PluginLifecycleState::Disabled)
        }
        (PluginLifecycleState::Active, PluginLifecycleAction::Quarantine) => {
            Some(PluginLifecycleState::Quarantined)
        }
        (PluginLifecycleState::Active, PluginLifecycleAction::Revoke) => {
            Some(PluginLifecycleState::Revoked)
        }
        (PluginLifecycleState::Active, PluginLifecycleAction::RequestRollback) => {
            Some(PluginLifecycleState::RollbackPending)
        }
        (PluginLifecycleState::Disabled, PluginLifecycleAction::Activate) => {
            Some(PluginLifecycleState::Active)
        }
        (PluginLifecycleState::Disabled, PluginLifecycleAction::Quarantine) => {
            Some(PluginLifecycleState::Quarantined)
        }
        (PluginLifecycleState::Disabled, PluginLifecycleAction::Revoke) => {
            Some(PluginLifecycleState::Revoked)
        }
        (PluginLifecycleState::Quarantined, PluginLifecycleAction::Revoke) => {
            Some(PluginLifecycleState::Revoked)
        }
        (PluginLifecycleState::Quarantined, PluginLifecycleAction::RequestRollback) => {
            Some(PluginLifecycleState::RollbackPending)
        }
        (PluginLifecycleState::Revoked, PluginLifecycleAction::RequestRollback) => {
            Some(PluginLifecycleState::RollbackPending)
        }
        (PluginLifecycleState::RollbackPending, PluginLifecycleAction::CompleteRollback) => {
            Some(PluginLifecycleState::RolledBack)
        }
        (PluginLifecycleState::RollbackPending, PluginLifecycleAction::FailRollback) => {
            Some(PluginLifecycleState::FailedRollback)
        }
        (PluginLifecycleState::FailedRollback, PluginLifecycleAction::RequestRollback) => {
            Some(PluginLifecycleState::RollbackPending)
        }
        (PluginLifecycleState::FailedRollback, PluginLifecycleAction::Quarantine) => {
            Some(PluginLifecycleState::Quarantined)
        }
        (PluginLifecycleState::RolledBack, PluginLifecycleAction::Activate) => {
            Some(PluginLifecycleState::Active)
        }
        (PluginLifecycleState::RolledBack, PluginLifecycleAction::Quarantine) => {
            Some(PluginLifecycleState::Quarantined)
        }
        (PluginLifecycleState::RolledBack, PluginLifecycleAction::Revoke) => {
            Some(PluginLifecycleState::Revoked)
        }
        _ => None,
    }
}

fn rollback_denied(code: &str, evidence: PluginLifecycleEvidence) -> PluginRollbackDecision {
    PluginRollbackDecision {
        eligible: false,
        target_state: PluginLifecycleState::FailedRollback,
        diagnostics: vec![rollback_diagnostic(code)],
        evidence,
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "rollback guidance constructs owned diagnostic text through non-const APIs"
    )
)]
fn rollback_diagnostic(code: &str) -> PluginLifecycleDiagnostic {
    match code {
        "plugin_rollback_policy_denied" => plugin_lifecycle_diagnostic(
            code,
            "plugin rollback is not allowed by current policy",
            "enable rollback policy only after operator review",
        ),
        "plugin_rollback_evidence_missing" => plugin_lifecycle_diagnostic(
            code,
            "plugin rollback is missing preserved evidence references",
            "preserve incident receipts, diagnostics, and a rollback correlation id",
        ),
        "plugin_rollback_target_untrusted" => plugin_lifecycle_diagnostic(
            code,
            "plugin rollback target did not pass trust evaluation",
            "select a previously trusted lockfile entry before rollback",
        ),
        "plugin_rollback_provider_mismatch" => plugin_lifecycle_diagnostic(
            code,
            "plugin rollback target belongs to a different provider",
            "select a previous version of the same provider",
        ),
        "plugin_rollback_target_not_previous" => plugin_lifecycle_diagnostic(
            code,
            "plugin rollback target is not a previous provider version",
            "select an earlier trusted version before rollback",
        ),
        "plugin_rollback_target_invalid" => plugin_lifecycle_diagnostic(
            code,
            "plugin rollback target lockfile facts are invalid",
            "regenerate or select a complete trusted lockfile entry",
        ),
        _ => plugin_lifecycle_diagnostic(
            "plugin_rollback_denied",
            "plugin rollback eligibility denied admission",
            "review rollback diagnostics before changing active state",
        ),
    }
}

fn plugin_lifecycle_diagnostic(
    code: &str,
    message: &str,
    next_step: &str,
) -> PluginLifecycleDiagnostic {
    PluginLifecycleDiagnostic {
        code: code.to_string(),
        message: message.to_string(),
        next_step: next_step.to_string(),
    }
}

fn trust_denied(state: PluginTrustDecisionState) -> PluginTrustDecision {
    let (code, message, next_step) = trust_diagnostic_text(state);
    PluginTrustDecision {
        state,
        admitted: false,
        diagnostics: vec![PluginTrustDiagnostic {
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
        reason = "new trust states must fail compilation until stable denial guidance is defined"
    )
)]
const fn trust_diagnostic_text(
    state: PluginTrustDecisionState,
) -> (&'static str, &'static str, &'static str) {
    match state {
        PluginTrustDecisionState::Unsigned => (
            "plugin_trust_unsigned",
            "plugin manifest signature is missing",
            "sign the manifest and pin the signature identity before admission",
        ),
        PluginTrustDecisionState::Tampered => (
            "plugin_trust_tampered",
            "plugin trust evidence does not match pinned hashes or signature facts",
            "review the artifact, manifest, and signature before admission",
        ),
        PluginTrustDecisionState::Revoked => (
            "plugin_trust_revoked",
            "plugin signing key or lockfile entry is revoked",
            "reject the plugin or install a reviewed replacement",
        ),
        PluginTrustDecisionState::Stale => (
            "plugin_trust_stale",
            "plugin trust evidence is stale",
            "refresh revocation and policy evidence before admission",
        ),
        PluginTrustDecisionState::PolicyMismatch => (
            "plugin_trust_policy_mismatch",
            "plugin policy or runtime budget identity does not match the lockfile",
            "review policy changes and update the lockfile through the trust flow",
        ),
        PluginTrustDecisionState::UpdateReviewRequired => (
            "plugin_trust_update_review_required",
            "plugin identity changed from the previously trusted lockfile entry",
            "compare previous and proposed lockfile facts before accepting the update",
        ),
        PluginTrustDecisionState::Unsupported => (
            "plugin_trust_unsupported",
            "plugin lockfile trust facts are incomplete or unsupported",
            "regenerate the lockfile with complete trust evidence",
        ),
        PluginTrustDecisionState::Rejected => (
            "plugin_trust_rejected",
            "plugin trust decision rejected admission",
            "review trust diagnostics before admission",
        ),
        PluginTrustDecisionState::Admitted => (
            "plugin_trust_unexpected_admitted_diagnostic",
            "admitted plugin unexpectedly requested a diagnostic",
            "report the trust policy mismatch",
        ),
    }
}

fn require_non_empty(value: &str, field: &str) -> Result<(), AbiError> {
    if value.trim().is_empty() {
        return Err(lockfile_error(
            AbiErrorCode::InvalidManifest,
            &format!("plugin install lockfile missing {field}"),
        ));
    }
    Ok(())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "hex validation uses character iteration that is not available through stable const APIs"
    )
)]
fn require_blake3_hex(value: &str) -> Result<(), AbiError> {
    if value.len() != BLAKE3_HEX_BYTES || !value.chars().all(|ch| ch.is_ascii_hexdigit()) {
        return Err(lockfile_error(
            AbiErrorCode::InvalidManifest,
            "plugin install lockfile hash fields must be BLAKE3 hex",
        ));
    }
    Ok(())
}

fn require_verified_signature(signature: &PluginSignatureLock) -> Result<(), AbiError> {
    if signature.state != PluginSignatureState::Verified {
        return Err(lockfile_error(
            AbiErrorCode::InvalidManifest,
            "plugin install lockfile signature state must be verified",
        ));
    }
    require_non_empty(&signature.identity, "signature identity")?;
    require_non_empty(&signature.signing_key_identity, "signing key identity")
}

fn lockfile_error(code: AbiErrorCode, message: &str) -> AbiError {
    AbiError {
        code,
        message: message.to_string(),
        provider: None,
        operation: None,
    }
}
