use super::super::super::*;
use super::super::fixtures::*;

#[test]
fn accepts_canonical_parity() {
    let checklist = serde_json::from_str(&checklist_json()).expect("checklist fixture");

    readiness::canonical_source(readiness::CanonicalSources {
        nickel: &readiness_plan_nickel(),
        markdown: &readiness_plan_doc(),
        checklist: &checklist,
    })
    .expect("canonical readiness source parity");
}

#[test]
fn rejects_canonical_missing_nickel_artifact() {
    let checklist = serde_json::from_str(&checklist_json()).expect("checklist fixture");
    let missing_artifact = "evidence/public-production/release-criteria/evidence.json";
    let broken_nickel =
        readiness_plan_nickel().replace(missing_artifact, "missing-release-criteria");

    let error = readiness::canonical_source(readiness::CanonicalSources {
        nickel: &broken_nickel,
        markdown: &readiness_plan_doc(),
        checklist: &checklist,
    })
    .expect_err("missing canonical artifact");

    assert!(error
        .to_string()
        .contains("readiness plan parity missing marker"));
    assert!(error.to_string().contains("in nickel"));
}

#[test]
fn rejects_canonical_missing_json_family() {
    let mut checklist: serde_json::Value =
        serde_json::from_str(&checklist_json()).expect("checklist fixture");
    checklist["evidence_families"] = serde_json::Value::Array(Vec::new());

    let error = readiness::canonical_source(readiness::CanonicalSources {
        nickel: &readiness_plan_nickel(),
        markdown: &readiness_plan_doc(),
        checklist: &checklist,
    })
    .expect_err("missing readiness JSON family");

    assert!(error
        .to_string()
        .contains("readiness plan parity missing marker"));
    assert!(error.to_string().contains("in readiness-json"));
}

#[test]
fn rejects_canonical_missing_non_substitution() {
    let checklist = serde_json::from_str(&checklist_json()).expect("checklist fixture");
    let broken_nickel = readiness_plan_nickel().replace("non_substitution", "substitution_notes");

    let error = readiness::canonical_source(readiness::CanonicalSources {
        nickel: &broken_nickel,
        markdown: &readiness_plan_doc(),
        checklist: &checklist,
    })
    .expect_err("missing non-substitution metadata");

    assert!(error
        .to_string()
        .contains("readiness plan parity missing marker non_substitution in nickel"));
}
