use super::*;
use std::io::Write;

pub(super) fn write_stdout_pipeline(temp_dir: &std::path::Path, output: &Output) -> Result<()> {
    debug_assert!(!temp_dir.as_os_str().is_empty());
    debug_assert!(!output.stdout.is_empty());

    let stdout_path = temp_dir.join("stdout-pipeline.json");
    std::fs::write(&stdout_path, &output.stdout).map_err(|source| Error::ReadFile {
        path: stdout_path.clone(),
        source,
    })?;
    assert_json_pipeline_text(&stdout_path, &output.stdout)
}

pub(super) fn invoke(
    repo_root: &std::path::Path,
    cwd: &std::path::Path,
    args: &[&str],
) -> Result<Output> {
    invoke_with_stdin(repo_root, cwd, args, "")
}

pub(super) fn invoke_with_stdin(
    repo_root: &std::path::Path,
    cwd: &std::path::Path,
    args: &[&str],
    stdin_text: &str,
) -> Result<Output> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(args.iter().all(|arg| !arg.is_empty()));

    let cargo_target_dir = std::env::var_os("CARGO_TARGET_DIR").unwrap_or_else(|| {
        let mut target = std::ffi::OsString::from(repo_root.as_os_str());
        target.push("/target");
        target
    });
    let mut child = std::process::Command::new("cargo")
        .arg("run")
        .arg("--manifest-path")
        .arg(repo_root.join("Cargo.toml"))
        .arg("-p")
        .arg("seaglass-cli")
        .arg("--bin")
        .arg("seaglass-cli")
        .arg("--")
        .args(args)
        .current_dir(cwd)
        .env("CARGO_TARGET_DIR", cargo_target_dir)
        .env("RUSTC_WRAPPER", "")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|source| Error::CliSpawn { source })?;

    if !stdin_text.is_empty() {
        let mut stdin = child.stdin.take().ok_or(Error::CliStdinUnavailable)?;
        stdin
            .write_all(stdin_text.as_bytes())
            .map_err(|source| Error::WriteStdin { source })?;
    }

    let output = child
        .wait_with_output()
        .map_err(|source| Error::CliSpawn { source })?;
    let captured = Output {
        status: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    };
    if output.status.success() {
        Ok(captured)
    } else {
        Err(Error::CliFailed {
            status: captured.status,
            stdout: captured.stdout,
            stderr: captured.stderr,
        })
    }
}
pub(super) fn assert_non_empty(path: &std::path::Path) -> Result<()> {
    let metadata = std::fs::metadata(path).map_err(|source| Error::ReadFile {
        path: path.to_path_buf(),
        source,
    })?;
    if metadata.len() == 0 {
        return Err(Error::MissingArtifact {
            path: path.to_path_buf(),
        });
    }
    Ok(())
}

pub(super) fn assert_output_contains(
    label: &'static str,
    output: &Output,
    expected: &str,
) -> Result<()> {
    if output.stdout.contains(expected) || output.stderr.contains(expected) {
        return Ok(());
    }
    Err(Error::MissingText {
        path: std::path::PathBuf::from(label),
        expected: expected.to_string(),
    })
}

pub(super) fn assert_json_pipeline(path: &std::path::Path) -> Result<()> {
    let text = std::fs::read_to_string(path).map_err(|source| Error::ReadFile {
        path: path.to_path_buf(),
        source,
    })?;
    assert_json_pipeline_text(path, &text)
}

pub(super) fn assert_json_pipeline_text(path: &std::path::Path, text: &str) -> Result<()> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|source| Error::ParseJson {
            path: path.to_path_buf(),
            source,
        })?;
    if !value.is_object() {
        return Err(Error::MissingPipelineMarker {
            path: path.to_path_buf(),
        });
    }
    if !value.to_string().to_lowercase().contains("pipeline") {
        return Err(Error::MissingPipelineMarker {
            path: path.to_path_buf(),
        });
    }
    Ok(())
}
