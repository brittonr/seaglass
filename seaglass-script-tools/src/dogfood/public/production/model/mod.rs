#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub evidence_family_count: usize,
    pub non_promoting_gate_count: usize,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("failed to read {path}: {source}")]
    ReadFile {
        path: &'static str,
        source: std::io::Error,
    },
    #[error("failed to parse {path}: {source}")]
    ParseJson {
        path: &'static str,
        source: serde_json::Error,
    },
    #[error("missing public-production profile")]
    MissingProfile,
    #[error("public-production profile must remain unsupported-fail-closed")]
    ProfileStatus,
    #[error("public-production must not be required by default")]
    ProfileRequiredByDefault,
    #[error("public-production must not expose a passable promotion gate")]
    ProfileGate,
    #[error("public-production must cite this blocker gate")]
    ProfileBlockerGate,
    #[error("public-production profile blocker artifacts mismatch: {actual:?}")]
    ProfileBlockerArtifacts { actual: Vec<String> },
    #[error("missing public-production JSON checklist")]
    MissingChecklistJson,
    #[error("missing public-production Markdown checklist")]
    MissingChecklistDoc,
    #[error("public-production checklist profile mismatch")]
    ChecklistProfile,
    #[error("public-production checklist must remain unsupported-fail-closed")]
    ChecklistStatus,
    #[error("public-production checklist must be explicitly non-promoting")]
    ChecklistNonPromoting,
    #[error("public-production checklist evidence status must be not-ready")]
    ChecklistEvidenceStatus,
    #[error("public-production receipt requirements mismatch: {actual:?}")]
    ReceiptRequirements { actual: Vec<String> },
    #[error("public-production required artifact fields mismatch: {actual:?}")]
    RequiredArtifactFields { actual: Vec<String> },
    #[error("public-production checklist evidence_families must be a list")]
    EvidenceFamiliesType,
    #[error("public-production checklist evidence family mismatch: {actual:?}")]
    EvidenceFamilyIds { actual: Vec<String> },
    #[error("public-production evidence family must remain not-ready: {id}")]
    EvidenceFamilyStatus { id: String },
    #[error("public-production evidence family missing description: {id}")]
    EvidenceFamilyDescription { id: String },
    #[error("public-production evidence family artifact fields mismatch: {id}")]
    EvidenceFamilyArtifactFields { id: String },
    #[error("missing public-production receipt fixture")]
    MissingReceiptFixture,
    #[error("public-production receipts profile mismatch")]
    ReceiptProfile,
    #[error("public-production receipts must target one environment")]
    ReceiptEnvironment,
    #[error("public-production receipts must target one revision")]
    ReceiptRevision,
    #[error("public-production receipt family mismatch: {actual:?}")]
    ReceiptFamilyIds { actual: Vec<String> },
    #[error("public-production receipt must be passing: {id}")]
    ReceiptStatus { id: String },
    #[error("public-production receipt is stale or outside promotion window: {id}")]
    ReceiptFreshness { id: String },
    #[error("public-production receipt missing required field {field}: {id}")]
    ReceiptField { id: String, field: &'static str },
    #[error("{name} must state public production boundary")]
    MissingPublicProductionText { name: &'static str },
    #[error("{name} must preserve non-production/fail-closed wording")]
    MissingFailClosedText { name: &'static str },
    #[error("release rail summary scope must not imply production")]
    ReleaseRailScope,
    #[error("public-production docs must preserve non-promotion context for {gate}")]
    MissingNonPromotionContext { gate: &'static str },
    #[error("production boundary docs missing required reference: {reference}")]
    MissingRequiredReference { reference: &'static str },
    #[error("missing release connector support scope doc")]
    MissingReleaseConnectorScopeDoc,
    #[error("release connector support scope missing marker: {marker}")]
    MissingReleaseConnectorScopeMarker { marker: &'static str },
    #[error("release connector support scope contains forbidden marker: {marker}")]
    ForbiddenReleaseConnectorScopeMarker { marker: &'static str },
    #[error("missing public-production readiness plan artifact: {path}")]
    MissingReadinessPlanArtifact { path: &'static str },
    #[error("public-production readiness plan missing marker: {marker}")]
    MissingReadinessPlanMarker { marker: &'static str },
    #[error("public-production readiness plan contains forbidden marker: {marker}")]
    ForbiddenReadinessPlanMarker { marker: &'static str },
    #[error("public-production readiness plan parity missing marker {marker} in {surface}")]
    ReadinessPlanParityMismatch {
        marker: &'static str,
        surface: &'static str,
    },
    #[error("missing public-production support/SLA policy evidence")]
    MissingSupportPolicyEvidence,
    #[error("public-production support/SLA policy evidence mismatch: {field}")]
    SupportPolicyEvidenceField { field: &'static str },
    #[error("missing public-production deployment topology evidence")]
    MissingDeploymentTopologyEvidence,
    #[error("public-production deployment topology evidence mismatch: {field}")]
    DeploymentTopologyEvidenceField { field: &'static str },
    #[error("missing public-production deployment topology intake artifact: {path}")]
    MissingDeploymentTopologyIntakeArtifact { path: &'static str },
    #[error("public-production deployment topology intake missing marker: {marker}")]
    MissingDeploymentTopologyIntakeMarker { marker: &'static str },
    #[error("public-production deployment topology intake contains forbidden marker: {marker}")]
    ForbiddenDeploymentTopologyIntakeMarker { marker: &'static str },
    #[error("missing public-production trust boundaries evidence")]
    MissingTrustBoundariesEvidence,
    #[error("public-production trust boundaries evidence mismatch: {field}")]
    TrustBoundariesEvidenceField { field: &'static str },
    #[error("missing public-production trust boundaries intake artifact: {path}")]
    MissingTrustBoundariesIntakeArtifact { path: &'static str },
    #[error("public-production trust boundaries intake missing marker: {marker}")]
    MissingTrustBoundariesIntakeMarker { marker: &'static str },
    #[error("public-production trust boundaries intake contains forbidden marker: {marker}")]
    ForbiddenTrustBoundariesIntakeMarker { marker: &'static str },
    #[error("missing public-production security/privacy review evidence")]
    MissingSecurityPrivacyEvidence,
    #[error("public-production security/privacy review evidence mismatch: {field}")]
    SecurityPrivacyEvidenceField { field: &'static str },
    #[error("missing public-production observability evidence")]
    MissingObservabilityEvidence,
    #[error("public-production observability evidence mismatch: {field}")]
    ObservabilityEvidenceField { field: &'static str },
    #[error("missing public-production incident ownership evidence")]
    MissingIncidentOwnershipEvidence,
    #[error("public-production incident ownership evidence mismatch: {field}")]
    IncidentOwnershipEvidenceField { field: &'static str },
    #[error("missing public-production backup/restore/DR evidence")]
    MissingBackupRestoreDrEvidence,
    #[error("public-production backup/restore/DR evidence mismatch: {field}")]
    BackupRestoreDrEvidenceField { field: &'static str },
    #[error("missing public-production rollback/upgrade/migration evidence")]
    MissingRollbackUpgradeMigrationsEvidence,
    #[error("public-production rollback/upgrade/migration evidence mismatch: {field}")]
    RollbackUpgradeMigrationsEvidenceField { field: &'static str },
    #[error("missing public-production capacity/performance/load evidence")]
    MissingCapacityPerformanceLoadEvidence,
    #[error("public-production capacity/performance/load evidence mismatch: {field}")]
    CapacityPerformanceLoadEvidenceField { field: &'static str },
    #[error("missing public-production release criteria evidence")]
    MissingReleaseCriteriaEvidence,
    #[error("public-production release criteria evidence mismatch: {field}")]
    ReleaseCriteriaEvidenceField { field: &'static str },
    #[error("missing public-production customer support handoff evidence")]
    MissingCustomerSupportHandoffEvidence,
    #[error("public-production customer support handoff evidence mismatch: {field}")]
    CustomerSupportHandoffEvidenceField { field: &'static str },
}

pub type Result<T> = std::result::Result<T, Error>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_holds_counts() {
        let check_result = Report {
            evidence_family_count: 1,
            non_promoting_gate_count: 1,
        };

        assert_eq!(check_result.evidence_family_count, 1);
        assert_eq!(check_result.non_promoting_gate_count, 1);
    }

    #[test]
    fn error_formats_missing_profile() {
        let error = Error::MissingProfile;

        assert_eq!(error.to_string(), "missing public-production profile");
    }
}
