use super::*;

pub(super) fn run(
    repo_root: &std::path::Path,
    state: &mut state::Rail,
    report_dir: &std::path::Path,
) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!report_dir.as_os_str().is_empty());

    run_pass(repo_root, state, report_dir)?;
    run_fail(repo_root, state, report_dir)?;
    run_blocked(repo_root, state, report_dir)
}

fn run_pass(
    repo_root: &std::path::Path,
    state: &mut state::Rail,
    report_dir: &std::path::Path,
) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!report_dir.as_os_str().is_empty());

    state.failures = 0;
    state.blocked = 0;
    state.failed_gates.clear();
    state.blocked_gates.clear();
    let pass_json = report_dir.join("pass-summary.json");
    let output = render::emit_operator_summary(state, Some(&pass_json))?;
    assert_contains(SummaryContains {
        output: &output,
        expected: "- status: pass",
    })?;
    assert_contains(SummaryContains {
        output: &output,
        expected: &format!("- report: {}", state.report.display()),
    })?;
    assert_contains(SummaryContains {
        output: &output,
        expected: "optional-expensive-not-run: Booted VM/app matrix",
    })?;
    assert_json_file(SummaryJsonExpectation {
        path: &pass_json,
        status: Status::Pass,
        failed_count: 0,
        blocked_count: 0,
    })?;
    assert_matches_fixture(repo_root, &pass_json, "pass-summary")
}

fn run_fail(
    repo_root: &std::path::Path,
    state: &mut state::Rail,
    report_dir: &std::path::Path,
) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!report_dir.as_os_str().is_empty());

    state.failures = 2;
    state.blocked = 0;
    state.failed_gates = vec![
        "Whitespace".to_string(),
        "Generated artifact drift".to_string(),
    ];
    state.blocked_gates.clear();
    let fail_json = report_dir.join("fail-summary.json");
    let output = render::emit_operator_summary(state, Some(&fail_json))?;
    assert_contains(SummaryContains {
        output: &output,
        expected: "- status: fail",
    })?;
    assert_contains(SummaryContains {
        output: &output,
        expected: "- required-gates-failed: 2",
    })?;
    assert_contains(SummaryContains {
        output: &output,
        expected: "failed-gates: Whitespace, Generated artifact drift",
    })?;
    assert_json_file(SummaryJsonExpectation {
        path: &fail_json,
        status: Status::Fail,
        failed_count: 2,
        blocked_count: 0,
    })?;
    assert_matches_fixture(repo_root, &fail_json, "fail-summary")
}

fn run_blocked(
    repo_root: &std::path::Path,
    state: &mut state::Rail,
    report_dir: &std::path::Path,
) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!report_dir.as_os_str().is_empty());

    state.failures = 0;
    state.blocked = 1;
    state.failed_gates.clear();
    state.blocked_gates = vec!["Octet workspace deny-all".to_string()];
    let blocked_json = report_dir.join("blocked-summary.json");
    let output = render::emit_operator_summary(state, Some(&blocked_json))?;
    assert_contains(SummaryContains {
        output: &output,
        expected: "- status: blocked",
    })?;
    assert_contains(SummaryContains {
        output: &output,
        expected: "blocked-gates: Octet workspace deny-all",
    })?;
    assert_json_file(SummaryJsonExpectation {
        path: &blocked_json,
        status: Status::Blocked,
        failed_count: 0,
        blocked_count: 1,
    })?;
    assert_matches_fixture(repo_root, &blocked_json, "blocked-summary")
}

struct SummaryContains<'a> {
    output: &'a str,
    expected: &'a str,
}

fn assert_contains(assertion: SummaryContains<'_>) -> Result<()> {
    if assertion.output.contains(assertion.expected) {
        Ok(())
    } else {
        Err(Error::SummarySelfTestMissing {
            expected: assertion.expected.to_string(),
            output: assertion.output.to_string(),
        })
    }
}

struct SummaryJsonExpectation<'a> {
    path: &'a std::path::Path,
    status: Status,
    failed_count: usize,
    blocked_count: usize,
}

fn assert_json_file(expectation: SummaryJsonExpectation<'_>) -> Result<()> {
    debug_assert!(!expectation.path.as_os_str().is_empty());
    debug_assert!(expectation
        .failed_count
        .checked_add(expectation.blocked_count)
        .is_some());

    summary::validate_file(expectation.path)?;
    let text = std::fs::read_to_string(expectation.path).map_err(|source| Error::ReadFile {
        path: expectation.path.display().to_string(),
        source,
    })?;
    let summary: SummaryJson = serde_json::from_str(&text).map_err(|source| Error::JsonParse {
        path: expectation.path.display().to_string(),
        source,
    })?;
    if summary.status != expectation.status
        || summary.required_gates_failed != expectation.failed_count
        || summary.blocked_gates_count != expectation.blocked_count
    {
        return Err(Error::InvalidSummary(
            "summary JSON did not match expected state".to_string(),
        ));
    }
    Ok(())
}

fn assert_matches_fixture(
    repo_root: &std::path::Path,
    json_path: &std::path::Path,
    fixture_name: &str,
) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!fixture_name.is_empty());

    let generated_text = std::fs::read_to_string(json_path).map_err(|source| Error::ReadFile {
        path: json_path.display().to_string(),
        source,
    })?;
    let fixture_path = repo_root
        .join("scripts/fixtures/readiness-summary-json")
        .join(format!("{fixture_name}.json"));
    let fixture_text =
        std::fs::read_to_string(&fixture_path).map_err(|source| Error::ReadFile {
            path: fixture_path.display().to_string(),
            source,
        })?;
    let mut generated: serde_json::Value =
        serde_json::from_str(&generated_text).map_err(|source| Error::JsonParse {
            path: json_path.display().to_string(),
            source,
        })?;
    generated["report"] = serde_json::Value::String("<generated Markdown report>".to_string());
    generated["logs"] = serde_json::Value::String("<per-gate log directory>".to_string());
    let fixture: serde_json::Value =
        serde_json::from_str(&fixture_text).map_err(|source| Error::JsonParse {
            path: fixture_path.display().to_string(),
            source,
        })?;
    if generated == fixture {
        Ok(())
    } else {
        Err(Error::SummaryFixtureMismatch {
            fixture: fixture_name.to_string(),
        })
    }
}
