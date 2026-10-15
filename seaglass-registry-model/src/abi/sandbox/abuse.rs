/// Adversarial sandbox abuse classes that every runtime promotion rail must cover.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum PluginSandboxAbuseClass {
    Filesystem,
    Network,
    Environment,
    Clock,
    Cache,
    OversizedPayload,
    CommandDepth,
    Memory,
    CpuFuel,
    Panic,
    DiagnosticFlood,
    LogFlood,
    MalformedOutput,
}

/// Expected sandbox outcome for one abuse fixture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginSandboxExpectedOutcome {
    DeniedBeforeExecution,
    ContainedByBudget,
    SanitizedDiagnostic,
}

/// Deterministic abuse fixture metadata.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginSandboxAbuseFixture {
    pub class: PluginSandboxAbuseClass,
    pub fixture_id: String,
    pub requested_capability: Option<ProviderCapability>,
    pub expected_outcome: PluginSandboxExpectedOutcome,
    pub diagnostic_code: String,
    pub deterministic: bool,
    pub live_gated: bool,
    pub sample_output: String,
}

/// Abuse rail diagnostic.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginSandboxAbuseDiagnostic {
    pub code: String,
    pub message: String,
    pub next_step: String,
}

/// Abuse rail validation result.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginSandboxAbuseValidation {
    pub accepted: bool,
    pub diagnostics: Vec<PluginSandboxAbuseDiagnostic>,
}

/// Runtime phase promotion evidence for sandbox coverage.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginSandboxPromotionEvidence {
    pub phase_name: String,
    pub target_state: PluginCompatibilitySupportState,
    pub fixtures: Vec<PluginSandboxAbuseFixture>,
    pub rail_passed: bool,
}

/// Promotion rail decision.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginSandboxPromotionDecision {
    pub admitted: bool,
    pub diagnostics: Vec<PluginSandboxAbuseDiagnostic>,
}

/// Required abuse classes for dynamic/runtime sandbox promotion.
pub fn required_plugin_sandbox_abuse_classes() -> Vec<PluginSandboxAbuseClass> {
    vec![
        PluginSandboxAbuseClass::Filesystem,
        PluginSandboxAbuseClass::Network,
        PluginSandboxAbuseClass::Environment,
        PluginSandboxAbuseClass::Clock,
        PluginSandboxAbuseClass::Cache,
        PluginSandboxAbuseClass::OversizedPayload,
        PluginSandboxAbuseClass::CommandDepth,
        PluginSandboxAbuseClass::Memory,
        PluginSandboxAbuseClass::CpuFuel,
        PluginSandboxAbuseClass::Panic,
        PluginSandboxAbuseClass::DiagnosticFlood,
        PluginSandboxAbuseClass::LogFlood,
        PluginSandboxAbuseClass::MalformedOutput,
    ]
}

/// Validate deterministic abuse fixtures and redaction-safe diagnostics.
pub fn validate_plugin_sandbox_abuse_fixtures(
    fixtures: &[PluginSandboxAbuseFixture],
) -> PluginSandboxAbuseValidation {
    let mut diagnostics = Vec::new();
    for required in required_plugin_sandbox_abuse_classes() {
        if !fixtures.iter().any(|fixture| fixture.class == required) {
            diagnostics.push(sandbox_abuse_diagnostic(
                "plugin_sandbox_abuse_missing_class",
                "sandbox abuse fixture coverage is missing a required abuse class",
                "add a deterministic fixture for every required abuse class",
            ));
        }
    }
    for fixture in fixtures {
        if fixture.fixture_id.trim().is_empty() || fixture.diagnostic_code.trim().is_empty() {
            diagnostics.push(sandbox_abuse_diagnostic(
                "plugin_sandbox_abuse_malformed_fixture",
                "sandbox abuse fixture is missing fixture identity or diagnostic code",
                "provide stable fixture IDs and diagnostic codes",
            ));
        }
        if !fixture.deterministic && !fixture.live_gated {
            diagnostics.push(sandbox_abuse_diagnostic(
                "plugin_sandbox_abuse_nondeterministic_fixture",
                "sandbox abuse fixture is nondeterministic without a live gate",
                "mark live-only fixtures explicitly or make the fixture deterministic",
            ));
        }
        if fixture.expected_outcome == PluginSandboxExpectedOutcome::DeniedBeforeExecution
            && fixture.requested_capability.is_none()
        {
            diagnostics.push(sandbox_abuse_diagnostic(
                "plugin_sandbox_abuse_missing_capability",
                "pre-execution denial fixture lacks requested capability metadata",
                "declare the requested authority for pre-execution denial fixtures",
            ));
        }
        if render_sandbox_abuse_diagnostic(fixture).contains(&fixture.sample_output) {
            diagnostics.push(sandbox_abuse_diagnostic(
                "plugin_sandbox_abuse_output_leak",
                "sandbox abuse diagnostic leaks raw fixture output",
                "redact payload, endpoint, and secret-shaped output before rendering",
            ));
        }
    }
    PluginSandboxAbuseValidation {
        accepted: diagnostics.is_empty(),
        diagnostics,
    }
}

/// Gate promotion from staged/future to supported on a passing abuse rail.
pub fn evaluate_plugin_sandbox_promotion(
    evidence: &PluginSandboxPromotionEvidence,
) -> PluginSandboxPromotionDecision {
    let validation = validate_plugin_sandbox_abuse_fixtures(&evidence.fixtures);
    if evidence.target_state == PluginCompatibilitySupportState::Supported
        && (!validation.accepted || !evidence.rail_passed)
    {
        let mut diagnostics = validation.diagnostics;
        if !evidence.rail_passed {
            diagnostics.push(sandbox_abuse_diagnostic(
                "plugin_sandbox_abuse_rail_failed",
                "sandbox abuse rail has not passed for runtime promotion",
                "run and pass the sandbox abuse rail before promoting the runtime phase",
            ));
        }
        return PluginSandboxPromotionDecision {
            admitted: false,
            diagnostics,
        };
    }
    PluginSandboxPromotionDecision {
        admitted: validation.accepted,
        diagnostics: validation.diagnostics,
    }
}

/// Render one redaction-safe abuse diagnostic line.
pub fn render_sandbox_abuse_diagnostic(fixture: &PluginSandboxAbuseFixture) -> String {
    let redacted_output = redact_plugin_sensitive_value(&fixture.sample_output).value;
    format!(
        "sandbox_abuse class={:?} fixture={} code={} output={}",
        fixture.class,
        redaction_safe_observability_label(&fixture.fixture_id),
        redaction_safe_observability_label(&fixture.diagnostic_code),
        redacted_output
    )
}

fn sandbox_abuse_diagnostic(
    code: &str,
    message: &str,
    next_step: &str,
) -> PluginSandboxAbuseDiagnostic {
    PluginSandboxAbuseDiagnostic {
        code: code.to_string(),
        message: message.to_string(),
        next_step: next_step.to_string(),
    }
}
