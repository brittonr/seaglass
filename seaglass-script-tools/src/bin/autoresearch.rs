#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

use seaglass_script_tools::test::harness::timing::profiler::{
    render_timing_report_from_jsonl, ReportOptions, TimingProfilerError,
    DEFAULT_REPORT_HOTSPOT_LIMIT,
};

const DEFAULT_OUTPUT: &str = "evidence/autoresearch/interaction-e2e-latest.txt";
const DEFAULT_ISOLATED_TEST_THREADS: &str = "1";
const DEFAULT_REMAINDER_TEST_THREADS: &str = "6";
const TEST_PACKAGE: &str = "seaglass-test-harness";
const ISOLATED_COMMAND_PALETTE_FILTER: &str = "test(interaction_command_palette_open_and_dismiss)";
const REMAINDER_INTERACTION_FILTER: &str =
    "test(interaction_) & not test(interaction_command_palette_open_and_dismiss)";
const RUN_IGNORED_VALUE: &str = "all";
const EMPTY_THREAD_COUNT_MESSAGE: &str = "interaction test thread count must not be empty";
const FAILURE_EXIT_CODE: u8 = 1;
const TIMING_JSONL: &str = "target/test-artifacts/timings.jsonl";
const PHASE_COMMAND_SEPARATOR: &str = "\n";
const PHASE_FAILURE_POLICY: &str =
    "failure_policy=any_phase_failure; phases_run=sequential_no_short_circuit";

#[derive(Debug)]
struct NextestPhase {
    args: Vec<&'static str>,
    command_line: String,
}

#[derive(Debug)]
struct NextestPlan {
    phases: Vec<NextestPhase>,
    command_line: String,
}

#[derive(Debug)]
struct PhaseRunOutput {
    command_line: String,
    status: std::process::ExitStatus,
    stdout: String,
    stderr: String,
}

struct ThreadCounts {
    isolated: &'static str,
    remainder: &'static str,
}

struct PhaseSpec {
    filter: &'static str,
    test_threads: &'static str,
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(status) => status,
        Err(error) => {
            eprintln!("autoresearch failed: {error}");
            std::process::ExitCode::from(FAILURE_EXIT_CODE)
        }
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_clock,
        reason = "autoresearch records wall-clock elapsed time as shell-boundary evidence metadata"
    )
)]
fn run() -> std::io::Result<std::process::ExitCode> {
    let output_file = std::env::var_os("AUTORESEARCH_OUTPUT_FILE")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(DEFAULT_OUTPUT));
    debug_assert!(!output_file.as_os_str().is_empty());
    debug_assert!(!DEFAULT_ISOLATED_TEST_THREADS.is_empty());

    if let Some(parent) = output_file.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let plan = nextest_plan(ThreadCounts {
        isolated: DEFAULT_ISOLATED_TEST_THREADS,
        remainder: DEFAULT_REMAINDER_TEST_THREADS,
    })
    .map_err(std::io::Error::other)?;
    if let Err(error) = std::fs::remove_file(TIMING_JSONL) {
        if error.kind() != std::io::ErrorKind::NotFound {
            return Err(error);
        }
    }

    let run_started = std::time::Instant::now();
    let phase_outputs = run_nextest_phases(&plan)?;
    let elapsed_ms = run_started.elapsed().as_millis();
    let failed = usize::from(phase_outputs.iter().any(|phase| !phase.status.success()));
    let timing_summary = timing_summary_from_path(std::path::Path::new(TIMING_JSONL))?;
    let transcript =
        transcript_from_outputs(&plan, &phase_outputs, elapsed_ms, failed, &timing_summary);
    std::fs::write(&output_file, transcript)?;
    println!("METRIC interaction_e2e_ms={elapsed_ms}");
    println!("METRIC interaction_failures={failed}");
    println!("transcript={}", output_file.display());

    if failed == 0 {
        Ok(std::process::ExitCode::SUCCESS)
    } else {
        Ok(std::process::ExitCode::from(FAILURE_EXIT_CODE))
    }
}

fn run_nextest_phases(plan: &NextestPlan) -> std::io::Result<Vec<PhaseRunOutput>> {
    let mut outputs = Vec::with_capacity(plan.phases.len());
    for phase in &plan.phases {
        let output = std::process::Command::new("cargo")
            .env("CARGO_TARGET_DIR", "target")
            .env("RUSTC_WRAPPER", "")
            .args(&phase.args)
            .output()?;
        outputs.push(PhaseRunOutput {
            command_line: phase.command_line.clone(),
            status: output.status,
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        });
    }
    Ok(outputs)
}

fn transcript_from_outputs(
    plan: &NextestPlan,
    phase_outputs: &[PhaseRunOutput],
    elapsed_ms: u128,
    failed: usize,
    timing_summary: &str,
) -> String {
    let phase_statuses = phase_outputs
        .iter()
        .map(|phase| phase.status.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    let mut transcript = format!(
        "# Autoresearch interaction E2E rail\n\ncommand={}\nphase_statuses={}\nMETRIC interaction_e2e_ms={}\nMETRIC interaction_failures={}\n\n{}\n",
        plan.command_line, phase_statuses, elapsed_ms, failed, timing_summary
    );

    for phase in phase_outputs {
        transcript.push_str(&format!(
            "\n## phase\ncommand={}\nstatus={}\n\n### stdout\n{}\n\n### stderr\n{}\n",
            phase.command_line, phase.status, phase.stdout, phase.stderr
        ));
    }
    transcript
}

fn timing_summary_from_path(path: &std::path::Path) -> std::io::Result<String> {
    match std::fs::read_to_string(path) {
        Ok(contents) => timing_summary_from_jsonl(&contents).map_err(std::io::Error::other),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            Ok("## timing hotspots\n\nNo timing telemetry found.".to_owned())
        }
        Err(error) => Err(error),
    }
}

fn timing_summary_from_jsonl(contents: &str) -> Result<String, TimingProfilerError> {
    render_timing_report_from_jsonl(
        contents,
        ReportOptions {
            hotspot_limit: DEFAULT_REPORT_HOTSPOT_LIMIT,
        },
    )
}

fn nextest_plan(thread_counts: ThreadCounts) -> Result<NextestPlan, &'static str> {
    let isolated = nextest_phase(PhaseSpec {
        filter: ISOLATED_COMMAND_PALETTE_FILTER,
        test_threads: thread_counts.isolated,
    })?;
    let remainder = nextest_phase(PhaseSpec {
        filter: REMAINDER_INTERACTION_FILTER,
        test_threads: thread_counts.remainder,
    })?;
    let command_line = format!(
        "{PHASE_FAILURE_POLICY}{PHASE_COMMAND_SEPARATOR}{}{PHASE_COMMAND_SEPARATOR}{}",
        isolated.command_line, remainder.command_line
    );
    Ok(NextestPlan {
        phases: vec![isolated, remainder],
        command_line,
    })
}

fn nextest_phase(spec: PhaseSpec) -> Result<NextestPhase, &'static str> {
    debug_assert!(!spec.filter.is_empty());
    debug_assert!(!TEST_PACKAGE.is_empty());

    validate_test_threads(spec.test_threads)?;
    Ok(NextestPhase {
        args: vec![
            "nextest",
            "run",
            "-p",
            TEST_PACKAGE,
            "-E",
            spec.filter,
            "--run-ignored",
            RUN_IGNORED_VALUE,
            "--test-threads",
            spec.test_threads,
            "--no-fail-fast",
        ],
        command_line: format!(
            "CARGO_TARGET_DIR=target RUSTC_WRAPPER= cargo nextest run -p {TEST_PACKAGE} -E '{}' --run-ignored {RUN_IGNORED_VALUE} --test-threads {} --no-fail-fast",
            spec.filter, spec.test_threads
        ),
    })
}

fn validate_test_threads(test_threads: &str) -> Result<(), &'static str> {
    if test_threads.trim().is_empty() {
        return Err(EMPTY_THREAD_COUNT_MESSAGE);
    }
    Ok(())
}

#[cfg(test)]
#[path = "autoresearch/tests.rs"]
mod tests;
