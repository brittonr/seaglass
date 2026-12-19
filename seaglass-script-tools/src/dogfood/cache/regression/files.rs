use super::*;

/// Single source of truth for the execution receipt contract version.
const EXPECTED_RECEIPT_SCHEMA_VERSION: u64 =
    seaglass_pipeline::executor::audit_receipt::EXECUTION_RECEIPT_SCHEMA_VERSION as u64;

pub(super) fn run_cli(
    repo_root: &std::path::Path,
    cwd: &std::path::Path,
    args: &[&str],
) -> Result<()> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!cwd.as_os_str().is_empty());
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
        .arg("seaglass-cli")
        .arg("--")
        .args(args)
        .current_dir(cwd)
        .env("CARGO_TARGET_DIR", cargo_target_dir)
        .env("RUSTC_WRAPPER", "")
        .output()
        .map_err(|source| Error::CliSpawn { source })?;
    if output.status.success() {
        Ok(())
    } else {
        Err(Error::CliFailed {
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

pub(super) fn mutate_input_name(path: &std::path::Path) -> Result<()> {
    let text = std::fs::read_to_string(path).map_err(|source| Error::ReadFile {
        path: path.to_path_buf(),
        source,
    })?;
    std::fs::write(path, text.replace("alice", "alicia")).map_err(|source| Error::WriteFile {
        path: path.to_path_buf(),
        source,
    })
}

pub(super) fn remove_file_if_exists(path: &std::path::Path) -> Result<()> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(source) if source.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(Error::RemoveFile {
            path: path.to_path_buf(),
            source,
        }),
    }
}

pub(super) fn assert_receipt_counts(
    path: &std::path::Path,
    expected: ReceiptExpectation,
) -> Result<()> {
    debug_assert!(!path.as_os_str().is_empty());
    debug_assert!(path.components().next().is_some());

    let receipt = read_receipt(path)?;
    if receipt.cache_hits != expected.cache_hits {
        return Err(Error::CacheHits {
            path: path.to_path_buf(),
            expected: expected.cache_hits,
            actual: receipt.cache_hits,
        });
    }
    if receipt.cache_misses != expected.cache_misses {
        return Err(Error::CacheMisses {
            path: path.to_path_buf(),
            expected: expected.cache_misses,
            actual: receipt.cache_misses,
        });
    }
    if receipt.options.enable_cache != expected.cache_enabled {
        return Err(Error::CacheEnabled {
            path: path.to_path_buf(),
            expected: expected.cache_enabled,
            actual: receipt.options.enable_cache,
        });
    }
    if receipt.schema_version != EXPECTED_RECEIPT_SCHEMA_VERSION {
        return Err(Error::SchemaVersion {
            path: path.to_path_buf(),
            expected: EXPECTED_RECEIPT_SCHEMA_VERSION,
            actual: receipt.schema_version,
        });
    }
    if receipt.pipeline_digest.hex.is_empty() {
        return Err(Error::PipelineDigest {
            path: path.to_path_buf(),
        });
    }
    Ok(())
}

fn read_receipt(path: &std::path::Path) -> Result<AuditReceipt> {
    let text = std::fs::read_to_string(path).map_err(|source| Error::ReadFile {
        path: path.to_path_buf(),
        source,
    })?;
    serde_json::from_str(&text).map_err(|source| Error::ParseReceipt {
        path: path.to_path_buf(),
        source,
    })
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

pub(super) struct TempWorkspace {
    pub(super) path: std::path::PathBuf,
}

impl TempWorkspace {
    pub(super) fn create() -> Result<Self> {
        let base = std::env::var_os("TMPDIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let unique = unique_suffix();
        let path = base.join(format!("seaglass-cache-regression.{unique}"));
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
