#[test]
fn accepts_doc_with_required_markers() {
    let doc = doc();

    super::validate_doc(&doc).expect("boundary doc valid");
}

#[test]
fn rejects_doc_overclaim() {
    let doc = format!("{} public production is ready", doc());

    let error = super::validate_doc(&doc).expect_err("overclaim");

    assert!(error.contains("forbidden marker"));
}

#[test]
fn accepts_supported_entry_transition() {
    let entry = catalog_entry(
        super::S3_CONNECTOR_ID,
        GateFlags {
            production_supported: true,
            eligible_for_promotion: true,
        },
        super::S3_SUPPORT_TRANSITION_CHANGE,
    );

    super::validate_entry(&entry).expect("catalog connector valid");
}

#[test]
fn rejects_supported_entry_without_eligibility() {
    let entry = catalog_entry(
        super::S3_CONNECTOR_ID,
        GateFlags {
            production_supported: true,
            eligible_for_promotion: false,
        },
        super::S3_SUPPORT_TRANSITION_CHANGE,
    );

    let error = super::validate_entry(&entry).expect_err("missing eligibility");

    assert!(error.contains("requires eligible_for_promotion=true"));
}

#[test]
fn rejects_public_production_readiness_overclaim() {
    let readiness = serde_json::json!({
        "status": "ready",
        "non_promoting": true,
        "required_evidence_status": "not-ready"
    });

    let error =
        super::validate_public_separation(&readiness, "connector-production do not substitute")
            .expect_err("public-production overclaim");

    assert!(error.contains("unsupported-fail-closed"));
}

#[derive(Clone, Copy)]
struct GateFlags {
    production_supported: bool,
    eligible_for_promotion: bool,
}

fn doc() -> String {
    super::REQUIRED_BOUNDARY_DOC_MARKERS
        .iter()
        .map(|(marker, _)| *marker)
        .collect::<Vec<_>>()
        .join(" ")
}

fn catalog_entry(id: &str, flags: GateFlags, required_openspec: &str) -> super::JsonValue {
    serde_json::json!({
        "id": id,
        "promotion_gate": {
            "production_supported": flags.production_supported,
            "eligible_for_promotion": flags.eligible_for_promotion,
            "required_openspec": required_openspec,
            "evidence_artifacts": super::REQUIRED_EVIDENCE_FAMILIES
                .iter()
                .map(|family| ((*family).to_string(), serde_json::json!(["artifact"])))
                .collect::<super::JsonObject>()
        }
    })
}
