use super::*;

const EXPECTED_PHASE_COUNT: usize = 2;
const TRANSCRIPT_ELAPSED_MS: u128 = 1234;
const NO_FAILURES: usize = 0;
const SUCCESS_STATUS_RAW: i32 = 0;

fn configured_plan() -> super::NextestPlan {
    nextest_plan(ThreadCounts {
        isolated: DEFAULT_ISOLATED_TEST_THREADS,
        remainder: DEFAULT_REMAINDER_TEST_THREADS,
    })
    .expect("valid split plan")
}

fn successful_phase(command_line: &str) -> PhaseRunOutput {
    #[cfg(unix)]
    use std::os::unix::process::ExitStatusExt;

    PhaseRunOutput {
        command_line: command_line.to_owned(),
        status: std::process::ExitStatus::from_raw(SUCCESS_STATUS_RAW),
        stdout: String::new(),
        stderr: String::new(),
    }
}

#[test]
fn nextest_plan_preserves_full_interaction_rail_across_split_phases() {
    let plan = configured_plan();

    assert_eq!(plan.phases.len(), EXPECTED_PHASE_COUNT);
    assert!(plan
        .phases
        .iter()
        .all(|phase| phase.args.contains(&TEST_PACKAGE)));
    assert!(plan
        .phases
        .iter()
        .all(|phase| phase.args.contains(&RUN_IGNORED_VALUE)));
    assert!(plan
        .phases
        .iter()
        .all(|phase| phase.args.contains(&"--no-fail-fast")));
    assert!(plan.phases[0]
        .args
        .contains(&ISOLATED_COMMAND_PALETTE_FILTER));
    assert!(plan.phases[1].args.contains(&REMAINDER_INTERACTION_FILTER));
}

#[test]
fn nextest_plan_command_line_uses_configured_split_thread_counts() {
    let plan = configured_plan();
    let isolated_threads_arg = format!("--test-threads {DEFAULT_ISOLATED_TEST_THREADS}");
    let remainder_threads_arg = format!("--test-threads {DEFAULT_REMAINDER_TEST_THREADS}");

    assert!(plan.command_line.contains("cargo nextest run"));
    assert!(plan.command_line.contains(TEST_PACKAGE));
    assert!(plan.command_line.contains(ISOLATED_COMMAND_PALETTE_FILTER));
    assert!(plan.command_line.contains(REMAINDER_INTERACTION_FILTER));
    assert!(plan.command_line.contains(&isolated_threads_arg));
    assert!(plan.command_line.contains(&remainder_threads_arg));
    assert!(plan.command_line.contains(PHASE_FAILURE_POLICY));
    assert!(!plan.command_line.contains("&&"));
}

#[test]
fn nextest_plan_rejects_empty_isolated_thread_count() {
    let error = nextest_plan(ThreadCounts {
        isolated: "",
        remainder: DEFAULT_REMAINDER_TEST_THREADS,
    })
    .expect_err("empty isolated thread count must fail");

    assert_eq!(error, EMPTY_THREAD_COUNT_MESSAGE);
}

#[test]
fn nextest_plan_rejects_blank_remainder_thread_count() {
    let error = nextest_plan(ThreadCounts {
        isolated: DEFAULT_ISOLATED_TEST_THREADS,
        remainder: "   ",
    })
    .expect_err("blank remainder thread count must fail");

    assert_eq!(error, EMPTY_THREAD_COUNT_MESSAGE);
}

#[test]
fn transcript_records_measured_interaction_runtime() {
    let plan = configured_plan();
    let phase_outputs = plan
        .phases
        .iter()
        .map(|phase| successful_phase(&phase.command_line))
        .collect::<Vec<_>>();

    let transcript = transcript_from_outputs(
        &plan,
        &phase_outputs,
        TRANSCRIPT_ELAPSED_MS,
        NO_FAILURES,
        "## timing hotspots",
    );

    let elapsed_metric = format!("METRIC interaction_e2e_ms={TRANSCRIPT_ELAPSED_MS}");
    let failure_metric = format!("METRIC interaction_failures={NO_FAILURES}");
    assert!(transcript.contains(&elapsed_metric));
    assert!(transcript.contains(&failure_metric));
}

#[test]
fn timing_summary_lists_slowest_records_by_kind() {
    let jsonl = r#"{"schema_version":1,"test_name":"slow","span_kind":"wait","operation":"wait_for_selector","target":".dock-tab","outcome":"success","elapsed_ms":30}
{"schema_version":1,"test_name":"fast","span_kind":"wait","operation":"wait_for_text","outcome":"success","elapsed_ms":10}
{"schema_version":1,"test_name":"body","span_kind":"lifecycle","operation":"body","outcome":"success","elapsed_ms":20}
{"schema_version":1,"test_name":"click","span_kind":"action","operation":"click_by_test_id","target":"apply-button","outcome":"success","elapsed_ms":15}
"#;

    let summary = timing_summary_from_jsonl(jsonl).expect("valid timing summary");

    assert!(summary.contains("## timing hotspots"));
    assert!(summary.contains("### lifecycle"));
    assert!(summary.contains("wait_for_selector"));
    assert!(summary.contains(".dock-tab"));
    assert!(summary.contains("click_by_test_id"));
    assert!(
        summary.find("wait_for_selector") < summary.find("wait_for_text"),
        "slowest wait should appear before faster wait: {summary}"
    );
}
