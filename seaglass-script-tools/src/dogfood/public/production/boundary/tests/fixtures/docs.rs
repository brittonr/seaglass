use super::super::super::*;

pub(crate) fn valid_release_view_sources(release_contract: String) -> loaded::ViewSources {
    loaded::ViewSources {
        readiness: "public production not public production readiness docs/dogfood-public-production-readiness.md dogfood-public-production-readiness.json release-connector-support-scope.md public-production-readiness-plan.md public-production-readiness-plan.ncl public-production` profile remains `unsupported-fail-closed` vm-app-matrix browser-matrix optional-expensive p2p-networking synthetic".to_string(),
        support: "public production unsupported-fail-closed docs/dogfood-public-production-readiness.md dogfood-public-production-readiness.json release-connector-support-scope.md public-production-readiness-plan.md public-production-readiness-plan.ncl public-production` profile remains `unsupported-fail-closed` vm-app-matrix browser-matrix optional-expensive p2p-networking synthetic".to_string(),
        release_connector_scope: release_connector_support_scope_doc().to_string(),
        readiness_plan_doc: readiness_plan_doc(),
        readiness_plan_nickel: readiness_plan_nickel(),
        release_contract,
        checklist_doc: "public production unsupported-fail-closed release-connector-support-scope.md public-production-readiness-plan.md public-production-readiness-plan.ncl vm-app-matrix browser-matrix optional-expensive p2p-networking synthetic necessary but not sufficient".to_string(),
    }
}

pub(crate) fn release_connector_support_scope_doc() -> &'static str {
    "public production unsupported-fail-closed bounded connector support only not public production readiness public-production` profile remains `unsupported-fail-closed` s3-production-promotion-evidence/v1 http-webhook-production-promotion-evidence/v1 postgres-database-production-promotion-evidence/v1 promote-s3-object-store-to-production promote-http-webhook-to-production promote-postgres-database-to-production seaglass_s3_live_smoke=1 seaglass_http_webhook_live_smoke=1 seaglass_postgres_live_smoke=1 seaglass_postgres_rust_adapter_live_smoke=1 public-production non-substitution rule unsupported adjacent capabilities\n"
}

pub(crate) fn deployment_topology_intake_doc() -> &'static str {
    "owner-intake-only deployment-topology not-ready public-production unsupported-fail-closed owner-intake.ncl target revision review status artifact paths freshness policy necessary but not sufficient production topology production domains tls and certificate-renewal ownership environment separation deployment ownership rollback context redaction boundary non-substitution boundary local/container support-bundle assembler-only\n"
}

pub(crate) fn trust_boundaries_intake_doc() -> &'static str {
    "owner-intake-only trust-boundaries not-ready public-production unsupported-fail-closed owner-intake.ncl target revision review status artifact paths freshness policy necessary but not sufficient deployment-topology references redacted topology labels data-flow boundaries authority boundaries identity and authorization responsibilities third-party service assumptions owner and environment scope rollback context redaction boundary non-substitution boundary local/container support-bundle assembler-only\n"
}

pub(crate) fn readiness_plan_doc() -> String {
    format!(
        "public production unsupported-fail-closed required_by_default=false gate=null target revision same target revision owner_intake artifact_paths checker_status blocker_status target_revision_freshness closeout_verification positive-and-negative-fixtures-present non-substitution inputs support-bundle assembler-only public-production-readiness-plan.ncl {} {}\n",
        REQUIRED_EVIDENCE_FAMILY_IDS.join(" "),
        public_production_artifact_markers()
    )
}

pub(crate) fn readiness_plan_nickel() -> String {
    format!(
        "let shared_boundary = import \"readiness-boundary-contract.ncl\" in let shared_profile_guard = shared_boundary.profile_guard in let PublicProductionReadinessPlan = {{ profile | String, profile_guard | Dyn, evidence_families | Dyn }} in {{ profile = \"public-production\", profile_guard = {{ public_production_status = shared_profile_guard.public_production_status, required_by_default = shared_profile_guard.required_by_default, gate = shared_profile_guard.gate, marker = \"unsupported-fail-closed\" }}, evidence_families = [ {} ], artifact_paths = [ {} ], non_substitution = [\"dogfood\", \"connector-production\", \"synthetic\"] }}\n",
        REQUIRED_EVIDENCE_FAMILY_IDS.join(" "),
        public_production_artifact_markers()
    )
}

pub(crate) fn public_production_artifact_markers() -> String {
    REQUIRED_PROFILE_BLOCKER_ARTIFACTS
        .iter()
        .copied()
        .filter(|artifact| artifact.starts_with("evidence/public-production/"))
        .collect::<Vec<_>>()
        .join(" ")
}

pub(crate) fn json_value(text: String) -> serde_json::Value {
    serde_json::from_str(&text).expect("json fixture")
}

pub(crate) fn public_production_artifacts_for_family(family_id: &str) -> Vec<&'static str> {
    let prefix = format!("evidence/public-production/{family_id}/");
    REQUIRED_PROFILE_BLOCKER_ARTIFACTS
        .iter()
        .copied()
        .filter(|artifact| artifact.starts_with(&prefix))
        .collect()
}

pub(crate) fn write_file(root: &std::path::Path, relative: &str, text: impl AsRef<str>) {
    let path = root.join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text.as_ref()).unwrap();
}
