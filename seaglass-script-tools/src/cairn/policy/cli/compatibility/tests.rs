const LEGACY_POLICY_FIXTURE: &str = "{\"determinism_replay_policy\":{}}";
const CURRENT_POLICY_FIXTURE: &str = "{\"change_metadata_policy\":{}}";
const SUCCESS_STDOUT_FIXTURE: &str = "{\"valid\":true}";
const MISMATCH_STDERR_FIXTURE: &str = "policy missing field change_metadata_policy";
const REGULAR_FAILURE_STDERR_FIXTURE: &str = "change missing proposal.md";

#[test]
fn detects_schema_classes() {
    assert_eq!(
        super::classify_schema(LEGACY_POLICY_FIXTURE),
        super::SchemaClass::LegacyWithoutChangeMetadataPolicy
    );
    assert_eq!(
        super::classify_schema(CURRENT_POLICY_FIXTURE),
        super::SchemaClass::CurrentWithChangeMetadataPolicy
    );
}

#[test]
fn classifies_canonical_source_checkout() {
    assert_eq!(
        super::classify_binary_source("path:/home/brittonr/git/OnixResearch/cairn#cairn"),
        super::BinarySourceClass::SourceCheckout
    );
}

#[test]
fn classifies_unrelated_binary_as_explicit_unknown() {
    assert_eq!(
        super::classify_binary_source("/opt/tools/cairn"),
        super::BinarySourceClass::ExplicitUnknown
    );
}

#[test]
fn accepts_path_default_success_for_legacy_schema() {
    let outcome = super::CommandOutcome {
        success: true,
        stdout: SUCCESS_STDOUT_FIXTURE.to_owned(),
        stderr: String::new(),
    };

    let status = super::classify(
        super::SchemaClass::LegacyWithoutChangeMetadataPolicy,
        super::BinarySourceClass::PathDefault,
        Some(&outcome),
    )
    .expect("default compatible CLI should pass");

    assert_eq!(status, super::CompatibilityStatus::ValidationCompatible);
}

#[test]
fn rejects_source_checkout_against_legacy_schema() {
    let error = super::classify(
        super::SchemaClass::LegacyWithoutChangeMetadataPolicy,
        super::BinarySourceClass::SourceCheckout,
        None,
    )
    .expect_err("source checkout should be a known mismatch");

    assert!(matches!(
        error,
        super::CairnPolicyCliCompatibilityError::CliPolicyMismatch { .. }
    ));
}

#[test]
fn rejects_validation_output_with_policy_mismatch_marker() {
    let outcome = super::CommandOutcome {
        success: false,
        stdout: String::new(),
        stderr: MISMATCH_STDERR_FIXTURE.to_owned(),
    };

    let error = super::classify(
        super::SchemaClass::CurrentWithChangeMetadataPolicy,
        super::BinarySourceClass::ExplicitUnknown,
        Some(&outcome),
    )
    .expect_err("mismatch marker should fail closed");

    assert!(matches!(
        error,
        super::CairnPolicyCliCompatibilityError::CliPolicyMismatch { .. }
    ));
}

#[test]
fn keeps_regular_cairn_failures_as_validation_failures() {
    let outcome = super::CommandOutcome {
        success: false,
        stdout: String::new(),
        stderr: REGULAR_FAILURE_STDERR_FIXTURE.to_owned(),
    };

    let error = super::classify(
        super::SchemaClass::LegacyWithoutChangeMetadataPolicy,
        super::BinarySourceClass::PathDefault,
        Some(&outcome),
    )
    .expect_err("regular validation failure should not be reclassified");

    assert!(matches!(
        error,
        super::CairnPolicyCliCompatibilityError::CairnValidationFailure { .. }
    ));
}
