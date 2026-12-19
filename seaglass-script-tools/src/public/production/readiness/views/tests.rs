use super::*;

#[test]
fn markdown_renderer_is_stable_for_valid_plan() {
    let plan = valid_plan();

    let rendered = render::markdown(&plan).expect("markdown view");

    assert!(rendered.contains("# Public-production readiness plan"));
    assert!(rendered.contains("`deployment-topology`"));
    assert!(rendered.contains("unsupported-fail-closed"));
    assert!(rendered.contains("dogfood, default-local"));
}

#[test]
fn json_renderer_is_stable_for_valid_plan() {
    let plan = valid_plan();

    let rendered = render::json(&plan).expect("json view");
    let parsed: serde_json::Value = serde_json::from_str(&rendered).expect("rendered json");

    assert_eq!(parsed["profile"], PUBLIC_PRODUCTION_PROFILE);
    assert_eq!(parsed["status"], UNSUPPORTED_FAIL_CLOSED);
    assert_eq!(parsed["evidence_families"][0]["status"], READY_STATUS);
}

#[test]
fn canonical_validation_rejects_missing_artifact_paths() {
    let mut plan = valid_plan();
    plan.evidence_families[0].artifact_paths.clear();

    let error = rules::canonical(&plan).expect_err("missing artifact paths");

    assert!(error.to_string().contains("artifact_paths"));
}

#[test]
fn canonical_validation_rejects_missing_non_substitution_inputs() {
    let mut plan = valid_plan();
    plan.non_substitution_inputs.clear();

    let error = rules::canonical(&plan).expect_err("missing non-substitution inputs");

    assert!(error.to_string().contains("non_substitution_inputs"));
}

#[test]
fn canonical_validation_rejects_overclaim() {
    let mut plan = valid_plan();
    plan.profile_guard.public_production_status = "ready".to_string();

    let error = rules::canonical(&plan).expect_err("public-production overclaim");

    assert!(error
        .to_string()
        .contains("profile_guard.public_production_status"));
}

fn valid_plan() -> Plan {
    Plan {
            profile: PUBLIC_PRODUCTION_PROFILE.to_string(),
            profile_guard: ProfileGuard {
                public_production_status: UNSUPPORTED_FAIL_CLOSED.to_string(),
                required_by_default: false,
                gate: NULL_GATE_MARKER.to_string(),
                marker: "required_by_default=false; public-production unsupported-fail-closed; gate=null".to_string(),
                promotion_change_required: true,
            },
            target_revision_rule: "Every ready family must be reviewed, fresh, and bound to the same target revision before a separate promotion change may update support.".to_string(),
            redaction_policy: RedactionPolicy {
                repo_owned_evidence: "redacted IDs, hashes, labels, placeholders, summaries, and checker receipts only".to_string(),
                forbidden_repo_material: vec!["raw secrets".to_string(), "credentials".to_string()],
            },
            evidence_families: vec![
                EvidenceFamily {
                    id: SUPPORT_POLICY_FAMILY_ID.to_string(),
                    current_status: "ready-but-recheck-required".to_string(),
                    owner_intake: "required-before-promotion:support-policy-owner".to_string(),
                    artifact_paths: vec![
                        "evidence/public-production/sla-support-policy/support-policy.md".to_string(),
                        "evidence/public-production/sla-support-policy/evidence.json".to_string(),
                    ],
                    checker_status: "positive-and-negative-fixtures-present".to_string(),
                    blocker_status: "necessary-not-sufficient".to_string(),
                    target_revision_freshness: "captured_at must be fresh".to_string(),
                    closeout_verification: "checker rechecks freshness".to_string(),
                    non_substitution: vec!["dogfood".to_string(), "synthetic".to_string()],
                },
                EvidenceFamily {
                    id: "deployment-topology".to_string(),
                    current_status: NOT_READY_STATUS.to_string(),
                    owner_intake: "required-before-promotion:deployment-topology-owner".to_string(),
                    artifact_paths: vec![
                        "evidence/public-production/deployment-topology/topology.md".to_string(),
                        "evidence/public-production/deployment-topology/evidence.json".to_string(),
                    ],
                    checker_status: "positive-and-negative-fixtures-present".to_string(),
                    blocker_status: "blocked on reviewed topology".to_string(),
                    target_revision_freshness: "captured_at must be fresh".to_string(),
                    closeout_verification: "checker rejects substitution".to_string(),
                    non_substitution: vec!["dogfood".to_string(), "connector-production".to_string()],
                },
            ],
            non_substitution_inputs: REQUIRED_NON_SUBSTITUTION_INPUTS
                .iter()
                .map(|value| (*value).to_string())
                .collect(),
        }
}
