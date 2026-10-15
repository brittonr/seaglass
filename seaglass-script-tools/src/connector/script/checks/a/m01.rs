use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EvidenceEligibility {
    eligible: bool,
}

impl EvidenceEligibility {
    pub fn new(eligible: bool) -> Self {
        Self { eligible }
    }

    pub fn is_eligible(self) -> bool {
        self.eligible
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SupportLabel {
    supported: bool,
}

impl SupportLabel {
    pub fn new(supported: bool) -> Self {
        Self { supported }
    }

    pub fn from_transition(
        connector_id: &str,
        catalog_gate: &serde_json::Map<String, serde_json::Value>,
        checker_status: Option<&str>,
    ) -> Self {
        let has_transition_change = catalog_gate
            .get("required_openspec")
            .and_then(serde_json::Value::as_str)
            == support_transition_change(connector_id);
        Self::new(
            boolm(catalog_gate, "production_supported")
                && checker_status == Some(ACCEPTED_CHECKER_STATUS)
                && has_transition_change,
        )
    }

    pub fn is_supported(self) -> bool {
        self.supported
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PublicProductionReadiness {
    ready: bool,
    status: &'static str,
}

impl PublicProductionReadiness {
    pub fn fail_closed() -> Self {
        Self {
            ready: false,
            status: PUBLIC_PRODUCTION_UNSUPPORTED_STATUS,
        }
    }

    pub fn try_new(connector_id: &str, ready: bool) -> Result<Self> {
        if ready {
            return fail(format!(
                "{connector_id} connector state must not mark public-production ready"
            ));
        }
        Ok(Self::fail_closed())
    }

    pub fn is_ready(self) -> bool {
        self.ready
    }

    pub fn status(self) -> &'static str {
        self.status
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadinessFlags {
    pub evidence_eligible: bool,
    pub support_label: bool,
    pub public_production_ready: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadinessState {
    evidence: EvidenceEligibility,
    support_label: SupportLabel,
    public_production: PublicProductionReadiness,
}

impl ReadinessState {
    pub fn try_new(
        connector_id: &str,
        evidence: EvidenceEligibility,
        support_label: SupportLabel,
        public_production: PublicProductionReadiness,
    ) -> Result<Self> {
        if support_label.is_supported() && !evidence.is_eligible() {
            return fail(format!(
                "{connector_id} connector support label requires evidence eligibility"
            ));
        }
        Ok(Self {
            evidence,
            support_label,
            public_production,
        })
    }

    pub fn from_flags(connector_id: &str, flags: ReadinessFlags) -> Result<Self> {
        Self::try_new(
            connector_id,
            EvidenceEligibility::new(flags.evidence_eligible),
            SupportLabel::new(flags.support_label),
            PublicProductionReadiness::try_new(connector_id, flags.public_production_ready)?,
        )
    }

    pub fn evidence_eligible(self) -> bool {
        self.evidence.is_eligible()
    }

    pub fn support_label(self) -> bool {
        self.support_label.is_supported()
    }

    pub fn public_production_ready(self) -> bool {
        self.public_production.is_ready()
    }

    pub fn public_production_status(self) -> &'static str {
        self.public_production.status()
    }

    pub fn state_boundaries_json(self) -> serde_json::Value {
        serde_json::json!({
            "evidence_eligible": self.evidence_eligible(),
            "connector_support_label": self.support_label(),
            "public_production_ready": self.public_production_ready(),
            "public_production_status": self.public_production_status(),
            "separation": "connector-local support only; public-production requires a separate promotion gate"
        })
    }
}

pub fn readiness_state(connector_id: &str, flags: ReadinessFlags) -> Result<ReadinessState> {
    ReadinessState::from_flags(connector_id, flags)
}

pub fn catalog_connectors(catalog: &serde_json::Value) -> Result<Vec<serde_json::Value>> {
    crate::connector_catalog_checks::connectors(catalog)
}
