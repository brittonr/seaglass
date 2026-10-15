#[test]
fn accepts_positive_instances() {
    for case in super::cases::CONNECTOR_CASES {
        let instance = super::instance_from(case, super::complete_artifacts());

        super::validate(&instance).expect("positive fixture should pass");
    }
}

#[test]
fn rejects_missing_specific_family() {
    let mut instance = super::instance_from(
        &super::cases::CONNECTOR_CASES[super::FIRST_CASE_INDEX],
        super::complete_artifacts(),
    );
    instance
        .evidence_families
        .retain(|family| family != "credential-handling");

    let error = super::validate(&instance).expect_err("missing family should fail");

    assert!(matches!(
        error,
        super::model::Error::MissingEvidenceFamily { .. }
    ));
}

#[test]
fn rejects_premature_support_defaults() {
    let mut instance = super::instance_from(
        &super::cases::CONNECTOR_CASES[super::FIRST_CASE_INDEX],
        super::complete_artifacts(),
    );
    instance.non_promotion_defaults.eligible_for_promotion = true;

    let error = super::validate(&instance).expect_err("support default should fail");

    assert!(matches!(
        error,
        super::model::Error::PrematureSupportDefaults { .. }
    ));
}

#[test]
fn rejects_missing_review_index_artifact() {
    let mut instance = super::instance_from(
        &super::cases::CONNECTOR_CASES[super::FIRST_CASE_INDEX],
        super::complete_artifacts(),
    );
    instance.artifacts.review_index = false;

    let error = super::validate(&instance).expect_err("artifact coverage should fail");

    assert!(matches!(
        error,
        super::model::Error::MissingArtifactCoverage { .. }
    ));
}
