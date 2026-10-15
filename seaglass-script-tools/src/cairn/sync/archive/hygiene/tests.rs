use super::*;

const ARCHIVE: &str = "2026-06-05-demo-change";
const SPEC_PATH: &str = "app-lifecycle/spec.md";
const REQUIREMENT: &str = "app-lifecycle.demo";

#[test]
fn accepts_clean_input() {
    let input = clean_input();

    let check_result =
        validate(&input, &Options::for_archive_prefix(ARCHIVE)).expect("clean hygiene input");

    assert_eq!(check_result.archive_count, 1);
    assert_eq!(check_result.archive_spec_count, 1);
    assert_eq!(check_result.accepted_spec_count, 1);
    assert_eq!(check_result.materialized_requirement_count, 1);
}

#[test]
fn active_change_deletion_policy_accepts_default_gate_changes() {
    let active_changes = vec!["in-progress-change".to_string()];
    let input = ActiveChangeDeletionPolicyInput {
        active_changes: &active_changes,
        require_no_active_changes: false,
    };

    super::rules::validate_active_change_deletion_policy(&input)
        .expect("default gate allows active changes");
}

#[test]
fn active_change_deletion_policy_rejects_final_closeout_changes() {
    let active_changes = vec!["in-progress-change".to_string()];
    let input = ActiveChangeDeletionPolicyInput {
        active_changes: &active_changes,
        require_no_active_changes: true,
    };

    let error =
        super::rules::validate_active_change_deletion_policy(&input).expect_err("active changes");

    assert!(matches!(error, Error::ActiveChangesRemain { .. }));
}

#[test]
fn naming_policy_accepts_date_prefixed() {
    let archive_names = vec![ARCHIVE.to_string()];
    let input = NamingPolicy {
        archive_names: &archive_names,
    };

    super::rules::validate_names(&input).expect("valid archive name");
}

#[test]
fn naming_policy_rejects_epoch() {
    let archive_names = vec!["1970-01-01-demo-change".to_string()];
    let input = NamingPolicy {
        archive_names: &archive_names,
    };

    let error = super::rules::validate_names(&input).expect_err("epoch archive");

    assert!(matches!(error, Error::EpochArchiveName { .. }));
}

#[test]
fn materialization_policy_accepts_materialized_requirement() {
    let input = clean_input();
    let policy = MaterializationPolicy {
        delta_specs: &input.delta_specs,
        accepted_specs: &input.accepted_specs,
        archive_name_prefix: &Some(ARCHIVE.to_string()),
    };

    let count = super::rules::validate_materialization(&policy).expect("materialized requirement");

    assert_eq!(count, 1);
}

#[test]
fn materialization_policy_rejects_missing_requirement() {
    let mut input = clean_input();
    input.accepted_specs[0].content = "# Accepted spec\n".to_string();
    let policy = MaterializationPolicy {
        delta_specs: &input.delta_specs,
        accepted_specs: &input.accepted_specs,
        archive_name_prefix: &Some(ARCHIVE.to_string()),
    };

    let error = super::rules::validate_materialization(&policy)
        .expect_err("missing materialized requirement");

    assert!(matches!(
        error,
        Error::MissingMaterializedRequirement { .. }
    ));
}

#[test]
fn stale_reference_scan_policy_accepts_clean_specs() {
    let input = clean_input();
    let policy = StalePolicy {
        accepted_specs: &input.accepted_specs,
    };

    super::rules::validate_stale_reference_scan_policy(&policy).expect("clean specs");
}

#[test]
fn stale_reference_scan_policy_rejects_change_reference() {
    let mut input = clean_input();
    input.accepted_specs[0]
        .content
        .push_str("\n.cairn/changes/demo-change/evidence/closeout-validation.log\n");
    let policy = StalePolicy {
        accepted_specs: &input.accepted_specs,
    };

    let error =
        super::rules::validate_stale_reference_scan_policy(&policy).expect_err("stale reference");

    assert!(matches!(error, Error::DurableSpecForbiddenMarker { .. }));
}

#[test]
fn name_validator_accepts_date_prefixed() {
    validate_name_list(&[ARCHIVE.to_string()]).expect("valid archive name");
}

#[test]
fn rejects_epoch_name() {
    let mut input = clean_input();
    input.archive_names = vec!["1970-01-01-demo-change".to_string()];

    let error = validate(&input, &Options::default_gate()).expect_err("epoch archive name");

    assert!(matches!(error, Error::EpochArchiveName { .. }));
}

#[test]
fn name_validator_rejects_epoch_name() {
    let error = validate_name_list(&["1970-01-01-demo-change".to_string()])
        .expect_err("epoch archive name");

    assert!(matches!(error, Error::EpochArchiveName { .. }));
}

#[test]
fn rejects_invalid_name() {
    let mut input = clean_input();
    input.archive_names = vec!["demo-change".to_string()];

    let error = validate(&input, &Options::default_gate()).expect_err("invalid archive name");

    assert!(matches!(error, Error::InvalidArchiveDateName { .. }));
}

#[test]
fn materialization_validator_accepts_materialized_requirement() {
    let input = clean_input();
    let count = validate_materialized_delta_specs(
        &input.delta_specs,
        &input.accepted_specs,
        &Some(ARCHIVE.to_string()),
    )
    .expect("materialized requirement");

    assert_eq!(count, 1);
}

#[test]
fn rejects_missing_materialized_requirement() {
    let mut input = clean_input();
    input.accepted_specs[0].content = "# Accepted spec\n".to_string();

    let error = validate(&input, &Options::for_archive_prefix(ARCHIVE))
        .expect_err("missing materialized requirement");

    assert!(matches!(
        error,
        Error::MissingMaterializedRequirement { .. }
    ));
}

#[test]
fn materialization_validator_rejects_missing_requirement() {
    let mut input = clean_input();
    input.accepted_specs[0].content = "# Accepted spec\n".to_string();

    let error = validate_materialized_delta_specs(
        &input.delta_specs,
        &input.accepted_specs,
        &Some(ARCHIVE.to_string()),
    )
    .expect_err("missing materialized requirement");

    assert!(matches!(
        error,
        Error::MissingMaterializedRequirement { .. }
    ));
}

#[test]
fn rejects_missing_accepted_spec() {
    let mut input = clean_input();
    input.accepted_specs.clear();

    let error =
        validate(&input, &Options::for_archive_prefix(ARCHIVE)).expect_err("missing accepted spec");

    assert!(matches!(error, Error::MissingAcceptedSpec { .. }));
}

#[test]
fn default_gate_skips_legacy_materialization() {
    let mut input = clean_input();
    input.accepted_specs.clear();

    let check_result =
        validate(&input, &Options::default_gate()).expect("default skips unscoped materialization");

    assert_eq!(check_result.materialized_requirement_count, 0);
}

#[test]
fn durable_spec_text_validator_accepts_clean_specs() {
    let input = clean_input();

    validate_durable_spec_texts(&input.accepted_specs).expect("clean durable specs");
}

#[test]
fn rejects_durable_spec_closeout_marker() {
    let mut input = clean_input();
    input.accepted_specs[0]
        .content
        .push_str("\n.cairn/archive/2026-06-05-demo/evidence/closeout-validation.log\n");

    let error = validate(&input, &Options::default_gate()).expect_err("durable closeout marker");

    assert!(matches!(error, Error::DurableSpecForbiddenMarker { .. }));
}

#[test]
fn durable_spec_text_validator_rejects_change_reference() {
    let mut input = clean_input();
    input.accepted_specs[0]
        .content
        .push_str("\n.cairn/changes/demo-change/evidence/closeout-validation.log\n");

    let error = validate_durable_spec_texts(&input.accepted_specs)
        .expect_err("durable change reference marker");

    assert!(matches!(error, Error::DurableSpecForbiddenMarker { .. }));
}

#[test]
fn active_change_policy_accepts_default_active_changes() {
    validate_active_change_policy(
        &["demo-active-change".to_string()],
        &Options::default_gate(),
    )
    .expect("default gate permits active changes");
}

#[test]
fn rejects_active_changes_on_final_closeout() {
    let mut input = clean_input();
    input.active_changes = vec!["demo-active-change".to_string()];

    let error =
        validate(&input, &Options::final_closeout()).expect_err("active changes on final closeout");

    assert!(matches!(error, Error::ActiveChangesRemain { .. }));
}

#[test]
fn active_change_policy_rejects_final_closeout_active_changes() {
    let error = validate_active_change_policy(
        &["demo-active-change".to_string()],
        &Options::final_closeout(),
    )
    .expect_err("active changes on final closeout");

    assert!(matches!(error, Error::ActiveChangesRemain { .. }));
}

include!("tests/input.rs");
