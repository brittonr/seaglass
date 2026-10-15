use super::*;

#[test]
fn renders_unsupported_boundaries_block_from_summary() {
    let summary = sample_summary();

    let rendered = render_unsupported_boundaries_block(&summary).expect("rendered section");

    assert!(rendered.contains(BEGIN_UNSUPPORTED_BOUNDARIES));
    assert!(rendered.contains("unsupported-fail-closed"));
    assert!(rendered.contains("bounded prefix inventory/listing tests"));
    assert!(rendered.contains(END_UNSUPPORTED_BOUNDARIES));
}

#[test]
fn renders_promotion_state_block_from_summary() {
    let summary = sample_summary();

    let rendered = render_promotion_state_block(&summary).expect("rendered section");

    assert!(rendered.contains(BEGIN_PROMOTION_STATE));
    assert!(rendered.contains("| S3-compatible object store | Yes | Yes |"));
    assert!(rendered.contains("`promote-s3-object-store-to-production`; bounded support"));
    assert!(rendered.contains(END_PROMOTION_STATE));
}

#[test]
fn renders_evidence_live_gates_block_from_summary() {
    let summary = sample_summary();

    let rendered = render_evidence_live_gates_block(&summary).expect("rendered section");

    assert!(rendered.contains(BEGIN_EVIDENCE_LIVE_GATES));
    assert!(rendered.contains("schema-discovery"));
    assert!(rendered.contains("Default-off live network gates"));
    assert!(rendered.contains("SEAGLASS_S3_LIVE_SMOKE=1"));
    assert!(rendered.contains(END_EVIDENCE_LIVE_GATES));
}

#[test]
fn renders_status_summary_block_from_summary() {
    let summary = sample_summary();

    let rendered = render_status_summary_block(&summary).expect("rendered section");

    assert!(rendered.contains(BEGIN_STATUS_SUMMARY));
    assert!(rendered.contains("| Local DuckDB | local-database-shaped-fixture | local-only |"));
    assert!(rendered.contains("support bundle unavailable"));
    assert!(rendered.contains("unsupported boundary"));
    assert!(rendered.contains(END_STATUS_SUMMARY));
}

#[test]
fn validates_matching_generated_section() {
    let summary = sample_summary();
    let status_block = render_status_summary_block(&summary).expect("rendered status section");
    let evidence_block =
        render_evidence_live_gates_block(&summary).expect("rendered evidence/live section");
    let boundary_rendering = render_unsupported_boundaries_block(&summary)
        .expect("rendered unsupported-boundaries section");
    let promotion_block =
        render_promotion_state_block(&summary).expect("rendered promotion section");
    let doc = format!(
        "# Matrix\n\nStatus summary:\n\n{status_block}\n\nEvidence:\n\n{evidence_block}\n\nUnsupported:\n\n{boundary_rendering}\n\nCurrent promotion state:\n\n{promotion_block}\n"
    );

    validate(&doc, &summary).expect("matching section");
}

#[test]
fn rejects_missing_generated_section_markers() {
    let summary = sample_summary();

    let error = validate("# Matrix\n", &summary).expect_err("missing markers");

    assert!(error.contains("begin marker"));
}

#[test]
fn rejects_public_production_ready_unsupported_boundary_summary() {
    let mut summary = sample_summary();
    summary["connectors"][1]["state_boundaries"]["public_production_ready"] =
        serde_json::json!(true);

    let error = render_unsupported_boundaries_block(&summary).expect_err("fail-closed guard");

    assert!(error.contains("unexpectedly marks public-production ready"));
}

#[test]
fn rejects_generated_section_drift() {
    let summary = sample_summary();
    let status_block = render_status_summary_block(&summary).expect("rendered status section");
    let evidence_block =
        render_evidence_live_gates_block(&summary).expect("rendered evidence/live section");
    let boundary_rendering = render_unsupported_boundaries_block(&summary)
        .expect("rendered unsupported-boundaries section");
    let block = render_promotion_state_block(&summary).expect("rendered section");
    let drifted = block.replace("Yes", "No");
    let doc = format!(
        "# Matrix\n\nStatus summary:\n\n{status_block}\n\nEvidence:\n\n{evidence_block}\n\nUnsupported:\n\n{boundary_rendering}\n\nCurrent promotion state:\n\n{drifted}\n"
    );

    let error = validate(&doc, &summary).expect_err("section drift");

    assert!(error.contains("generated promotion-state section drift"));
}

fn sample_summary() -> serde_json::Value {
    serde_json::json!({
        "required_evidence_families": [
            "schema-discovery",
            "credential-handling"
        ],
        "connectors": [
            {
                "display_name": "Local DuckDB",
                "family": "local-database-shaped-fixture",
                "support_status": "local-only",
                "adapter_status": "static-native",
                "production_supported": false,
                "support_artifacts": {"available": false},
                "state_boundaries": {
                    "public_production_ready": false,
                    "public_production_status": "unsupported-fail-closed"
                },
                "authority": {"capabilities": ["SourceRead", "SinkWrite"]},
                "default_live_network": {"enabled_by_default": false, "opt_in_env": "none"},
                "evidence_families": {
                    "schema-discovery": "unsupported boundary",
                    "incremental-read-semantics": "unsupported boundary"
                },
                "unsupported_boundaries": ["network access"],
                "promotion": {
                    "eligible_for_promotion": false,
                    "required_openspec": "not-applicable-local-only-provider",
                    "blocked_reason": "local-only fixture"
                }
            },
            {
                "display_name": "S3-compatible object store",
                "family": "object-store",
                "support_status": "supported",
                "adapter_status": "trusted-native-object-store-adapter",
                "production_supported": true,
                "support_artifacts": {"available": true},
                "state_boundaries": {
                    "public_production_ready": false,
                    "public_production_status": "unsupported-fail-closed"
                },
                "authority": {"capabilities": ["SourceRead", "SinkWrite", "Network", "CredentialRef"]},
                "default_live_network": {"enabled_by_default": false, "opt_in_env": "SEAGLASS_S3_LIVE_SMOKE=1"},
                "evidence_families": {
                    "schema-discovery": "bounded prefix inventory/listing tests",
                    "incremental-read-semantics": "bounded prefix inventory/listing tests"
                },
                "unsupported_boundaries": ["unrestricted listing"],
                "promotion": {
                    "eligible_for_promotion": true,
                    "required_openspec": "promote-s3-object-store-to-production",
                    "blocked_reason": "bounded support"
                }
            }
        ]
    })
}
