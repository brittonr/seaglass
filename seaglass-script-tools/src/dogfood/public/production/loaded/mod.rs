use super::*;

pub(super) struct FamilyInputs<'a> {
    pub(super) support_policy: &'a serde_json::Value,
    pub(super) deployment_topology: &'a serde_json::Value,
    pub(super) deployment_topology_intake: &'a str,
    pub(super) trust_boundaries: &'a serde_json::Value,
    pub(super) trust_boundaries_intake: &'a str,
    pub(super) security_privacy: &'a serde_json::Value,
    pub(super) observability: &'a serde_json::Value,
    pub(super) incident_ownership: &'a serde_json::Value,
    pub(super) backup_restore_dr: &'a serde_json::Value,
    pub(super) rollback_upgrade_migrations: &'a serde_json::Value,
    pub(super) capacity_performance_load: &'a serde_json::Value,
    pub(super) release_criteria: &'a serde_json::Value,
    pub(super) customer_support_handoff: &'a serde_json::Value,
}

pub(super) struct ViewInputs<'a> {
    pub(super) readiness: &'a str,
    pub(super) support: &'a str,
    pub(super) release_connector_scope: &'a str,
    pub(super) readiness_plan_doc: &'a str,
    pub(super) readiness_plan_nickel: &'a str,
    pub(super) release_contract: &'a str,
    pub(super) checklist_doc: &'a str,
    pub(super) checklist: &'a serde_json::Value,
}

pub(super) struct FamilySources {
    pub(super) support_policy: serde_json::Value,
    pub(super) deployment_topology: serde_json::Value,
    pub(super) deployment_topology_intake: String,
    pub(super) trust_boundaries: serde_json::Value,
    pub(super) trust_boundaries_intake: String,
    pub(super) security_privacy: serde_json::Value,
    pub(super) observability: serde_json::Value,
    pub(super) incident_ownership: serde_json::Value,
    pub(super) backup_restore_dr: serde_json::Value,
    pub(super) rollback_upgrade_migrations: serde_json::Value,
    pub(super) capacity_performance_load: serde_json::Value,
    pub(super) release_criteria: serde_json::Value,
    pub(super) customer_support_handoff: serde_json::Value,
}

impl FamilySources {
    pub(super) fn as_inputs(&self) -> FamilyInputs<'_> {
        FamilyInputs {
            support_policy: &self.support_policy,
            deployment_topology: &self.deployment_topology,
            deployment_topology_intake: &self.deployment_topology_intake,
            trust_boundaries: &self.trust_boundaries,
            trust_boundaries_intake: &self.trust_boundaries_intake,
            security_privacy: &self.security_privacy,
            observability: &self.observability,
            incident_ownership: &self.incident_ownership,
            backup_restore_dr: &self.backup_restore_dr,
            rollback_upgrade_migrations: &self.rollback_upgrade_migrations,
            capacity_performance_load: &self.capacity_performance_load,
            release_criteria: &self.release_criteria,
            customer_support_handoff: &self.customer_support_handoff,
        }
    }
}

pub(super) struct ViewSources {
    pub(super) readiness: String,
    pub(super) support: String,
    pub(super) release_connector_scope: String,
    pub(super) readiness_plan_doc: String,
    pub(super) readiness_plan_nickel: String,
    pub(super) release_contract: String,
    pub(super) checklist_doc: String,
}

impl ViewSources {
    pub(super) fn as_inputs<'a>(&'a self, checklist: &'a serde_json::Value) -> ViewInputs<'a> {
        ViewInputs {
            readiness: &self.readiness,
            support: &self.support,
            release_connector_scope: &self.release_connector_scope,
            readiness_plan_doc: &self.readiness_plan_doc,
            readiness_plan_nickel: &self.readiness_plan_nickel,
            release_contract: &self.release_contract,
            checklist_doc: &self.checklist_doc,
            checklist,
        }
    }
}

pub(super) fn load_evidence_family_sources(repo_root: &std::path::Path) -> Result<FamilySources> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!SUPPORT_POLICY_EVIDENCE_JSON.is_empty());

    Ok(FamilySources {
        support_policy: read_evidence_pair(repo_root, support_policy_evidence_pair())?,
        deployment_topology: read_evidence_pair(repo_root, deployment_topology_evidence_pair())?,
        deployment_topology_intake: load_deployment_topology_intake(repo_root)?,
        trust_boundaries: read_evidence_pair(repo_root, trust_boundaries_evidence_pair())?,
        trust_boundaries_intake: load_trust_boundaries_intake(repo_root)?,
        security_privacy: read_evidence_pair(repo_root, security_privacy_evidence_pair())?,
        observability: read_evidence_pair(repo_root, observability_evidence_pair())?,
        incident_ownership: read_evidence_pair(repo_root, incident_ownership_evidence_pair())?,
        backup_restore_dr: read_evidence_pair(repo_root, backup_restore_dr_evidence_pair())?,
        rollback_upgrade_migrations: read_evidence_pair(
            repo_root,
            rollback_upgrade_migrations_evidence_pair(),
        )?,
        capacity_performance_load: read_evidence_pair(repo_root, scaling_evidence_pair())?,
        release_criteria: read_evidence_pair(repo_root, release_criteria_evidence_pair())?,
        customer_support_handoff: read_evidence_pair(repo_root, customer_handoff_evidence_pair())?,
    })
}

#[derive(Clone, Copy)]
struct EvidencePairRequest {
    json_path: &'static str,
    doc_path: &'static str,
    missing_error: fn() -> Error,
}

fn read_evidence_pair(
    repo_root: &std::path::Path,
    request: EvidencePairRequest,
) -> Result<serde_json::Value> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!request.json_path.is_empty());
    debug_assert!(!request.doc_path.is_empty());

    if !repo_root.join(request.json_path).is_file() || !repo_root.join(request.doc_path).is_file() {
        return Err((request.missing_error)());
    }
    read_json(repo_root, request.json_path)
}

fn support_policy_evidence_pair() -> EvidencePairRequest {
    EvidencePairRequest {
        json_path: SUPPORT_POLICY_EVIDENCE_JSON,
        doc_path: SUPPORT_POLICY_EVIDENCE_DOC,
        missing_error: || Error::MissingSupportPolicyEvidence,
    }
}

fn deployment_topology_evidence_pair() -> EvidencePairRequest {
    EvidencePairRequest {
        json_path: DEPLOYMENT_TOPOLOGY_EVIDENCE_JSON,
        doc_path: DEPLOYMENT_TOPOLOGY_EVIDENCE_DOC,
        missing_error: || Error::MissingDeploymentTopologyEvidence,
    }
}

fn trust_boundaries_evidence_pair() -> EvidencePairRequest {
    EvidencePairRequest {
        json_path: TRUST_BOUNDARIES_EVIDENCE_JSON,
        doc_path: TRUST_BOUNDARIES_EVIDENCE_DOC,
        missing_error: || Error::MissingTrustBoundariesEvidence,
    }
}

fn security_privacy_evidence_pair() -> EvidencePairRequest {
    EvidencePairRequest {
        json_path: SECURITY_PRIVACY_EVIDENCE_JSON,
        doc_path: SECURITY_PRIVACY_EVIDENCE_DOC,
        missing_error: || Error::MissingSecurityPrivacyEvidence,
    }
}

fn observability_evidence_pair() -> EvidencePairRequest {
    EvidencePairRequest {
        json_path: OBSERVABILITY_EVIDENCE_JSON,
        doc_path: OBSERVABILITY_EVIDENCE_DOC,
        missing_error: || Error::MissingObservabilityEvidence,
    }
}

fn incident_ownership_evidence_pair() -> EvidencePairRequest {
    EvidencePairRequest {
        json_path: INCIDENT_OWNERSHIP_EVIDENCE_JSON,
        doc_path: INCIDENT_OWNERSHIP_EVIDENCE_DOC,
        missing_error: || Error::MissingIncidentOwnershipEvidence,
    }
}

fn backup_restore_dr_evidence_pair() -> EvidencePairRequest {
    EvidencePairRequest {
        json_path: BACKUP_RESTORE_DR_EVIDENCE_JSON,
        doc_path: BACKUP_RESTORE_DR_EVIDENCE_DOC,
        missing_error: || Error::MissingBackupRestoreDrEvidence,
    }
}

fn rollback_upgrade_migrations_evidence_pair() -> EvidencePairRequest {
    EvidencePairRequest {
        json_path: ROLLBACK_UPGRADE_MIGRATIONS_EVIDENCE_JSON,
        doc_path: ROLLBACK_UPGRADE_MIGRATIONS_EVIDENCE_DOC,
        missing_error: || Error::MissingRollbackUpgradeMigrationsEvidence,
    }
}

fn scaling_evidence_pair() -> EvidencePairRequest {
    EvidencePairRequest {
        json_path: CAPACITY_PERFORMANCE_LOAD_EVIDENCE_JSON,
        doc_path: CAPACITY_PERFORMANCE_LOAD_EVIDENCE_DOC,
        missing_error: || Error::MissingCapacityPerformanceLoadEvidence,
    }
}

fn release_criteria_evidence_pair() -> EvidencePairRequest {
    EvidencePairRequest {
        json_path: RELEASE_CRITERIA_EVIDENCE_JSON,
        doc_path: RELEASE_CRITERIA_EVIDENCE_DOC,
        missing_error: || Error::MissingReleaseCriteriaEvidence,
    }
}

fn customer_handoff_evidence_pair() -> EvidencePairRequest {
    EvidencePairRequest {
        json_path: CUSTOMER_SUPPORT_HANDOFF_EVIDENCE_JSON,
        doc_path: CUSTOMER_SUPPORT_HANDOFF_EVIDENCE_DOC,
        missing_error: || Error::MissingCustomerSupportHandoffEvidence,
    }
}

fn load_deployment_topology_intake(repo_root: &std::path::Path) -> Result<String> {
    if !repo_root.join(DEPLOYMENT_TOPOLOGY_INTAKE_DOC).is_file() {
        return Err(Error::MissingDeploymentTopologyIntakeArtifact {
            path: DEPLOYMENT_TOPOLOGY_INTAKE_DOC,
        });
    }
    if !repo_root.join(DEPLOYMENT_TOPOLOGY_INTAKE_NICKEL).is_file() {
        return Err(Error::MissingDeploymentTopologyIntakeArtifact {
            path: DEPLOYMENT_TOPOLOGY_INTAKE_NICKEL,
        });
    }
    let intake_doc = read_file(repo_root, DEPLOYMENT_TOPOLOGY_INTAKE_DOC)?;
    let intake_nickel = read_file(repo_root, DEPLOYMENT_TOPOLOGY_INTAKE_NICKEL)?;
    Ok(format!("{intake_doc}\n{intake_nickel}"))
}

fn load_trust_boundaries_intake(repo_root: &std::path::Path) -> Result<String> {
    if !repo_root.join(TRUST_BOUNDARIES_INTAKE_DOC).is_file() {
        return Err(Error::MissingTrustBoundariesIntakeArtifact {
            path: TRUST_BOUNDARIES_INTAKE_DOC,
        });
    }
    if !repo_root.join(TRUST_BOUNDARIES_INTAKE_NICKEL).is_file() {
        return Err(Error::MissingTrustBoundariesIntakeArtifact {
            path: TRUST_BOUNDARIES_INTAKE_NICKEL,
        });
    }
    let intake_doc = read_file(repo_root, TRUST_BOUNDARIES_INTAKE_DOC)?;
    let intake_nickel = read_file(repo_root, TRUST_BOUNDARIES_INTAKE_NICKEL)?;
    Ok(format!("{intake_doc}\n{intake_nickel}"))
}

pub(super) fn load_view_sources(repo_root: &std::path::Path) -> Result<ViewSources> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!RELEASE_CONNECTOR_SUPPORT_SCOPE_DOC.is_empty());

    if !repo_root
        .join(RELEASE_CONNECTOR_SUPPORT_SCOPE_DOC)
        .is_file()
    {
        return Err(Error::MissingReleaseConnectorScopeDoc);
    }
    if !repo_root
        .join(PUBLIC_PRODUCTION_READINESS_PLAN_DOC)
        .is_file()
    {
        return Err(Error::MissingReadinessPlanArtifact {
            path: PUBLIC_PRODUCTION_READINESS_PLAN_DOC,
        });
    }
    if !repo_root
        .join(PUBLIC_PRODUCTION_READINESS_PLAN_NICKEL)
        .is_file()
    {
        return Err(Error::MissingReadinessPlanArtifact {
            path: PUBLIC_PRODUCTION_READINESS_PLAN_NICKEL,
        });
    }
    let readiness = read_file(repo_root, RELEASE_READINESS_DOC)?;
    let surface_doc = read_file(repo_root, SUPPORTED_SURFACE_DOC)?;
    let release_connector_scope = read_file(repo_root, RELEASE_CONNECTOR_SUPPORT_SCOPE_DOC)?;
    let readiness_plan_doc = read_file(repo_root, PUBLIC_PRODUCTION_READINESS_PLAN_DOC)?;
    let readiness_plan_nickel = read_file(repo_root, PUBLIC_PRODUCTION_READINESS_PLAN_NICKEL)?;
    let release_launcher = read_file(repo_root, RELEASE_RAIL_LAUNCHER)?;
    let release_source = read_file(repo_root, RELEASE_RAIL_SOURCE)?;
    let release_contract = format!("{release_launcher}\n{release_source}");
    let checklist_doc = read_file(repo_root, CHECKLIST_DOC)?;
    Ok(ViewSources {
        readiness,
        support: surface_doc,
        release_connector_scope,
        readiness_plan_doc,
        readiness_plan_nickel,
        release_contract,
        checklist_doc,
    })
}
