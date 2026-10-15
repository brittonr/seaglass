const LEGACY_POLICY_FIXTURE: &str = "{\"determinism_replay_policy\":{}}\n";
const CURRENT_POLICY_FIXTURE: &str = "{\"change_metadata_policy\":{}}\n";
const SUCCESS_STDOUT_FIXTURE: &str = "{\"valid\":true}";
const MISMATCH_STDERR_FIXTURE: &str = "error: policy missing field change_metadata_policy";

pub(super) fn run() -> Result<(), super::CairnPolicyCliCompatibilityError> {
    let legacy_schema_class = super::classify_schema(LEGACY_POLICY_FIXTURE);
    let current_schema_class = super::classify_schema(CURRENT_POLICY_FIXTURE);
    verify_schema_fixtures(legacy_schema_class, current_schema_class)?;
    verify_success_fixture(legacy_schema_class)?;
    verify_source_checkout_mismatch_fixture(legacy_schema_class)?;
    verify_mismatch_output_fixture()?;
    Ok(())
}

fn verify_schema_fixtures(
    legacy_schema_class: super::SchemaClass,
    current_schema_class: super::SchemaClass,
) -> Result<(), super::CairnPolicyCliCompatibilityError> {
    if legacy_schema_class != super::SchemaClass::LegacyWithoutChangeMetadataPolicy {
        return validation_error("legacy policy fixture classified incorrectly");
    }
    if current_schema_class != super::SchemaClass::CurrentWithChangeMetadataPolicy {
        return validation_error("current policy fixture classified incorrectly");
    }
    Ok(())
}

fn verify_success_fixture(
    legacy_schema_class: super::SchemaClass,
) -> Result<(), super::CairnPolicyCliCompatibilityError> {
    let success_outcome = super::CommandOutcome {
        success: true,
        stdout: SUCCESS_STDOUT_FIXTURE.to_owned(),
        stderr: String::new(),
    };
    let positive_status = super::classify(
        legacy_schema_class,
        super::BinarySourceClass::PathDefault,
        Some(&success_outcome),
    )?;
    if positive_status != super::CompatibilityStatus::ValidationCompatible {
        return validation_error("compatible installed CLI fixture did not pass");
    }
    Ok(())
}

fn verify_source_checkout_mismatch_fixture(
    legacy_schema_class: super::SchemaClass,
) -> Result<(), super::CairnPolicyCliCompatibilityError> {
    let source_checkout_error = expect_error(
        super::classify(
            legacy_schema_class,
            super::BinarySourceClass::SourceCheckout,
            None,
        ),
        "source checkout mismatch fixture unexpectedly returned",
    )?;
    if is_cli_policy_mismatch(&source_checkout_error) {
        return Ok(());
    }
    validation_error("source checkout mismatch fixture produced wrong error")
}

fn verify_mismatch_output_fixture() -> Result<(), super::CairnPolicyCliCompatibilityError> {
    let mismatch_outcome = super::CommandOutcome {
        success: false,
        stdout: String::new(),
        stderr: MISMATCH_STDERR_FIXTURE.to_owned(),
    };
    let mismatch_error = expect_error(
        super::classify(
            super::SchemaClass::CurrentWithChangeMetadataPolicy,
            super::BinarySourceClass::ExplicitUnknown,
            Some(&mismatch_outcome),
        ),
        "mismatch diagnostic fixture unexpectedly returned",
    )?;
    if is_cli_policy_mismatch(&mismatch_error) {
        return Ok(());
    }
    validation_error("mismatch stderr fixture produced wrong error")
}

fn expect_error(
    result: Result<super::CompatibilityStatus, super::CairnPolicyCliCompatibilityError>,
    diagnostic_prefix: &str,
) -> Result<super::CairnPolicyCliCompatibilityError, super::CairnPolicyCliCompatibilityError> {
    match result {
        Ok(status) => validation_error(&format!("{} {}", diagnostic_prefix, status.as_str())),
        Err(error) => Ok(error),
    }
}

fn is_cli_policy_mismatch(error: &super::CairnPolicyCliCompatibilityError) -> bool {
    matches!(
        error,
        super::CairnPolicyCliCompatibilityError::CliPolicyMismatch { .. }
    )
}

fn validation_error<T>(diagnostic: &str) -> Result<T, super::CairnPolicyCliCompatibilityError> {
    Err(
        super::CairnPolicyCliCompatibilityError::CairnValidationFailure {
            diagnostic: diagnostic.to_owned(),
        },
    )
}
