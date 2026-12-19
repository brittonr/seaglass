//! Outbound `0600` BLAKE3-verified file-backed handoff staging for `seaglass.process-port.v1`.
//!
//! Error messages intentionally omit filesystem paths so handoff locations never leak
//! into receipts, reports, or diagnostics.

#[cfg(unix)]
use std::io::Write;
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};

#[cfg(unix)]
static NEXT_HANDOFF_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
#[cfg(unix)]
const MAX_CREATE_ATTEMPTS: usize = 32;

/// RAII guard for a host-created `0600` outbound sink handoff file.
///
/// Unconditionally deletes the handoff file (and any host-created ephemeral `0700` directory)
/// on drop, including on child error or timeout.
#[derive(Debug)]
pub(crate) struct OutboundHandoffFile {
    file_path: std::path::PathBuf,
    owned_temp_dir: Option<std::path::PathBuf>,
}

impl OutboundHandoffFile {
    /// Create a unique `0600` handoff file containing `bytes`.
    ///
    /// Uses `configured_handoff_dir` (verified non-symlink `0700`) when set, or creates
    /// an ephemeral `0700` directory under the host temporary directory otherwise.
    #[cfg(unix)]
    pub(crate) fn create(
        configured_handoff_dir: Option<&std::path::Path>,
        format: seaglass_registry_model::DataPlaneFormat,
        bytes: &[u8],
    ) -> Result<Self, String> {
        debug_assert!(MAX_CREATE_ATTEMPTS > 0);
        let (target_dir, owned_temp_dir) = match configured_handoff_dir {
            Some(dir) => (validate_handoff_dir(dir)?, None),
            None => {
                let ephemeral = create_ephemeral_handoff_dir()?;
                (ephemeral.clone(), Some(ephemeral))
            }
        };

        let (mut file, file_path) = match create_unique_0600_file(&target_dir, format) {
            Ok(created) => created,
            Err(message) => {
                if let Some(dir) = &owned_temp_dir {
                    remove_dir_best_effort(dir);
                }
                return Err(message);
            }
        };

        // Arm RAII cleanup immediately so any write/flush failure still removes the file.
        let guard = Self {
            file_path,
            owned_temp_dir,
        };

        write_and_verify_0600_file(&mut file, bytes)?;
        drop(file);
        debug_assert!(guard.file_path.is_absolute());
        Ok(guard)
    }

    #[cfg(not(unix))]
    pub(crate) fn create(
        _configured_handoff_dir: Option<&std::path::Path>,
        _format: seaglass_registry_model::DataPlaneFormat,
        _bytes: &[u8],
    ) -> Result<Self, String> {
        Err("file-backed process-port handoff requires Unix 0600/0700 permissions".to_string())
    }

    pub(crate) fn path_str(&self) -> Result<&str, String> {
        self.file_path
            .to_str()
            .ok_or_else(|| "process-port handoff path is not valid UTF-8".to_string())
    }
}

impl Drop for OutboundHandoffFile {
    fn drop(&mut self) {
        remove_file_best_effort(&self.file_path);
        if let Some(dir) = &self.owned_temp_dir {
            remove_dir_best_effort(dir);
        }
    }
}

#[cfg(unix)]
fn write_and_verify_0600_file(file: &mut std::fs::File, bytes: &[u8]) -> Result<(), String> {
    file.set_permissions(std::fs::Permissions::from_mode(0o600))
        .map_err(|_| "failed to enforce 0600 mode on process-port handoff file".to_string())?;
    let meta = file
        .metadata()
        .map_err(|_| "failed to inspect process-port handoff file".to_string())?;
    if (meta.permissions().mode() & 0o777) != 0o600 {
        return Err("process-port handoff file did not retain mode 0600".to_string());
    }
    file.write_all(bytes)
        .map_err(|_| "failed to write process-port handoff file".to_string())?;
    file.flush()
        .map_err(|_| "failed to flush process-port handoff file".to_string())?;
    Ok(())
}

#[cfg(unix)]
pub(crate) fn validate_handoff_dir(dir: &std::path::Path) -> Result<std::path::PathBuf, String> {
    debug_assert!(!dir.as_os_str().is_empty());
    if !dir.is_absolute() {
        return Err("process-port handoff_dir must be an absolute directory path".to_string());
    }
    let lmeta = std::fs::symlink_metadata(dir).map_err(|_| {
        "process-port handoff_dir does not exist or cannot be inspected".to_string()
    })?;
    if lmeta.file_type().is_symlink() {
        return Err("process-port handoff_dir must not be a symlink".to_string());
    }
    if !lmeta.is_dir() {
        return Err("process-port handoff_dir must be a directory".to_string());
    }
    if (lmeta.permissions().mode() & 0o777) != 0o700 {
        return Err("process-port handoff_dir must have mode 0700".to_string());
    }
    let canonical = std::fs::canonicalize(dir)
        .map_err(|_| "process-port handoff_dir could not be canonicalized".to_string())?;
    let cmeta = std::fs::symlink_metadata(&canonical).map_err(|_| {
        "process-port handoff_dir canonical path could not be inspected".to_string()
    })?;
    if !has_matching_0700_dir_identity(&lmeta, &cmeta) {
        return Err("process-port handoff_dir failed canonical verification".to_string());
    }
    debug_assert!(canonical.is_absolute());
    Ok(canonical)
}

#[cfg(unix)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "uses non-const std::fs::Metadata and Unix MetadataExt trait methods"
    )
)]
fn has_matching_0700_dir_identity(
    original: &std::fs::Metadata,
    canonical: &std::fs::Metadata,
) -> bool {
    let is_regular_0700_dir = !canonical.file_type().is_symlink()
        && canonical.is_dir()
        && (canonical.permissions().mode() & 0o777) == 0o700;
    let is_same_inode = canonical.dev() == original.dev() && canonical.ino() == original.ino();
    is_regular_0700_dir && is_same_inode
}

#[cfg(unix)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_env,
        reason = "host OS shell reads process temp dir to create ephemeral 0700 handoff directories outside deterministic cores"
    )
)]
fn host_temp_dir() -> std::path::PathBuf {
    std::env::temp_dir()
}

#[cfg(unix)]
fn create_ephemeral_handoff_dir() -> Result<std::path::PathBuf, String> {
    debug_assert!(MAX_CREATE_ATTEMPTS > 0);
    let base = host_temp_dir();
    let pid = std::process::id();
    for _ in 0..MAX_CREATE_ATTEMPTS {
        let id = NEXT_HANDOFF_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let candidate = base.join(format!("seaglass-handoff-{pid}-{id}"));
        match std::fs::DirBuilder::new().mode(0o700).create(&candidate) {
            Ok(()) => {
                if std::fs::set_permissions(&candidate, std::fs::Permissions::from_mode(0o700))
                    .is_err()
                {
                    remove_dir_best_effort(&candidate);
                    return Err("failed to enforce 0700 mode on ephemeral handoff_dir".to_string());
                }
                match validate_handoff_dir(&candidate) {
                    Ok(canonical) => {
                        debug_assert!(canonical.is_absolute());
                        return Ok(canonical);
                    }
                    Err(message) => {
                        remove_dir_best_effort(&candidate);
                        return Err(message);
                    }
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => {
                return Err("failed to create ephemeral 0700 process-port handoff_dir".to_string());
            }
        }
    }
    Err("failed to allocate unique ephemeral process-port handoff_dir".to_string())
}

#[cfg(unix)]
fn create_unique_0600_file(
    dir: &std::path::Path,
    format: seaglass_registry_model::DataPlaneFormat,
) -> Result<(std::fs::File, std::path::PathBuf), String> {
    debug_assert!(dir.is_absolute());
    let pid = std::process::id();
    let ext = match format {
        seaglass_registry_model::DataPlaneFormat::ArrowIpc => "arrow",
        seaglass_registry_model::DataPlaneFormat::Parquet => "parquet",
    };
    for _ in 0..MAX_CREATE_ATTEMPTS {
        let id = NEXT_HANDOFF_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = dir.join(format!("payload-{pid}-{id}.{ext}"));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
        {
            Ok(file) => {
                debug_assert!(path.is_absolute());
                return Ok((file, path));
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => {
                return Err("failed to create 0600 process-port handoff file".to_string());
            }
        }
    }
    Err("failed to allocate unique 0600 process-port handoff file".to_string())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "removes temporary handoff file from OS filesystem at runtime"
    )
)]
fn remove_file_best_effort(path: &std::path::Path) {
    match std::fs::remove_file(path) {
        Ok(()) | Err(_) => {}
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "removes temporary handoff directory from OS filesystem at runtime"
    )
)]
fn remove_dir_best_effort(path: &std::path::Path) {
    match std::fs::remove_dir(path) {
        Ok(()) | Err(_) => {}
    }
}
