use super::*;

#[test]
fn parses_default_and_profile_options() {
    let args = [
        "--allow-dirty",
        "--profile",
        "browser-matrix",
        "--summary-json",
        "out.json",
    ]
    .iter()
    .map(ToString::to_string)
    .collect::<Vec<_>>();
    let options = parse_args(&args).expect("options parse");

    assert!(options.allow_dirty);
    assert_eq!(options.readiness_profile, "browser-matrix");
    assert_eq!(
        options.summary_json,
        Some(std::path::PathBuf::from("out.json"))
    );
}

#[test]
fn rejects_missing_option_value() {
    let args = ["--profile"]
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>();
    let error = parse_args(&args).expect_err("missing value");

    assert!(error.to_string().contains("missing value for --profile"));
}

#[test]
fn validates_pass_fail_and_blocked_summary_contracts() {
    debug_assert!(!module_path!().is_empty());
    crate::assert_source_file_path(file!());
    let pass = SummaryJson {
        status: Status::Pass,
        required_gates_failed: 0,
        blocked_gates_count: 0,
        failed_gates: Vec::new(),
        blocked_gates: Vec::new(),
        optional_expensive_not_run: vec![OPTIONAL_EXPENSIVE_EXCLUSION.to_string()],
        report: "report.md".to_string(),
        logs: "logs".to_string(),
        scope: SUMMARY_SCOPE.to_string(),
    };
    summary::validate_json(&pass).expect("pass summary valid");

    let fail = SummaryJson {
        status: Status::Fail,
        required_gates_failed: 1,
        failed_gates: vec!["Whitespace".to_string()],
        ..pass.clone()
    };
    summary::validate_json(&fail).expect("fail summary valid");

    let blocked = SummaryJson {
        status: Status::Blocked,
        blocked_gates_count: 1,
        blocked_gates: vec!["Octet workspace deny-all".to_string()],
        ..pass
    };
    summary::validate_json(&blocked).expect("blocked summary valid");
}

#[test]
fn rejects_inconsistent_summary_counts() {
    let summary = SummaryJson {
        status: Status::Fail,
        required_gates_failed: 2,
        blocked_gates_count: 0,
        failed_gates: vec!["Whitespace".to_string()],
        blocked_gates: Vec::new(),
        optional_expensive_not_run: vec![OPTIONAL_EXPENSIVE_EXCLUSION.to_string()],
        report: "report.md".to_string(),
        logs: "logs".to_string(),
        scope: SUMMARY_SCOPE.to_string(),
    };

    let error = summary::validate_json(&summary).expect_err("count mismatch");
    assert!(error.to_string().contains("required_gates_failed"));
}

#[test]
fn emits_operator_summary_and_json() {
    let temp = tempfile::tempdir().expect("tempdir");
    let mut state = state::Rail::new(
        temp.path().join("report.md"),
        temp.path().join("logs"),
        DEFAULT_PROFILE.to_string(),
    );
    std::fs::write(&state.report, "# report\n").expect("seed report");
    state.failed_gates.push("Whitespace".to_string());
    state.failures = 1;
    let summary_json = temp.path().join("summary.json");

    let output =
        render::emit_operator_summary(&state, Some(&summary_json)).expect("summary emitted");

    assert!(output.contains("- status: fail"));
    assert!(output.contains("failed-gates: Whitespace"));
    let summary_text = std::fs::read_to_string(summary_json).expect("summary JSON");
    assert!(summary_text.contains("Whitespace"));
}
