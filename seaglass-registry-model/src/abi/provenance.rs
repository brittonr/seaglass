const PROVENANCE_BLAKE3_HEX_BYTES: usize = 64;

/// Reproducibility evidence attached to a plugin build.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginReproducibilityState {
    Reproducible,
    NotReproducible,
    Unknown,
    Malformed,
}

/// Vulnerability scan outcome for plugin SBOM evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginVulnerabilityScanState {
    Clean,
    Vulnerable,
    Stale,
    Unknown,
    Malformed,
}

/// Source provenance decoded by the shell.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginSourceProvenance {
    pub repository: String,
    pub revision: String,
    pub source_fingerprint: String,
}

/// Build provenance decoded by the shell.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginBuildProvenance {
    pub build_system: String,
    pub builder_identity: String,
    pub build_id: String,
    pub reproducibility: PluginReproducibilityState,
}

/// One SBOM dependency entry.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginSbomDependency {
    pub name: String,
    pub version: String,
    pub license: String,
    pub package_ref: String,
}

/// License facts extracted from an SBOM.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginLicenseSummary {
    pub declared_licenses: Vec<String>,
    pub unknown_license_count: u32,
}

/// Vulnerability scan facts extracted from an SBOM or scanner receipt.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginVulnerabilityScan {
    pub state: PluginVulnerabilityScanState,
    pub scanner: String,
    pub scan_fingerprint: String,
    pub scan_age_days: Option<u32>,
}

/// Complete provenance and SBOM evidence used by policy, status, and catalog surfaces.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginSupplyChainEvidence {
    pub source: PluginSourceProvenance,
    pub build: PluginBuildProvenance,
    pub dependencies: Vec<PluginSbomDependency>,
    pub licenses: PluginLicenseSummary,
    pub vulnerability_scan: PluginVulnerabilityScan,
    pub attestation_fingerprint: String,
    pub generated_at: String,
}

/// Host policy for promoted provenance/SBOM evidence.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginProvenancePolicy {
    pub require_provenance: bool,
    pub require_reproducible_build: bool,
    pub allowed_licenses: Vec<String>,
    pub denied_licenses: Vec<String>,
    pub max_scan_age_days: Option<u32>,
    pub deny_vulnerabilities: bool,
}

/// Provenance policy decision state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginProvenanceDecisionState {
    Accepted,
    Missing,
    Malformed,
    LicenseDenied,
    ScanStale,
    VulnerabilityDenied,
    ReproducibilityDenied,
}

/// One provenance policy diagnostic.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginProvenanceDiagnostic {
    pub code: String,
    pub message: String,
    pub next_step: String,
}

/// Policy result for provenance/SBOM evidence.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginProvenanceDecision {
    pub state: PluginProvenanceDecisionState,
    pub admitted: bool,
    pub diagnostics: Vec<PluginProvenanceDiagnostic>,
}

/// Redaction-safe provenance summary for status and catalog surfaces.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginProvenanceSummary {
    pub repository: String,
    pub revision: String,
    pub build_system: String,
    pub builder_identity: String,
    pub reproducibility: PluginReproducibilityState,
    pub dependency_count: usize,
    pub licenses: Vec<String>,
    pub vulnerability_scan_state: PluginVulnerabilityScanState,
    pub attestation_fingerprint: String,
    pub generated_at: String,
}

/// Evaluate provenance/SBOM evidence for a promoted install or admission phase.
pub fn evaluate_plugin_provenance(
    policy: &PluginProvenancePolicy,
    evidence: Option<&PluginSupplyChainEvidence>,
) -> PluginProvenanceDecision {
    let Some(evidence) = evidence else {
        if policy.require_provenance {
            return provenance_denied(PluginProvenanceDecisionState::Missing);
        }
        return provenance_accepted();
    };
    if supply_chain_evidence_is_malformed(evidence) {
        return provenance_denied(PluginProvenanceDecisionState::Malformed);
    }
    if policy.require_reproducible_build
        && evidence.build.reproducibility != PluginReproducibilityState::Reproducible
    {
        return provenance_denied(PluginProvenanceDecisionState::ReproducibilityDenied);
    }
    if licenses_are_denied(policy, &evidence.licenses) {
        return provenance_denied(PluginProvenanceDecisionState::LicenseDenied);
    }
    if vulnerability_scan_is_stale(policy, &evidence.vulnerability_scan) {
        return provenance_denied(PluginProvenanceDecisionState::ScanStale);
    }
    if policy.deny_vulnerabilities
        && evidence.vulnerability_scan.state == PluginVulnerabilityScanState::Vulnerable
    {
        return provenance_denied(PluginProvenanceDecisionState::VulnerabilityDenied);
    }
    provenance_accepted()
}

/// Render a redaction-safe supply-chain summary.
pub fn render_plugin_provenance_summary(
    evidence: &PluginSupplyChainEvidence,
) -> PluginProvenanceSummary {
    PluginProvenanceSummary {
        repository: redaction_safe_observability_label(&evidence.source.repository),
        revision: redaction_safe_observability_label(&evidence.source.revision),
        build_system: redaction_safe_observability_label(&evidence.build.build_system),
        builder_identity: redaction_safe_observability_label(&evidence.build.builder_identity),
        reproducibility: evidence.build.reproducibility,
        dependency_count: evidence.dependencies.len(),
        licenses: evidence
            .licenses
            .declared_licenses
            .iter()
            .map(|license| redaction_safe_observability_label(license))
            .collect(),
        vulnerability_scan_state: evidence.vulnerability_scan.state,
        attestation_fingerprint: redaction_safe_observability_label(
            &evidence.attestation_fingerprint,
        ),
        generated_at: redaction_safe_observability_label(&evidence.generated_at),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "provenance validation traverses owned collections and normalized strings through non-const APIs"
    )
)]
fn supply_chain_evidence_is_malformed(evidence: &PluginSupplyChainEvidence) -> bool {
    evidence.source.repository.trim().is_empty()
        || evidence.source.revision.trim().is_empty()
        || !is_blake3_hex(&evidence.source.source_fingerprint)
        || evidence.build.build_system.trim().is_empty()
        || evidence.build.builder_identity.trim().is_empty()
        || evidence.build.build_id.trim().is_empty()
        || evidence.build.reproducibility == PluginReproducibilityState::Malformed
        || evidence.licenses.unknown_license_count > 0
        || evidence.vulnerability_scan.state == PluginVulnerabilityScanState::Malformed
        || !is_blake3_hex(&evidence.vulnerability_scan.scan_fingerprint)
        || !is_blake3_hex(&evidence.attestation_fingerprint)
        || evidence.generated_at.trim().is_empty()
        || evidence
            .dependencies
            .iter()
            .any(sbom_dependency_is_malformed)
}

fn sbom_dependency_is_malformed(dependency: &PluginSbomDependency) -> bool {
    dependency.name.trim().is_empty()
        || dependency.version.trim().is_empty()
        || dependency.license.trim().is_empty()
}

fn licenses_are_denied(policy: &PluginProvenancePolicy, licenses: &PluginLicenseSummary) -> bool {
    licenses.declared_licenses.iter().any(|license| {
        policy
            .denied_licenses
            .iter()
            .any(|denied| denied.eq_ignore_ascii_case(license))
            || (!policy.allowed_licenses.is_empty()
                && !policy
                    .allowed_licenses
                    .iter()
                    .any(|allowed| allowed.eq_ignore_ascii_case(license)))
    })
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "scan freshness compares owned policy and evidence values through non-const equality APIs"
    )
)]
fn vulnerability_scan_is_stale(
    policy: &PluginProvenancePolicy,
    scan: &PluginVulnerabilityScan,
) -> bool {
    if scan.state == PluginVulnerabilityScanState::Stale {
        return true;
    }
    if let (Some(age_days), Some(max_age_days)) = (scan.scan_age_days, policy.max_scan_age_days) {
        return age_days > max_age_days;
    }
    false
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "BLAKE3 hex validation uses character iteration unavailable through stable const APIs"
    )
)]
fn is_blake3_hex(value: &str) -> bool {
    value.len() == PROVENANCE_BLAKE3_HEX_BYTES
        && value.chars().all(|character| character.is_ascii_hexdigit())
}

fn provenance_accepted() -> PluginProvenanceDecision {
    PluginProvenanceDecision {
        state: PluginProvenanceDecisionState::Accepted,
        admitted: true,
        diagnostics: Vec::new(),
    }
}

fn provenance_denied(state: PluginProvenanceDecisionState) -> PluginProvenanceDecision {
    let (code, message, next_step) = provenance_diagnostic_text(state);
    PluginProvenanceDecision {
        state,
        admitted: false,
        diagnostics: vec![PluginProvenanceDiagnostic {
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
        reason = "new provenance states must fail compilation until stable admission guidance is defined"
    )
)]
const fn provenance_diagnostic_text(
    state: PluginProvenanceDecisionState,
) -> (&'static str, &'static str, &'static str) {
    match state {
        PluginProvenanceDecisionState::Missing => (
            "plugin_provenance_missing",
            "plugin provenance and SBOM evidence are required",
            "attach source, build, license, dependency, scan, and attestation evidence",
        ),
        PluginProvenanceDecisionState::Malformed => (
            "plugin_provenance_malformed",
            "plugin provenance or SBOM evidence is malformed",
            "regenerate complete provenance and SBOM metadata before promotion",
        ),
        PluginProvenanceDecisionState::LicenseDenied => (
            "plugin_provenance_license_denied",
            "plugin SBOM includes a denied or unallowed license",
            "review dependency licenses or update provenance policy",
        ),
        PluginProvenanceDecisionState::ScanStale => (
            "plugin_provenance_scan_stale",
            "plugin vulnerability scan evidence is stale",
            "refresh vulnerability scan evidence before promotion",
        ),
        PluginProvenanceDecisionState::VulnerabilityDenied => (
            "plugin_provenance_vulnerability_denied",
            "plugin vulnerability scan found denied vulnerabilities",
            "fix or waive vulnerabilities through policy review before promotion",
        ),
        PluginProvenanceDecisionState::ReproducibilityDenied => (
            "plugin_provenance_reproducibility_denied",
            "plugin build reproducibility evidence is required",
            "provide reproducible-build evidence before promotion",
        ),
        PluginProvenanceDecisionState::Accepted => (
            "plugin_provenance_unexpected_accept_diagnostic",
            "accepted provenance unexpectedly requested a diagnostic",
            "report the provenance policy mismatch",
        ),
    }
}
