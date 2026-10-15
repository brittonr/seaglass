const DEFAULT_TARGET_DIR: &str = "target/test-harness-failure-bundles";
const DIAGNOSTIC_TEST_FILTER: &str =
    "failure_bundle_self_test_proves_diagnostic_artifacts_are_useful_and_redacted";
const OUTPUT_LIMIT_BYTES: u64 = 65_536;
const STEPS_JSON_TEST_FILTER: &str = "failure_bundle_records_capture_errors_in_steps_json";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub cargo_steps: Vec<CargoStep>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CargoStep {
    pub label: &'static str,
    pub command_display: &'static str,
    args: &'static [&'static str],
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("test harness failure-bundle step failed: {step}\n{source}")]
    CommandFailed {
        step: &'static str,
        source: crate::command::Error,
    },
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn check(repo_root: &std::path::Path) -> Result<Report> {
    let cargo_steps = planned_steps();
    for step in &cargo_steps {
        run_step(repo_root, step)?;
    }

    Ok(Report { cargo_steps })
}

pub fn planned_steps() -> Vec<CargoStep> {
    vec![
        CargoStep {
            label: "failure bundle diagnostic artifacts",
            command_display: "cargo test -p seaglass-test-harness --test harness_unit failure_bundle_self_test_proves_diagnostic_artifacts_are_useful_and_redacted -- --nocapture",
            args: &[
                "test",
                "-p",
                "seaglass-test-harness",
                "--test",
                "harness_unit",
                DIAGNOSTIC_TEST_FILTER,
                "--",
                "--nocapture",
            ],
        },
        CargoStep {
            label: "capture errors steps json",
            command_display: "cargo test -p seaglass-test-harness --test harness_unit failure_bundle_records_capture_errors_in_steps_json -- --nocapture",
            args: &[
                "test",
                "-p",
                "seaglass-test-harness",
                "--test",
                "harness_unit",
                STEPS_JSON_TEST_FILTER,
                "--",
                "--nocapture",
            ],
        },
        CargoStep {
            label: "artifacts unit tests",
            command_display: "cargo test -p seaglass-test-harness --lib artifacts -- --nocapture",
            args: &[
                "test",
                "-p",
                "seaglass-test-harness",
                "--lib",
                "artifacts",
                "--",
                "--nocapture",
            ],
        },
    ]
}

fn run_step(repo_root: &std::path::Path, step: &CargoStep) -> Result<()> {
    cargo_step(repo_root, step)
        .run()
        .map(|_| ())
        .map_err(|source| Error::CommandFailed {
            step: step.label,
            source,
        })
}

fn cargo_step(repo_root: &std::path::Path, step: &CargoStep) -> crate::command::Spec {
    debug_assert!(!step.label.is_empty());
    debug_assert!(!step.args.is_empty());

    let target_dir = repo_root
        .join(DEFAULT_TARGET_DIR)
        .to_string_lossy()
        .to_string();
    let mut command = crate::command::Spec::new("cargo")
        .current_dir(repo_root)
        .env_default("RUSTC_WRAPPER", "")
        .env_default("CARGO_INCREMENTAL", "0")
        .env_default("CARGO_TARGET_DIR", target_dir)
        .output_limit_bytes(OUTPUT_LIMIT_BYTES);

    for arg in step.args {
        command = command.arg(*arg);
    }
    command
}
