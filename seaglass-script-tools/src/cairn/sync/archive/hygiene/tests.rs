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
fn durable_spec_text_validator_rejects_legacy_archive_reference() {
    let mut input = clean_input();
    input.accepted_specs[0].content.push_str(
        "\n- THEN raw outputs stay under `openspec/changes/archive/2026-04-14-demo/evidence/`\n",
    );

    let error =
        validate_durable_spec_texts(&input.accepted_specs).expect_err("legacy archive reference");

    assert!(matches!(
        error,
        Error::DurableSpecForbiddenMarker {
            marker: "openspec/changes/archive/",
            ..
        }
    ));
}

#[test]
fn durable_spec_text_validator_rejects_process_template_steps() {
    let mut input = clean_input();
    input.accepted_specs[0]
        .content
        .push_str("\n- WHEN a migration slice is selected\n");

    let error =
        validate_durable_spec_texts(&input.accepted_specs).expect_err("process template step");

    assert!(matches!(
        error,
        Error::DurableSpecForbiddenMarker {
            marker: "migration slice is selected",
            ..
        }
    ));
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

#[test]
fn durable_spec_text_validator_rejects_trace_marker() {
    let mut input = clean_input();
    input.accepted_specs[0]
        .content
        .push_str("\nTrace: Proposal SC-02, SC-04\n");

    let error = validate_durable_spec_texts(&input.accepted_specs).expect_err("trace marker");

    assert_eq!(
        error,
        Error::DurableSpecForbiddenLineMarker {
            relative_spec_path: SPEC_PATH.to_string(),
            line: 5,
            marker: "Trace:",
        }
    );
}

#[test]
fn durable_spec_text_validator_rejects_verification_marker() {
    let mut input = clean_input();
    input.accepted_specs[0]
        .content
        .push_str("Verification: focused tests\n");

    let error = validate(&input, &Options::default_gate()).expect_err("verification marker");

    assert!(matches!(
        error,
        Error::DurableSpecForbiddenLineMarker {
            marker: "Verification:",
            ..
        }
    ));
}

#[test]
fn durable_spec_text_validator_rejects_template_bullet_markers() {
    let mut input = clean_input();
    input.accepted_specs[0]
        .content
        .push_str("\n- Trace: Proposal SC-01\n");

    let error = validate_durable_spec_texts(&input.accepted_specs).expect_err("bulleted trace");

    assert_eq!(
        error,
        Error::DurableSpecForbiddenLineMarker {
            relative_spec_path: SPEC_PATH.to_string(),
            line: 5,
            marker: "Trace:",
        }
    );
}

#[test]
fn durable_spec_text_validator_accepts_inline_trace_word() {
    let mut input = clean_input();
    input.accepted_specs[0]
        .content
        .push_str("Templates reserve literal `Trace:` lines in delta specs.\n");

    validate_durable_spec_texts(&input.accepted_specs)
        .expect("inline mention is not a line marker");
}

#[test]
fn archived_tasks_policy_accepts_archive_references() {
    let input = clean_input();

    super::rules::validate_archived_task_references(&ArchivedTasksPolicy {
        archived_tasks: &input.archived_tasks,
    })
    .expect("archive path reference");
}

#[test]
fn archived_tasks_policy_rejects_active_change_reference() {
    let mut input = clean_input();
    input.archived_tasks[0]
        .content
        .push_str("- [x] see `.cairn/changes/demo/evidence/verification.md`\n");

    let error = validate(&input, &Options::default_gate()).expect_err("active change reference");

    assert_eq!(
        error,
        Error::ArchivedTasksActiveChangeReference {
            archive: ARCHIVE.to_string(),
            line: 4,
        }
    );
}

include!("tests/input.rs");
