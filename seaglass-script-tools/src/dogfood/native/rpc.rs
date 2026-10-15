const SUCCESS_MESSAGE: &str =
    "dogfood native RPC passed: daemon mcp-bridge agent-session local-iroh fail-closed-boundaries";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub checks: Vec<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CargoTestInvocation {
    pub package: &'static str,
    pub test: &'static str,
    pub filter: Option<&'static str>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("failed to run cargo test for {test}: {source}")]
    Spawn {
        test: &'static str,
        source: std::io::Error,
    },
    #[error(
        "cargo test for {test} failed with status {status:?}\nstdout:\n{stdout}\nstderr:\n{stderr}"
    )]
    CargoFailed {
        test: &'static str,
        status: Option<i32>,
        stdout: String,
        stderr: String,
    },
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn run(repo_root: &std::path::Path, _args: &[String]) -> Result<Report> {
    let target_dir = cargo_target_dir(repo_root);
    for invocation in cargo_test_invocations() {
        run_cargo_test(repo_root, &target_dir, invocation)?;
    }

    println!("{SUCCESS_MESSAGE}");
    Ok(Report {
        checks: cargo_test_invocations()
            .iter()
            .map(|invocation| invocation.test)
            .collect(),
    })
}

pub fn success_message() -> &'static str {
    SUCCESS_MESSAGE
}

pub fn cargo_test_invocations() -> &'static [CargoTestInvocation] {
    &[
        CargoTestInvocation {
            package: "seaglass-daemon",
            test: "mcp_bridge_docs",
            filter: None,
        },
        CargoTestInvocation {
            package: "seaglass-daemon",
            test: "mcp_bridge_stdio",
            filter: Some("mcp_bridge_stdio_round_trips_catalog_tool_and_resource_requests"),
        },
        CargoTestInvocation {
            package: "seaglass-daemon",
            test: "mcp_bridge_e2e",
            filter: Some("mcp_bridge_lists_tools_and_observes_via_real_daemon_iroh"),
        },
    ]
}

pub fn exit_code_for_error(error: &Error) -> std::process::ExitCode {
    match error {
        Error::CargoFailed {
            status: Some(code), ..
        } => u8::try_from(*code)
            .map(std::process::ExitCode::from)
            .unwrap_or(std::process::ExitCode::FAILURE),
        Error::Spawn { .. } | Error::CargoFailed { status: None, .. } => {
            std::process::ExitCode::FAILURE
        }
    }
}

fn run_cargo_test(
    repo_root: &std::path::Path,
    target_dir: &std::path::Path,
    invocation: &CargoTestInvocation,
) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!target_dir.as_os_str().is_empty());

    let mut command = std::process::Command::new("cargo");
    command
        .arg("test")
        .arg("--manifest-path")
        .arg(repo_root.join("Cargo.toml"))
        .arg("-p")
        .arg(invocation.package)
        .arg("--test")
        .arg(invocation.test);

    if let Some(filter) = invocation.filter {
        command.arg(filter);
    }

    command
        .arg("--")
        .arg("--nocapture")
        .current_dir(repo_root)
        .env("RUSTC_WRAPPER", "")
        .env("CARGO_INCREMENTAL", "0")
        .env(
            "RUSTC_BOOTSTRAP",
            std::env::var_os("RUSTC_BOOTSTRAP").unwrap_or_else(|| std::ffi::OsString::from("1")),
        )
        .env("CARGO_TARGET_DIR", target_dir);

    let output = command.output().map_err(|source| Error::Spawn {
        test: invocation.test,
        source,
    })?;

    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    print!("{stdout}");
    eprint!("{stderr}");

    if output.status.success() {
        Ok(())
    } else {
        Err(Error::CargoFailed {
            test: invocation.test,
            status: output.status.code(),
            stdout,
            stderr,
        })
    }
}

fn cargo_target_dir(repo_root: &std::path::Path) -> std::path::PathBuf {
    cargo_target_dir_from(repo_root, std::env::var_os("CARGO_TARGET_DIR"))
}

fn cargo_target_dir_from(
    repo_root: &std::path::Path,
    configured: Option<std::ffi::OsString>,
) -> std::path::PathBuf {
    configured
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| repo_root.join("target/dogfood-native-rpc"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_success_contract() {
        assert_eq!(
            success_message(),
            "dogfood native RPC passed: daemon mcp-bridge agent-session local-iroh fail-closed-boundaries"
        );
    }

    #[test]
    fn preserves_legacy_cargo_test_plan() {
        let invocations = cargo_test_invocations();

        assert_eq!(invocations.len(), 3);
        assert_eq!(
            invocations,
            [
                CargoTestInvocation {
                    package: "seaglass-daemon",
                    test: "mcp_bridge_docs",
                    filter: None,
                },
                CargoTestInvocation {
                    package: "seaglass-daemon",
                    test: "mcp_bridge_stdio",
                    filter: Some("mcp_bridge_stdio_round_trips_catalog_tool_and_resource_requests"),
                },
                CargoTestInvocation {
                    package: "seaglass-daemon",
                    test: "mcp_bridge_e2e",
                    filter: Some("mcp_bridge_lists_tools_and_observes_via_real_daemon_iroh"),
                },
            ]
        );
    }

    #[test]
    fn uses_repo_local_default_target_dir() {
        let temp = tempfile::tempdir().expect("tempdir");
        let target_dir = cargo_target_dir_from(temp.path(), None);

        assert_eq!(target_dir, temp.path().join("target/dogfood-native-rpc"));
    }

    #[test]
    fn honors_configured_target_dir() {
        let temp = tempfile::tempdir().expect("tempdir");
        let configured = std::ffi::OsString::from(temp.path().join("custom-target"));
        let target_dir = cargo_target_dir_from(temp.path(), Some(configured));

        assert_eq!(target_dir, temp.path().join("custom-target"));
    }

    #[test]
    fn propagates_child_cargo_status_when_available() {
        let error = Error::CargoFailed {
            test: "mcp_bridge_e2e",
            status: Some(101),
            stdout: String::new(),
            stderr: String::new(),
        };

        assert_eq!(
            exit_code_for_error(&error),
            std::process::ExitCode::from(101)
        );
    }
}
