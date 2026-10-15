const CARGO_BIN: &str = "cargo";
const CARGO_TARGET_DIR_ENV: &str = "CARGO_TARGET_DIR";
const CLIPPY_SUBCOMMAND: &str = "clippy";
const COMMAND_OUTPUT_LIMIT_KIB: u64 = 64;
const DEFAULT_TEST_RUNNER: &str = "wasm-bindgen-test-runner";
const DEFAULT_TEST_TIMEOUT_SECS: &str = "60";
const FORMAT_DISPLAY: &str = "cargo fmt --check";
const FORMAT_LABEL: &str = "format";
const FORMAT_SUBCOMMAND: &str = "fmt";
const HARNESS_DIR: &str = "seaglass-web/wasm-shell-harness";
const KIBIBYTE_BYTES: u64 = 1024;
const LOCKED_ARG: &str = "--locked";
const RUSTC_WRAPPER_ENV: &str = "RUSTC_WRAPPER";
const TARGET_ARG: &str = "--target";
const TARGET_DIR: &str = "target/wasm-shell-harness";
const TEST_RUNNER_ENV: &str = "CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER";
const TEST_SUBCOMMAND: &str = "test";
const TIMEOUT_ENV: &str = "WASM_BINDGEN_TEST_TIMEOUT";
const WASM_CLIPPY_DISPLAY: &str =
    "cargo clippy --target wasm32-unknown-unknown --locked --all-targets -- -D warnings";
const WASM_CLIPPY_LABEL: &str = "wasm clippy";
const WASM_TARGET: &str = "wasm32-unknown-unknown";
const WASM_TEST_DISPLAY: &str = "CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner WASM_BINDGEN_TEST_TIMEOUT=60 cargo test --target wasm32-unknown-unknown --locked";
const WASM_TEST_LABEL: &str = "wasm-bindgen tests";

const COMMAND_OUTPUT_LIMIT_BYTES: u64 = COMMAND_OUTPUT_LIMIT_KIB.saturating_mul(KIBIBYTE_BYTES);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub harness_dir: std::path::PathBuf,
    pub steps: Vec<Step>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub label: &'static str,
    pub command_display: &'static str,
    kind: StepKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StepKind {
    Format,
    BindgenTests,
    Clippy,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("WASM shell harness directory does not exist: {path}")]
    MissingHarnessDir { path: String },
    #[error("WASM shell harness step failed: {step}\n{source}")]
    CommandFailed {
        step: &'static str,
        source: crate::command::Error,
    },
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn check(repo_root: &std::path::Path) -> Result<Report> {
    let harness_dir = repo_root.join(HARNESS_DIR);
    if !harness_dir.is_dir() {
        return Err(Error::MissingHarnessDir {
            path: harness_dir.display().to_string(),
        });
    }

    let steps = planned_steps();
    for step in &steps {
        run_step(repo_root, &harness_dir, step)?;
    }

    Ok(Report { harness_dir, steps })
}

pub fn planned_steps() -> Vec<Step> {
    vec![
        Step {
            label: FORMAT_LABEL,
            command_display: FORMAT_DISPLAY,
            kind: StepKind::Format,
        },
        Step {
            label: WASM_TEST_LABEL,
            command_display: WASM_TEST_DISPLAY,
            kind: StepKind::BindgenTests,
        },
        Step {
            label: WASM_CLIPPY_LABEL,
            command_display: WASM_CLIPPY_DISPLAY,
            kind: StepKind::Clippy,
        },
    ]
}

fn run_step(repo_root: &std::path::Path, harness_dir: &std::path::Path, step: &Step) -> Result<()> {
    let target_dir = repo_root.join(TARGET_DIR).to_string_lossy().to_string();
    let command = command_for_step(harness_dir, &target_dir, step.kind);
    command
        .run()
        .map(|_| ())
        .map_err(|source| Error::CommandFailed {
            step: step.label,
            source,
        })
}

fn command_for_step(
    harness_dir: &std::path::Path,
    target_dir: &str,
    kind: StepKind,
) -> crate::command::Spec {
    match kind {
        StepKind::Format => format_command(harness_dir, target_dir),
        StepKind::BindgenTests => bindgen_test_command(harness_dir, target_dir),
        StepKind::Clippy => clippy_command(harness_dir, target_dir),
    }
}

fn format_command(harness_dir: &std::path::Path, target_dir: &str) -> crate::command::Spec {
    crate::command::Spec::new(CARGO_BIN)
        .arg(FORMAT_SUBCOMMAND)
        .arg("--check")
        .current_dir(harness_dir)
        .env_default(RUSTC_WRAPPER_ENV, "")
        .env_default(CARGO_TARGET_DIR_ENV, target_dir)
}

fn bindgen_test_command(harness_dir: &std::path::Path, target_dir: &str) -> crate::command::Spec {
    crate::command::Spec::new(CARGO_BIN)
        .arg(TEST_SUBCOMMAND)
        .arg(TARGET_ARG)
        .arg(WASM_TARGET)
        .arg(LOCKED_ARG)
        .current_dir(harness_dir)
        .env_default(RUSTC_WRAPPER_ENV, "")
        .env_default(CARGO_TARGET_DIR_ENV, target_dir)
        .env_default(TEST_RUNNER_ENV, DEFAULT_TEST_RUNNER)
        .env_default(TIMEOUT_ENV, DEFAULT_TEST_TIMEOUT_SECS)
        .output_limit_bytes(COMMAND_OUTPUT_LIMIT_BYTES)
}

fn clippy_command(harness_dir: &std::path::Path, target_dir: &str) -> crate::command::Spec {
    crate::command::Spec::new(CARGO_BIN)
        .arg(CLIPPY_SUBCOMMAND)
        .arg(TARGET_ARG)
        .arg(WASM_TARGET)
        .arg(LOCKED_ARG)
        .arg("--all-targets")
        .arg("--")
        .arg("-D")
        .arg("warnings")
        .current_dir(harness_dir)
        .env_default(RUSTC_WRAPPER_ENV, "")
        .env_default(CARGO_TARGET_DIR_ENV, target_dir)
        .output_limit_bytes(COMMAND_OUTPUT_LIMIT_BYTES)
}

#[cfg(test)]
mod tests {
    const EXPECTED_STEP_COUNT: usize = 3;
    const FORMAT_STEP_INDEX: usize = 0;
    const TEST_STEP_INDEX: usize = 1;
    const CLIPPY_STEP_INDEX: usize = 2;

    #[test]
    fn plans_legacy_steps_in_order() {
        let steps = super::planned_steps();

        assert_eq!(steps.len(), EXPECTED_STEP_COUNT);
        assert_eq!(
            steps[FORMAT_STEP_INDEX].command_display,
            super::FORMAT_DISPLAY
        );
        assert!(steps[TEST_STEP_INDEX]
            .command_display
            .contains("cargo test --target wasm32-unknown-unknown --locked"));
        assert!(steps[TEST_STEP_INDEX]
            .command_display
            .contains("WASM_BINDGEN_TEST_TIMEOUT=60"));
        assert!(steps[CLIPPY_STEP_INDEX]
            .command_display
            .contains(super::WASM_CLIPPY_DISPLAY));
    }

    #[test]
    fn reports_missing_directory() {
        let temp = tempfile::tempdir().expect("tempdir");

        let failure = super::check(temp.path()).expect_err("missing dir");

        assert!(failure.to_string().contains("WASM shell harness directory"));
        assert!(failure
            .to_string()
            .contains("seaglass-web/wasm-shell-harness"));
    }
}
