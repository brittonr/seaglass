use super::*;

pub(super) struct PipelineRequest<'a> {
    pub(super) source: &'a std::path::Path,
    pub(super) target: &'a std::path::Path,
    pub(super) format: &'a str,
    pub(super) output: &'a str,
}

pub(super) fn make_pipeline(request: PipelineRequest<'_>) -> Result<()> {
    debug_assert!(!request.source.as_os_str().is_empty());
    debug_assert!(!request.target.as_os_str().is_empty());
    debug_assert!(!request.format.is_empty());
    debug_assert!(!request.output.is_empty());

    let text = std::fs::read_to_string(request.source).map_err(|source_error| Error::ReadFile {
        path: request.source.to_path_buf(),
        source: source_error,
    })?;
    let updated = text
        .replace(
            "output_file = \"output.csv\"",
            &format!("output_file = \"{}\"", request.output),
        )
        .replace(
            "output_format = \"csv\"",
            &format!("output_format = \"{}\"", request.format),
        );
    std::fs::write(request.target, updated).map_err(|source_error| Error::WriteFile {
        path: request.target.to_path_buf(),
        source: source_error,
    })
}

pub(super) fn run_cli(
    repo_root: &std::path::Path,
    cwd: &std::path::Path,
    args: &[&str],
) -> Result<()> {
    run_cargo_bin(repo_root, cwd, "seaglass-cli", args)
}

pub(super) fn run_headless(
    repo_root: &std::path::Path,
    cwd: &std::path::Path,
    args: &[&str],
) -> Result<()> {
    let mut replayable_args = args.to_vec();
    replayable_args.push("--execution-timestamp");
    replayable_args.push(REPLAYABLE_AUDIT_RECEIPT_TIMESTAMP);
    run_cargo_bin(repo_root, cwd, "seaglass-run", &replayable_args)
}

fn run_cargo_bin(
    repo_root: &std::path::Path,
    cwd: &std::path::Path,
    bin: &'static str,
    args: &[&str],
) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!cwd.as_os_str().is_empty());
    debug_assert!(!bin.is_empty());
    debug_assert!(!args.is_empty());

    let cargo_target_dir = std::env::var_os("CARGO_TARGET_DIR").unwrap_or_else(|| {
        let mut target = std::ffi::OsString::from(repo_root.as_os_str());
        target.push("/target");
        target
    });
    let output = std::process::Command::new("cargo")
        .arg("run")
        .arg("--manifest-path")
        .arg(repo_root.join("Cargo.toml"))
        .arg("-p")
        .arg("seaglass-cli")
        .arg("--bin")
        .arg(bin)
        .arg("--")
        .args(args)
        .current_dir(cwd)
        .env("CARGO_TARGET_DIR", cargo_target_dir)
        .env("RUSTC_WRAPPER", "")
        .output()
        .map_err(|source| Error::CommandSpawn {
            program: bin,
            source,
        })?;
    if output.status.success() {
        Ok(())
    } else {
        Err(Error::CommandFailed {
            program: bin,
            status: output.status.code(),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        })
    }
}

pub(super) fn copy_fixture(
    root: &std::path::Path,
    relative: &str,
    to: &std::path::Path,
) -> Result<()> {
    let from = root.join(relative);
    std::fs::copy(&from, to)
        .map(|_| ())
        .map_err(|source| Error::CopyFixture {
            from,
            to: to.to_path_buf(),
            source,
        })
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

pub(super) fn assert_transformed_output(path: &std::path::Path, expected: &str) -> Result<()> {
    let text = std::fs::read_to_string(path).map_err(|source| Error::ReadFile {
        path: path.to_path_buf(),
        source,
    })?;
    if text.is_empty() || !text.contains(expected) {
        return Err(Error::OutputMissing {
            path: path.to_path_buf(),
            expected: expected.to_string(),
        });
    }
    Ok(())
}

pub(super) fn assert_json_output(path: &std::path::Path) -> Result<()> {
    assert!(!path.as_os_str().is_empty(), "output path is required");
    assert!(path.extension().is_some(), "output extension is required");

    let text = std::fs::read_to_string(path).map_err(|source| Error::ReadFile {
        path: path.to_path_buf(),
        source,
    })?;
    let value: serde_json::Value =
        serde_json::from_str(&text).map_err(|source| Error::ParseJson {
            path: path.to_path_buf(),
            source,
        })?;
    let serialized = value.to_string();
    assert_contains_marker(Contains {
        path,
        text: &serialized,
        expected: "ALICE",
    })?;
    assert_contains_marker(Contains {
        path,
        text: &serialized,
        expected: "BOB",
    })
}

pub(super) fn assert_parquet_output(path: &std::path::Path) -> Result<()> {
    let blob = std::fs::read(path).map_err(|source| Error::ReadFile {
        path: path.to_path_buf(),
        source,
    })?;
    if blob.len() <= 8 || !blob.starts_with(b"PAR1") || !blob.ends_with(b"PAR1") {
        return Err(Error::ParquetMagic {
            path: path.to_path_buf(),
        });
    }
    Ok(())
}

pub(super) fn assert_xml_output(path: &std::path::Path) -> Result<()> {
    assert!(!path.as_os_str().is_empty(), "output path is required");
    assert!(path.extension().is_some(), "output extension is required");

    let text = std::fs::read_to_string(path).map_err(|source| Error::ReadFile {
        path: path.to_path_buf(),
        source,
    })?;
    let trimmed = text.trim_start();
    if !trimmed.starts_with('<') || !text.contains('>') {
        return Err(Error::XmlShape {
            path: path.to_path_buf(),
        });
    }
    assert_contains_marker(Contains {
        path,
        text: &text,
        expected: "ALICE",
    })?;
    assert_contains_marker(Contains {
        path,
        text: &text,
        expected: "BOB",
    })
}

pub(super) fn assert_xlsx_output(path: &std::path::Path) -> Result<()> {
    let bytes = std::fs::read(path).map_err(|source| Error::ReadFile {
        path: path.to_path_buf(),
        source,
    })?;
    if !bytes.starts_with(b"PK")
        || !bytes
            .windows(b"xl/workbook.xml".len())
            .any(|window| window == b"xl/workbook.xml")
    {
        return Err(Error::MissingArtifact {
            path: path.to_path_buf(),
        });
    }
    Ok(())
}

struct Contains<'a> {
    path: &'a std::path::Path,
    text: &'a str,
    expected: &'a str,
}

fn assert_contains_marker(input: Contains<'_>) -> Result<()> {
    if !input.text.contains(input.expected) {
        return Err(Error::OutputMissing {
            path: input.path.to_path_buf(),
            expected: input.expected.to_string(),
        });
    }
    Ok(())
}

pub(super) struct TempWorkspace {
    pub(super) path: std::path::PathBuf,
}

impl TempWorkspace {
    pub(super) fn create() -> Result<Self> {
        let base = std::env::var_os("TMPDIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let path = base.join(format!("seaglass-file-format-matrix.{}", unique_suffix()));
        std::fs::create_dir(&path).map_err(|source| Error::CreateTempDir {
            path: path.clone(),
            source,
        })?;
        Ok(Self { path })
    }
}

impl Drop for TempWorkspace {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn unique_suffix() -> String {
    let unique_id = TEMP_WORKSPACE_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("{}-{unique_id}", std::process::id())
}
