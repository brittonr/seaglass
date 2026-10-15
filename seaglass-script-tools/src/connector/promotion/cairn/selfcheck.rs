pub(super) fn run() -> super::Result<()> {
    debug_assert!(!super::cases::CONNECTOR_CASES.is_empty());
    debug_assert!(super::FIRST_CASE_INDEX < super::cases::CONNECTOR_CASES.len());

    for case in super::cases::CONNECTOR_CASES {
        super::validate(&super::instance_from(case, super::complete_artifacts()))?;
    }

    expect_error(
        missing_family_instance(),
        is_missing_family,
        "negative_missing_family_error_class",
    )?;
    expect_error(
        premature_instance(),
        is_premature,
        "negative_premature_support_error_class",
    )?;
    expect_error(
        missing_artifact_instance(),
        is_missing_artifact,
        "negative_missing_artifact_error_class",
    )?;
    Ok(())
}

fn expect_error(
    instance: super::model::Instance,
    is_expected: impl FnOnce(&super::model::Error) -> bool,
    field: &'static str,
) -> super::Result<()> {
    debug_assert!(!instance.connector_id.is_empty());
    debug_assert!(!field.is_empty());

    let connector_id = instance.connector_id.clone();
    match super::validate(&instance) {
        Ok(()) => Err(super::model::Error::MissingField {
            connector_id,
            field,
        }),
        Err(error) if is_expected(&error) => Ok(()),
        Err(_) => Err(super::model::Error::MissingField {
            connector_id,
            field,
        }),
    }
}

fn missing_family_instance() -> super::model::Instance {
    let mut instance = super::instance_from(
        &super::cases::CONNECTOR_CASES[super::FIRST_CASE_INDEX],
        super::complete_artifacts(),
    );
    instance
        .evidence_families
        .retain(|family| family != "credential-handling");
    instance
}

fn premature_instance() -> super::model::Instance {
    let mut instance = super::instance_from(
        &super::cases::CONNECTOR_CASES[super::FIRST_CASE_INDEX],
        super::complete_artifacts(),
    );
    instance.non_promotion_defaults.production_supported = true;
    instance
}

fn missing_artifact_instance() -> super::model::Instance {
    let mut instance = super::instance_from(
        &super::cases::CONNECTOR_CASES[super::FIRST_CASE_INDEX],
        super::complete_artifacts(),
    );
    instance.artifacts.review_index = false;
    instance
}

fn is_missing_family(error: &super::model::Error) -> bool {
    matches!(error, super::model::Error::MissingEvidenceFamily { .. })
}

fn is_premature(error: &super::model::Error) -> bool {
    matches!(error, super::model::Error::PrematureSupportDefaults { .. })
}

fn is_missing_artifact(error: &super::model::Error) -> bool {
    matches!(error, super::model::Error::MissingArtifactCoverage { .. })
}
