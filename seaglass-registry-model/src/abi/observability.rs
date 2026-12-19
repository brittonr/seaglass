const OBSERVABILITY_LABEL_MAX_CHARS: usize = 80;
const OBSERVABILITY_HASH_PREFIX_CHARS: usize = 16;

/// Stable plugin observability event kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginObservabilityEventKind {
    AdmissionRequested,
    AdmissionAccepted,
    AdmissionDenied,
    TrustFailure,
    CapabilityDenied,
    RuntimeStarted,
    RuntimeFinished,
    RuntimeFailed,
    BudgetExhausted,
    AdapterHealth,
    ReceiptEmitted,
    CacheDecision,
    StatusSnapshot,
}

/// Low-cardinality metric/log labels safe for plugin observability sinks.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginObservabilityLabels {
    pub provider_name: String,
    pub product_kind: String,
    pub operation: Option<String>,
    pub capability_risk_class: Option<String>,
    pub decision_code: Option<String>,
    pub support_status: String,
}

/// Outcome attached to an observability event.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginObservabilityOutcome {
    pub success: bool,
    pub next_step: Option<String>,
}

/// Redaction-safe event for logs, metrics, status, and receipts.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginObservabilityEvent {
    pub kind: PluginObservabilityEventKind,
    pub labels: PluginObservabilityLabels,
    pub summary: String,
    pub outcome: PluginObservabilityOutcome,
    pub evidence_refs: Vec<String>,
}

/// Pure event-construction input from host-owned facts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PluginObservabilityFacts<'a> {
    pub record: &'a PluginInstallRecord,
    pub kind: PluginObservabilityEventKind,
    pub operation: Option<&'a str>,
    pub capability: Option<ProviderCapability>,
    pub decision_code: Option<&'a str>,
    pub summary: &'a str,
    pub next_step: Option<&'a str>,
    pub evidence_refs: &'a [&'a str],
    pub success: bool,
}

/// Redaction-safe status summary derived from recent events.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginObservabilityStatusSummary {
    pub provider_name: String,
    pub last_success: Option<PluginObservabilityEventKind>,
    pub last_failure: Option<PluginObservabilityEventKind>,
    pub denied_capability_risk_class: Option<String>,
    pub budget_exhausted: Option<String>,
    pub adapter_health: Option<String>,
    pub receipt: Option<String>,
    pub cache: Option<String>,
    pub next_step: Option<String>,
}

/// Construct a redaction-safe observability event without publishing it.
pub fn build_plugin_observability_event(
    facts: PluginObservabilityFacts<'_>,
) -> PluginObservabilityEvent {
    PluginObservabilityEvent {
        kind: facts.kind,
        labels: PluginObservabilityLabels {
            provider_name: redaction_safe_observability_label(&facts.record.provider_name),
            product_kind: facts.record.product_kind.canonical_name().to_string(),
            operation: facts.operation.map(redaction_safe_observability_label),
            capability_risk_class: facts.capability.map(observability_capability_risk_class),
            decision_code: facts.decision_code.map(redaction_safe_observability_label),
            support_status: observability_support_status(facts.record.support_status).to_string(),
        },
        summary: redaction_safe_observability_text(facts.summary),
        outcome: PluginObservabilityOutcome {
            success: facts.success,
            next_step: facts.next_step.map(redaction_safe_observability_text),
        },
        evidence_refs: facts
            .evidence_refs
            .iter()
            .map(|reference| redaction_safe_observability_label(reference))
            .collect(),
    }
}

/// Redact one metric/log label while keeping deterministic correlation.
pub fn redaction_safe_observability_label(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return "unknown".to_string();
    }
    if label_requires_redaction(trimmed) {
        return format!("redacted:{}", observability_hash_prefix(trimmed));
    }
    trimmed.to_string()
}

/// Redact sensitive-looking terms from status/log text.
pub fn redaction_safe_observability_text(text: &str) -> String {
    text.split_whitespace()
        .map(redaction_safe_observability_term)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Summarize recent plugin events for operator status output.
pub fn summarize_plugin_observability(
    provider_name: &str,
    events: &[PluginObservabilityEvent],
) -> PluginObservabilityStatusSummary {
    let mut summary = PluginObservabilityStatusSummary {
        provider_name: redaction_safe_observability_label(provider_name),
        last_success: None,
        last_failure: None,
        denied_capability_risk_class: None,
        budget_exhausted: None,
        adapter_health: None,
        receipt: None,
        cache: None,
        next_step: None,
    };
    for event in events {
        if event.outcome.success {
            summary.last_success = Some(event.kind);
        } else {
            summary.last_failure = Some(event.kind);
            if let Some(next_step) = &event.outcome.next_step {
                summary.next_step = Some(next_step.clone());
            }
        }
        match event.kind {
            PluginObservabilityEventKind::CapabilityDenied => {
                summary.denied_capability_risk_class = event.labels.capability_risk_class.clone();
            }
            PluginObservabilityEventKind::BudgetExhausted => {
                summary.budget_exhausted = Some(event.summary.clone());
            }
            PluginObservabilityEventKind::AdapterHealth => {
                summary.adapter_health = Some(event.summary.clone());
            }
            PluginObservabilityEventKind::ReceiptEmitted => {
                summary.receipt = event.evidence_refs.first().cloned();
            }
            PluginObservabilityEventKind::CacheDecision => {
                summary.cache = event.labels.decision_code.clone();
            }
            _ => {}
        }
    }
    summary
}

fn redaction_safe_observability_term(value: &str) -> String {
    if label_requires_redaction(value) {
        return format!("[redacted:{}]", observability_hash_prefix(value));
    }
    value.to_string()
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "redaction classification normalizes and searches owned text through non-const string APIs"
    )
)]
fn label_requires_redaction(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    value.len() > OBSERVABILITY_LABEL_MAX_CHARS
        || lower.contains("://")
        || lower.contains("password")
        || lower.contains("passwd")
        || lower.contains("secret")
        || lower.contains("token")
        || lower.contains("credential")
        || lower.contains("authorization")
        || lower.contains("bearer")
        || lower.contains("api_key")
        || lower.contains("apikey")
        || lower.contains("payload")
        || lower.contains("endpoint")
        || value.contains('{')
        || value.contains('}')
        || value.contains('@')
}

fn observability_hash_prefix(value: &str) -> String {
    blake3::hash(value.as_bytes()).to_hex().to_string()[..OBSERVABILITY_HASH_PREFIX_CHARS]
        .to_string()
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "risk labels allocate owned output and new capabilities require explicit authority classification"
    )
)]
fn observability_capability_risk_class(capability: ProviderCapability) -> String {
    match capability {
        ProviderCapability::PureTransformPlan
        | ProviderCapability::ScalarUdf
        | ProviderCapability::BatchUdf => "no_authority".to_string(),
        ProviderCapability::MaterializedRun
        | ProviderCapability::TransformExecute
        | ProviderCapability::ChunkedStreaming
        | ProviderCapability::TrustedNativeExecutor
        | ProviderCapability::CacheRead
        | ProviderCapability::CacheWrite
        | ProviderCapability::TransactionalWrite => "data_authority".to_string(),
        ProviderCapability::SourceRead | ProviderCapability::SinkWrite => {
            "external_io_authority".to_string()
        }
        ProviderCapability::FilesystemRead
        | ProviderCapability::FilesystemWrite
        | ProviderCapability::ProcessSpawn
        | ProviderCapability::Network => "ambient_io_authority".to_string(),
        ProviderCapability::CredentialRef => "credential_authority".to_string(),
        ProviderCapability::Clock => "ambient_time_authority".to_string(),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new support states must fail compilation until their stable observability label is defined"
    )
)]
const fn observability_support_status(status: ProductSupportStatus) -> &'static str {
    match status {
        ProductSupportStatus::Shipped => "shipped",
        ProductSupportStatus::Staged => "staged",
        ProductSupportStatus::Draft => "draft",
        ProductSupportStatus::CompatibilityOnly => "compatibility_only",
        ProductSupportStatus::Unsupported => "unsupported",
    }
}
