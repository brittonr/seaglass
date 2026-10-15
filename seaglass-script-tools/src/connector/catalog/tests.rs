#[test]
fn accepts_complete() {
    let catalog = complete();

    let connectors = super::connectors(&catalog).expect("catalog valid");

    assert_eq!(connectors.len(), super::REQUIRED_CONNECTOR_IDS.len());
}

#[test]
fn rejects_missing_required() {
    let mut catalog = complete();
    catalog["connectors"] = serde_json::json!([]);

    let error = super::connectors(&catalog).expect_err("missing connector");

    assert!(error.contains("catalog missing connector entry"));
}

#[test]
fn rejects_missing_required_evidence_family() {
    let mut catalog = complete();
    let fixture_entry = &mut catalog["connectors"][0];
    fixture_entry["evidence"]
        .as_object_mut()
        .expect("evidence object")
        .remove("observability");

    let error = super::connectors(&catalog).expect_err("missing evidence family");

    assert!(error.contains("missing evidence families: observability"));
}

#[test]
fn rejects_premature_local_eligibility() {
    let mut catalog = complete();
    catalog["connectors"][0]["promotion_gate"]["eligible_for_promotion"] = serde_json::json!(true);

    let error = super::connectors(&catalog).expect_err("local eligibility overclaim");

    assert!(error.contains("must not mark eligible_for_promotion"));
}

#[test]
fn rejects_supported_without_eligibility() {
    let mut catalog = complete();
    catalog["connectors"][1]["promotion_gate"]["eligible_for_promotion"] = serde_json::json!(false);

    let error = super::connectors(&catalog).expect_err("support without eligibility");

    assert!(error.contains("requires eligible_for_promotion=true"));
}

#[derive(Clone, Copy)]
struct PromotionFlags {
    production_supported: bool,
    eligible_for_promotion: bool,
}

fn complete() -> super::JsonValue {
    serde_json::json!({
        "required_evidence_families": super::REQUIRED_EVIDENCE_FAMILIES
            .iter()
            .map(|id| serde_json::json!({"id": id, "required_for_supported": true}))
            .collect::<Vec<_>>(),
        "connectors": [
            fixture_entry(
                super::LOCAL_DUCKDB_CONNECTOR_ID,
                "local-only",
                PromotionFlags {
                    production_supported: false,
                    eligible_for_promotion: false,
                },
                "not-applicable-local-only-provider",
            ),
            fixture_entry(
                super::S3_CONNECTOR_ID,
                "supported",
                PromotionFlags {
                    production_supported: true,
                    eligible_for_promotion: true,
                },
                super::S3_SUPPORT_TRANSITION_CHANGE,
            ),
            fixture_entry(
                super::HTTP_WEBHOOK_CONNECTOR_ID,
                "supported",
                PromotionFlags {
                    production_supported: true,
                    eligible_for_promotion: true,
                },
                super::HTTP_WEBHOOK_SUPPORT_TRANSITION_CHANGE,
            ),
            fixture_entry(
                super::POSTGRES_CONNECTOR_ID,
                "supported",
                PromotionFlags {
                    production_supported: true,
                    eligible_for_promotion: true,
                },
                super::POSTGRES_SUPPORT_TRANSITION_CHANGE,
            ),
        ]
    })
}

fn fixture_entry(
    id: &str,
    support_status: impl AsRef<str>,
    flags: PromotionFlags,
    required_openspec: &str,
) -> super::JsonValue {
    serde_json::json!({
        "id": id,
        "support_status": support_status.as_ref(),
        "evidence": super::REQUIRED_EVIDENCE_FAMILIES
            .iter()
            .map(|family| ((*family).to_string(), serde_json::json!("present")))
            .collect::<super::JsonObject>(),
        "promotion_gate": {
            "production_supported": flags.production_supported,
            "eligible_for_promotion": flags.eligible_for_promotion,
            "required_openspec": required_openspec,
            "blocker_summary": "bounded support",
            "blockers": [],
            "evidence_artifacts": super::REQUIRED_EVIDENCE_FAMILIES
                .iter()
                .map(|family| ((*family).to_string(), serde_json::json!(["artifact"])))
                .collect::<super::JsonObject>()
        }
    })
}
