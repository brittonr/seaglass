/// Dynamic plugin loading phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginDynamicLoadingPhase {
    DeclarativePlanProvider,
    SandboxedRuntimeAdapter,
    MaterializedProvider,
    SourceProvider,
    SinkProvider,
    MarketplaceInstall,
}

/// Operator-visible phase support label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginDynamicPhaseStatus {
    Shipped,
    Staged,
    Denied,
    Unsupported,
    Future,
}

/// Prerequisite evidence for a dynamic loading phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginDynamicPhaseEvidence {
    pub trust: bool,
    pub policy: bool,
    pub sandbox: bool,
    pub budget: bool,
    pub receipt: bool,
    pub compatibility: bool,
}

/// Phase definition used by docs, status, and admission.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginDynamicPhaseDefinition {
    pub phase: PluginDynamicLoadingPhase,
    pub status: PluginDynamicPhaseStatus,
    pub allowed_product_kinds: Vec<ProductKind>,
    pub required_capabilities: Vec<ProviderCapability>,
    pub requires_sandbox: bool,
}

/// Phase admission request from a loader shell before artifact I/O.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginDynamicPhaseRequest {
    pub phase: PluginDynamicLoadingPhase,
    pub product_kind: ProductKind,
    pub requested_capabilities: Vec<ProviderCapability>,
    pub evidence: PluginDynamicPhaseEvidence,
    pub artifact_already_opened: bool,
}

/// Dynamic phase admission diagnostic.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginDynamicPhaseDiagnostic {
    pub code: String,
    pub message: String,
    pub next_step: String,
}

/// Dynamic phase admission decision.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginDynamicPhaseDecision {
    pub admitted: bool,
    pub status: PluginDynamicPhaseStatus,
    pub diagnostics: Vec<PluginDynamicPhaseDiagnostic>,
}

/// Built-in dynamic phase definitions.
pub fn plugin_dynamic_phase_definitions() -> Vec<PluginDynamicPhaseDefinition> {
    vec![
        PluginDynamicPhaseDefinition {
            phase: PluginDynamicLoadingPhase::DeclarativePlanProvider,
            status: PluginDynamicPhaseStatus::Shipped,
            allowed_product_kinds: vec![ProductKind::DeclarativeTransformPlanProvider],
            required_capabilities: vec![ProviderCapability::PureTransformPlan],
            requires_sandbox: false,
        },
        PluginDynamicPhaseDefinition {
            phase: PluginDynamicLoadingPhase::SandboxedRuntimeAdapter,
            status: PluginDynamicPhaseStatus::Staged,
            allowed_product_kinds: vec![ProductKind::DeclarativeTransformPlanProvider],
            required_capabilities: vec![ProviderCapability::PureTransformPlan],
            requires_sandbox: true,
        },
        PluginDynamicPhaseDefinition {
            phase: PluginDynamicLoadingPhase::MaterializedProvider,
            status: PluginDynamicPhaseStatus::Staged,
            allowed_product_kinds: vec![ProductKind::MaterializedDataProvider],
            required_capabilities: vec![ProviderCapability::MaterializedRun],
            requires_sandbox: true,
        },
        PluginDynamicPhaseDefinition {
            phase: PluginDynamicLoadingPhase::SourceProvider,
            status: PluginDynamicPhaseStatus::Staged,
            allowed_product_kinds: vec![ProductKind::SourceProvider],
            required_capabilities: vec![ProviderCapability::SourceRead],
            requires_sandbox: true,
        },
        PluginDynamicPhaseDefinition {
            phase: PluginDynamicLoadingPhase::SinkProvider,
            status: PluginDynamicPhaseStatus::Staged,
            allowed_product_kinds: vec![ProductKind::SinkProvider],
            required_capabilities: vec![ProviderCapability::SinkWrite],
            requires_sandbox: true,
        },
        PluginDynamicPhaseDefinition {
            phase: PluginDynamicLoadingPhase::MarketplaceInstall,
            status: PluginDynamicPhaseStatus::Future,
            allowed_product_kinds: Vec::new(),
            required_capabilities: Vec::new(),
            requires_sandbox: true,
        },
    ]
}

/// Evaluate a loader phase before artifact open or runtime startup.
pub fn evaluate_plugin_dynamic_phase(
    request: &PluginDynamicPhaseRequest,
) -> PluginDynamicPhaseDecision {
    let Some(definition) = plugin_dynamic_phase_definitions()
        .into_iter()
        .find(|definition| definition.phase == request.phase)
    else {
        return dynamic_phase_denied(
            PluginDynamicPhaseStatus::Unsupported,
            "plugin_dynamic_phase_unknown",
            "dynamic loading phase is unknown",
            "deny loading until the phase is defined",
        );
    };
    let mut diagnostics = Vec::new();
    if request.artifact_already_opened {
        diagnostics.push(dynamic_phase_diagnostic(
            "plugin_dynamic_phase_preload_violation",
            "dynamic loader opened an artifact before phase admission",
            "call the pure phase gate before artifact open or runtime startup",
        ));
    }
    if !matches!(definition.status, PluginDynamicPhaseStatus::Shipped) {
        diagnostics.push(dynamic_phase_diagnostic(
            "plugin_dynamic_phase_not_shipped",
            "dynamic loading phase is not shipped",
            "keep the phase staged, denied, unsupported, or future until prerequisites pass",
        ));
    }
    if !definition
        .allowed_product_kinds
        .contains(&request.product_kind)
    {
        diagnostics.push(dynamic_phase_diagnostic(
            "plugin_dynamic_phase_product_denied",
            "dynamic loading phase denies the requested product kind",
            "select a phase that explicitly allows the product kind",
        ));
    }
    for capability in &definition.required_capabilities {
        if !request.requested_capabilities.contains(capability) {
            diagnostics.push(dynamic_phase_diagnostic(
                "plugin_dynamic_phase_capability_missing",
                "dynamic loading phase is missing required capability evidence",
                "provide the required capability grant before admission",
            ));
        }
    }
    append_missing_phase_evidence(&definition, request.evidence, &mut diagnostics);
    PluginDynamicPhaseDecision {
        admitted: diagnostics.is_empty(),
        status: definition.status,
        diagnostics,
    }
}

/// Render stable status rows for docs/UI without overclaiming dynamic support.
pub fn render_plugin_dynamic_phase_status_rows() -> Vec<Vec<String>> {
    plugin_dynamic_phase_definitions()
        .into_iter()
        .map(|definition| {
            vec![
                format!("{:?}", definition.phase),
                format!("{:?}", definition.status).to_ascii_lowercase(),
                definition
                    .allowed_product_kinds
                    .iter()
                    .map(|kind| kind.canonical_name())
                    .collect::<Vec<_>>()
                    .join(","),
            ]
        })
        .collect()
}

fn append_missing_phase_evidence(
    definition: &PluginDynamicPhaseDefinition,
    evidence: PluginDynamicPhaseEvidence,
    diagnostics: &mut Vec<PluginDynamicPhaseDiagnostic>,
) {
    if !evidence.trust {
        diagnostics.push(missing_phase_evidence("trust"));
    }
    if !evidence.policy {
        diagnostics.push(missing_phase_evidence("policy"));
    }
    if definition.requires_sandbox && !evidence.sandbox {
        diagnostics.push(missing_phase_evidence("sandbox"));
    }
    if !evidence.budget {
        diagnostics.push(missing_phase_evidence("budget"));
    }
    if !evidence.receipt {
        diagnostics.push(missing_phase_evidence("receipt"));
    }
    if !evidence.compatibility {
        diagnostics.push(missing_phase_evidence("compatibility"));
    }
}

fn missing_phase_evidence(class: &str) -> PluginDynamicPhaseDiagnostic {
    dynamic_phase_diagnostic(
        "plugin_dynamic_phase_missing_evidence",
        &format!("dynamic loading phase is missing {class} evidence"),
        "collect trust, policy, sandbox, budget, receipt, and compatibility evidence before loading",
    )
}

fn dynamic_phase_denied(
    status: PluginDynamicPhaseStatus,
    code: &str,
    message: &str,
    next_step: &str,
) -> PluginDynamicPhaseDecision {
    PluginDynamicPhaseDecision {
        admitted: false,
        status,
        diagnostics: vec![dynamic_phase_diagnostic(code, message, next_step)],
    }
}

fn dynamic_phase_diagnostic(
    code: &str,
    message: &str,
    next_step: &str,
) -> PluginDynamicPhaseDiagnostic {
    PluginDynamicPhaseDiagnostic {
        code: code.to_string(),
        message: message.to_string(),
        next_step: next_step.to_string(),
    }
}
