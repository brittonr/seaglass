use super::*;

pub(super) fn command_exit_code(error: &crate::command::Error) -> std::process::ExitCode {
    match error {
        crate::command::Error::Failed {
            status: Some(code), ..
        } => u8::try_from(*code)
            .map(std::process::ExitCode::from)
            .unwrap_or(std::process::ExitCode::FAILURE),
        crate::command::Error::Spawn { .. }
        | crate::command::Error::Failed { status: None, .. } => std::process::ExitCode::FAILURE,
    }
}
pub(super) fn require_omp_browser() -> Result<()> {
    let port = std::env::var("SEAGLASS_OMP_BROWSER_PORT").unwrap_or_else(|_| "8234".to_string());
    let url = format!("http://127.0.0.1:{port}/v1/tabs");
    let ready = std::process::Command::new("curl")
        .args(["--fail", "--silent", "--show-error", "--max-time", "5", &url])
        .output();
    if ready.is_ok_and(|result| {
        result.status.success()
            && serde_json::from_slice::<serde_json::Value>(&result.stdout)
                .ok()
                .and_then(|body| body.get("tabs")?.as_array().cloned())
                .is_some()
    }) {
        Ok(())
    } else {
        Err(Error::BridgeUnavailable { url })
    }
}

pub(super) fn stop_app(repo_root: &std::path::Path) -> Result<()> {
    run_app_serve(repo_root, &["--stop"])
}

pub(super) fn start_app(repo_root: &std::path::Path) -> Result<()> {
    run_app_serve(repo_root, &["--daemon"])
}

fn run_app_serve(repo_root: &std::path::Path, args: &[&str]) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!args.is_empty());

    let status = std::process::Command::new("scripts/serve-app.sh")
        .args(args)
        .current_dir(repo_root)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map_err(|source| Error::AppServeFailed {
            source: crate::command::Error::Spawn {
                program: "scripts/serve-app.sh".to_string(),
                source,
            },
        })?;

    if status.success() {
        Ok(())
    } else {
        Err(Error::AppServeFailed {
            source: crate::command::Error::Failed {
                program: "scripts/serve-app.sh".to_string(),
                status: status.code(),
                stdout: String::new(),
                stderr: String::new(),
            },
        })
    }
}

pub(super) fn run_nextest(
    repo_root: &std::path::Path,
    target_dir: &std::path::Path,
    invocation: &NextestInvocation,
) -> Result<()> {
    crate::command::Spec::new("cargo")
        .arg("nextest")
        .arg("run")
        .arg("--manifest-path")
        .arg(repo_root.join("Cargo.toml").display().to_string())
        .arg("-p")
        .arg(invocation.package)
        .arg("-E")
        .arg(invocation.expression)
        .arg("--run-ignored")
        .arg("all")
        .arg("--test-threads")
        .arg("1")
        .arg("--build-jobs")
        .arg("1")
        .arg("--no-fail-fast")
        .current_dir(repo_root)
        .env_default("CARGO_TARGET_DIR", target_dir.display().to_string())
        .env_default("RUSTC_WRAPPER", "")
        .env_default("CARGO_INCREMENTAL", "0")
        .output_limit_bytes(64 * 1024)
        .run()
        .map(|_| ())
        .map_err(|source| Error::NextestFailed { source })
}

pub(super) fn cargo_target_dir(repo_root: &std::path::Path) -> std::path::PathBuf {
    cargo_target_dir_from(repo_root, std::env::var_os("CARGO_TARGET_DIR"))
}

pub(super) fn cargo_target_dir_from(
    repo_root: &std::path::Path,
    configured: Option<std::ffi::OsString>,
) -> std::path::PathBuf {
    configured
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| repo_root.join("target/dogfood-browser-visual-editor"))
}
