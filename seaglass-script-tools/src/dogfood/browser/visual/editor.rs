#[cfg(test)]
use std::fmt::Write as _;

const SUCCESS_MESSAGE: &str =
    "dogfood browser visual-editor passed: interaction_pipeline visual_regression";
const BOUNDARY_SELF_TEST_MESSAGE: &str =
    "browser visual-editor boundary self-test passed: required tests present current receipt protected";
const INTERACTION_TESTS_PATH: &str = "seaglass-test-harness/tests/interactionpipeline.rs";
const VISUAL_TESTS_PATH: &str = "seaglass-test-harness/tests/visualregression.rs";
const CURRENT_PROFILE_RECEIPT: &str =
    "evidence/final/2026-10-02-browser-visual-editor-omp-current-summary.txt";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequiredTest {
    pub path: &'static str,
    pub name: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NextestInvocation {
    pub package: &'static str,
    pub expression: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub required_tests: usize,
    pub nextest_invocations: usize,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("usage: scripts/check-dogfood-browser-visual-editor.sh [--self-test-boundaries]")]
    Usage,
    #[error("failed to read {path}: {source}")]
    ReadFile {
        path: String,
        source: std::io::Error,
    },
    #[error("missing required browser visual-editor test {name} in {path}")]
    MissingRequiredTest { path: String, name: &'static str },
    #[error("browser visual-editor receipt {path} missing required marker {marker:?}")]
    MissingReceiptMarker {
        path: &'static str,
        marker: &'static str,
    },
    #[error("app server command failed: {source}")]
    AppServeFailed { source: crate::command::Error },
    #[error("OMP browser bridge unavailable at {url}; use OMP JavaScript Eval with %load ./scripts/omp-browser-bridge.js and await runOmpBrowserRail({{ command: ['./scripts/check-dogfood-browser-visual-editor.sh'] }})")]
    BridgeUnavailable { url: String },
    #[error("nextest command failed: {source}")]
    NextestFailed { source: crate::command::Error },
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn run(repo_root: &std::path::Path, args: &[String]) -> Result<Report> {
    match args {
        [] => run_live(repo_root),
        [flag] if flag == "--self-test-boundaries" => markers::boundary_self_test(repo_root),
        _ => Err(Error::Usage),
    }
}

fn run_live(repo_root: &std::path::Path) -> Result<Report> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!nextest_invocations().is_empty());

    required::validate(repo_root)?;
    process::require_omp_browser()?;
    if let Err(error) = process::stop_app(repo_root) {
        eprintln!(
            "warning: failed to stop existing app server before browser visual-editor check: {error}"
        );
    }
    process::start_app(repo_root)?;

    let target_dir = process::cargo_target_dir(repo_root);
    let mut first_error = None;
    for invocation in nextest_invocations() {
        if let Err(error) = process::run_nextest(repo_root, &target_dir, invocation) {
            first_error = Some(error);
            break;
        }
    }
    let cleanup_result = process::stop_app(repo_root);

    if let Some(error) = first_error {
        return Err(error);
    }
    if let Err(error) = cleanup_result {
        eprintln!("warning: failed to stop app server after browser visual-editor check: {error}");
    }

    println!("{SUCCESS_MESSAGE}");
    Ok(Report {
        required_tests: required_tests().len(),
        nextest_invocations: nextest_invocations().len(),
    })
}

pub fn success_message() -> &'static str {
    SUCCESS_MESSAGE
}

pub fn required_tests() -> &'static [RequiredTest] {
    &[
        RequiredTest {
            path: INTERACTION_TESTS_PATH,
            name: "interaction_pipeline_add_node",
        },
        RequiredTest {
            path: INTERACTION_TESTS_PATH,
            name: "interaction_pipeline_connect_nodes",
        },
        RequiredTest {
            path: INTERACTION_TESTS_PATH,
            name: "interaction_pipeline_delete_node",
        },
        RequiredTest {
            path: INTERACTION_TESTS_PATH,
            name: "interaction_pipeline_delete_without_selection_does_not_panic",
        },
        RequiredTest {
            path: VISUAL_TESTS_PATH,
            name: "visual_pipeline_editor",
        },
        RequiredTest {
            path: VISUAL_TESTS_PATH,
            name: "visual_flow_view",
        },
        RequiredTest {
            path: VISUAL_TESTS_PATH,
            name: "visual_empty_pipeline",
        },
        RequiredTest {
            path: VISUAL_TESTS_PATH,
            name: "visual_connected_pipeline",
        },
        RequiredTest {
            path: VISUAL_TESTS_PATH,
            name: "visual_sql_editor_open",
        },
        RequiredTest {
            path: VISUAL_TESTS_PATH,
            name: "visual_validation_panel",
        },
        RequiredTest {
            path: VISUAL_TESTS_PATH,
            name: "visual_data_table_region",
        },
        RequiredTest {
            path: VISUAL_TESTS_PATH,
            name: "visual_status_bar_region",
        },
        RequiredTest {
            path: VISUAL_TESTS_PATH,
            name: "visual_transformation_controls_region",
        },
    ]
}

pub fn nextest_invocations() -> &'static [NextestInvocation] {
    &[
        NextestInvocation {
            package: "seaglass-test-harness",
            expression: "test(interaction_pipeline_)",
        },
        NextestInvocation {
            package: "seaglass-test-harness",
            expression: "test(visual_)",
        },
    ]
}

pub fn exit_code_for_error(error: &Error) -> std::process::ExitCode {
    match error {
        Error::AppServeFailed { source } | Error::NextestFailed { source } => {
            process::command_exit_code(source)
        }
        Error::ReadFile { .. }
        | Error::MissingRequiredTest { .. }
        | Error::MissingReceiptMarker { .. }
        | Error::BridgeUnavailable { .. }
        | Error::Usage => std::process::ExitCode::FAILURE,
    }
}

#[path = "editor/markers.rs"]
mod markers;
#[path = "editor/process.rs"]
mod process;
#[path = "editor/required.rs"]
mod required;

#[cfg(test)]
#[path = "editor/tests.rs"]
mod tests;
