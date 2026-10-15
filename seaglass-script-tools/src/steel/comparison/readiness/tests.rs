const PASSING_RECEIPT: &str = r#"
profile: default-local
command: scripts/check-dogfood-readiness-profile.sh --profile default-local
revision: abc1234
exit_status: 0
checker: scripts/check-dogfood-readiness-profile.sh
source_artifacts: docs/dogfood-readiness-profiles.json | target/dogfood-readiness/default-local.log
non_promoting: true
status: advisory-pass
public_production_claim: false
"#;

const FAILING_RECEIPT: &str = r#"
profile: p2p-networking
command: scripts/check-dogfood-readiness-profile.sh --profile p2p-networking
revision: abc1234
exit_status: 127
checker: scripts/check-dogfood-readiness-profile.sh
source_artifacts: docs/dogfood-readiness-profiles.json | target/dogfood-readiness/p2p-networking.log
non_promoting: true
status: advisory-fail
public_production_claim: false
"#;

const EXPECTED_SOURCE_ARTIFACT_COUNT: usize = 2;

const PUBLIC_PRODUCTION_BLOCKED_RECEIPT: &str = r#"
profile: public-production
command: scripts/check-dogfood-readiness-profile.sh --profile public-production
revision: abc1234
exit_status: 127
checker: scripts/check-dogfood-readiness-profile.sh
source_artifacts: docs/dogfood-readiness-profiles.json | target/dogfood-readiness/public-production.log
non_promoting: true
status: blocked
public_production_claim: false
"#;

#[test]
fn accepts_passing_advisory_receipt_with_provenance() {
    let receipt = super::parse_and_validate_receipt(PASSING_RECEIPT).expect("receipt valid");

    assert_eq!(receipt.profile, "default-local");
    assert_eq!(receipt.exit_status, super::COMMAND_SUCCESS_EXIT_STATUS);
    assert!(receipt.non_promoting);
    assert_eq!(
        receipt.source_artifacts.len(),
        EXPECTED_SOURCE_ARTIFACT_COUNT
    );
}

#[test]
fn accepts_failed_checker_as_advisory_failure() {
    let receipt =
        super::parse_and_validate_receipt(FAILING_RECEIPT).expect("failure remains advisory");

    assert_eq!(receipt.profile, "p2p-networking");
    assert_eq!(receipt.status, super::ADVISORY_FAIL_STATUS);
    assert_ne!(receipt.exit_status, super::COMMAND_SUCCESS_EXIT_STATUS);
}

#[test]
fn rejects_failed_checker_promoted_to_pass() {
    let promoted = FAILING_RECEIPT.replace("status: advisory-fail", "status: advisory-pass");

    let error = super::parse_and_validate_receipt(&promoted).expect_err("failure cannot pass");

    assert!(matches!(
        error,
        super::Error::InvalidField {
            field: super::STATUS_PREFIX,
            ..
        }
    ));
}

#[test]
fn rejects_as_authoritative_checker() {
    let bad_checker = PASSING_RECEIPT.replace(
        "checker: scripts/check-dogfood-readiness-profile.sh",
        "checker: steel-comparison",
    );

    let error =
        super::parse_and_validate_receipt(&bad_checker).expect_err("Steel is not authority");

    assert!(matches!(
        error,
        super::Error::InvalidField {
            field: super::CHECKER_PREFIX,
            ..
        }
    ));
}

#[test]
fn rejects_missing_source_artifacts() {
    let missing = PASSING_RECEIPT.replace(
        "source_artifacts: docs/dogfood-readiness-profiles.json | target/dogfood-readiness/default-local.log",
        "source_artifacts: ",
    );

    let error = super::parse_and_validate_receipt(&missing).expect_err("source artifacts required");

    assert_eq!(
        error,
        super::Error::MissingField {
            field: super::SOURCE_ARTIFACTS_PREFIX,
        }
    );
}

#[test]
fn rejects_stale_source_artifacts() {
    let stale = PASSING_RECEIPT.replace(
        "target/dogfood-readiness/default-local.log",
        "stale:target/dogfood-readiness/default-local.log",
    );

    let error = super::parse_and_validate_receipt(&stale).expect_err("stale artifacts fail closed");

    assert!(matches!(
        error,
        super::Error::InvalidField {
            field: super::SOURCE_ARTIFACTS_PREFIX,
            ..
        }
    ));
}

#[test]
fn accepts_public_production_fail_closed_receipt() {
    let receipt = super::parse_and_validate_receipt(PUBLIC_PRODUCTION_BLOCKED_RECEIPT)
        .expect("public production remains blocked");

    assert_eq!(receipt.profile, super::PUBLIC_PRODUCTION_PROFILE);
    assert_eq!(receipt.status, super::BLOCKED_STATUS);
    assert!(!receipt.public_production_claim);
}

#[test]
fn rejects_public_production_success_claim() {
    let claimed = PUBLIC_PRODUCTION_BLOCKED_RECEIPT
        .replace("exit_status: 127", "exit_status: 0")
        .replace("status: blocked", "status: advisory-pass")
        .replace(
            "public_production_claim: false",
            "public_production_claim: true",
        );

    let error = super::parse_and_validate_receipt(&claimed)
        .expect_err("public production claim must fail closed");

    assert!(matches!(
        error,
        super::Error::InvalidField {
            field: super::PUBLIC_PRODUCTION_CLAIM_PREFIX,
            ..
        }
    ));
}
