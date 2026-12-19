//! Fail-closed inbound `artifact_ref` reader for `seaglass.process-port.v1`.
//!
//! Error messages intentionally omit filesystem paths so handoff locations never leak
//! into receipts, reports, or diagnostics.

#[cfg(unix)]
use std::io::Read;
#[cfg(unix)]
use std::os::unix::fs::{MetadataExt, PermissionsExt};

/// Verified parameters for reading an inbound child `artifact_ref` payload.
#[derive(Debug, Clone, Copy)]
pub(crate) struct InboundHandoffSpec<'a> {
    pub(crate) artifact_ref: &'a str,
    pub(crate) expected_byte_count: u64,
    pub(crate) max_payload_bytes: u64,
    pub(crate) expected_data_hash: &'a str,
}

/// Fail-closed reader for an inbound child `artifact_ref` file inside `configured_handoff_dir`.
#[cfg(unix)]
pub(crate) fn read_inbound_handoff_file(
    configured_handoff_dir: Option<&std::path::Path>,
    spec: InboundHandoffSpec<'_>,
) -> Result<Vec<u8>, String> {
    debug_assert!(!spec.expected_data_hash.is_empty());
    let Some(handoff_dir) = configured_handoff_dir else {
        return Err(
            "process-port artifact_ref rejected: host handoff_dir is not configured".to_string(),
        );
    };
    let canonical_dir = super::staging::validate_handoff_dir(handoff_dir)?;
    seaglass_registry_model::validate_process_port_artifact_ref(spec.artifact_ref)
        .map_err(|error| error.message)?;
    if spec.expected_byte_count > spec.max_payload_bytes {
        return Err("process-port artifact_ref byte_count exceeds max_payload_bytes".to_string());
    }

    let candidate = resolve_candidate_path(&canonical_dir, spec.artifact_ref)?;
    let file = open_and_check_file_meta(&candidate, spec.expected_byte_count)?;
    let bytes = read_and_check_bytes(file, spec)?;
    debug_assert_eq!(bytes.len() as u64, spec.expected_byte_count);
    Ok(bytes)
}

#[cfg(not(unix))]
pub(crate) fn read_inbound_handoff_file(
    _configured_handoff_dir: Option<&std::path::Path>,
    _spec: InboundHandoffSpec<'_>,
) -> Result<Vec<u8>, String> {
    Err("file-backed process-port handoff requires Unix 0600/0700 permissions".to_string())
}

#[cfg(unix)]
fn resolve_candidate_path(
    canonical_dir: &std::path::Path,
    artifact_ref: &str,
) -> Result<std::path::PathBuf, String> {
    debug_assert!(canonical_dir.is_absolute());
    let ref_path = std::path::Path::new(artifact_ref);
    let has_traversal = ref_path.components().any(|component| {
        matches!(
            component,
            std::path::Component::ParentDir | std::path::Component::CurDir
        )
    });
    if !ref_path.is_absolute() || has_traversal {
        return Err("process-port artifact_ref must be a clean absolute file path".to_string());
    }
    let Some(parent) = ref_path.parent() else {
        return Err("process-port artifact_ref must have a parent directory".to_string());
    };
    let Some(file_name) = ref_path.file_name() else {
        return Err("process-port artifact_ref must name a regular file".to_string());
    };

    let parent_lmeta = std::fs::symlink_metadata(parent).map_err(|_| {
        "process-port artifact_ref parent directory could not be inspected".to_string()
    })?;
    if parent_lmeta.file_type().is_symlink() || !parent_lmeta.is_dir() {
        return Err("process-port artifact_ref parent must be a non-symlink directory".to_string());
    }
    let canonical_parent = std::fs::canonicalize(parent).map_err(|_| {
        "process-port artifact_ref parent directory could not be resolved".to_string()
    })?;
    if canonical_parent != canonical_dir {
        return Err(
            "process-port artifact_ref must be a direct child of host handoff_dir".to_string(),
        );
    }

    let candidate = canonical_dir.join(file_name);
    if candidate.parent() != Some(canonical_dir) {
        return Err(
            "process-port artifact_ref must be a direct child of host handoff_dir".to_string(),
        );
    }
    debug_assert_eq!(candidate.parent(), Some(canonical_dir));
    Ok(candidate)
}

#[cfg(unix)]
fn open_and_check_file_meta(
    candidate: &std::path::Path,
    expected_byte_count: u64,
) -> Result<std::fs::File, String> {
    debug_assert!(candidate.is_absolute());
    let lmeta = std::fs::symlink_metadata(candidate)
        .map_err(|_| "process-port artifact_ref file could not be inspected".to_string())?;
    if lmeta.file_type().is_symlink() {
        return Err("process-port artifact_ref must not be a symlink".to_string());
    }
    if !lmeta.file_type().is_file() {
        return Err("process-port artifact_ref must be a regular file".to_string());
    }
    if (lmeta.permissions().mode() & 0o777) != 0o600 {
        return Err("process-port artifact_ref file must have mode 0600".to_string());
    }

    let file = std::fs::File::open(candidate)
        .map_err(|_| "process-port artifact_ref file could not be opened".to_string())?;
    let fmeta = file
        .metadata()
        .map_err(|_| "process-port artifact_ref file metadata unavailable".to_string())?;
    if !has_matching_open_file_identity(&lmeta, &fmeta) {
        return Err("process-port artifact_ref changed during open".to_string());
    }
    if (fmeta.permissions().mode() & 0o777) != 0o600 {
        return Err("process-port artifact_ref file must have mode 0600".to_string());
    }
    if fmeta.len() != expected_byte_count {
        return Err(
            "process-port artifact_ref file size does not match declared byte_count".to_string(),
        );
    }
    debug_assert_eq!(fmeta.ino(), lmeta.ino());
    Ok(file)
}

#[cfg(unix)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "uses non-const std::fs::Metadata and Unix MetadataExt trait methods"
    )
)]
fn has_matching_open_file_identity(
    lstat_meta: &std::fs::Metadata,
    open_meta: &std::fs::Metadata,
) -> bool {
    let is_regular_file = !open_meta.file_type().is_symlink() && open_meta.file_type().is_file();
    let is_same_inode = open_meta.dev() == lstat_meta.dev() && open_meta.ino() == lstat_meta.ino();
    is_regular_file && is_same_inode
}

#[cfg(unix)]
fn read_and_check_bytes(
    file: std::fs::File,
    spec: InboundHandoffSpec<'_>,
) -> Result<Vec<u8>, String> {
    debug_assert!(spec.expected_byte_count <= spec.max_payload_bytes);
    let max_read = spec.max_payload_bytes.saturating_add(1);
    let mut bytes = Vec::new();
    file.take(max_read)
        .read_to_end(&mut bytes)
        .map_err(|_| "failed to read process-port artifact_ref file".to_string())?;
    let Ok(actual_len) = u64::try_from(bytes.len()) else {
        return Err("process-port artifact_ref file exceeds max_payload_bytes".to_string());
    };
    if actual_len > spec.max_payload_bytes {
        return Err("process-port artifact_ref file exceeds max_payload_bytes".to_string());
    }
    if actual_len != spec.expected_byte_count {
        return Err(
            "process-port artifact_ref file size does not match declared byte_count".to_string(),
        );
    }
    let actual_hash = seaglass_registry_model::process_port_blake3_hex(&bytes);
    if actual_hash != spec.expected_data_hash {
        return Err(
            "process-port artifact_ref digest does not match declared data_hash".to_string(),
        );
    }
    debug_assert_eq!(actual_len, spec.expected_byte_count);
    Ok(bytes)
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn outbound_handoff_file_enforces_0600_mode_blake3_and_raii_cleanup(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let payload = b"PAR1-outbound-unit-test";
        let expected_hash = seaglass_registry_model::process_port_blake3_hex(payload);
        let file_path;
        let dir_path;
        {
            let guard = super::super::staging::OutboundHandoffFile::create(
                None,
                seaglass_registry_model::DataPlaneFormat::Parquet,
                payload,
            )?;
            file_path = std::path::PathBuf::from(guard.path_str()?);
            dir_path = file_path
                .parent()
                .ok_or("handoff file missing parent dir")?
                .to_path_buf();
            let dir_meta = std::fs::symlink_metadata(&dir_path)?;
            assert_eq!(dir_meta.permissions().mode() & 0o777, 0o700);
            let file_meta = std::fs::symlink_metadata(&file_path)?;
            assert!(!file_meta.file_type().is_symlink());
            assert_eq!(file_meta.permissions().mode() & 0o777, 0o600);
            let disk_bytes = std::fs::read(&file_path)?;
            assert_eq!(
                seaglass_registry_model::process_port_blake3_hex(&disk_bytes),
                expected_hash
            );
        }
        assert!(!file_path.exists(), "handoff file must be removed on drop");
        assert!(
            !dir_path.exists(),
            "ephemeral handoff dir must be removed on drop"
        );
        Ok(())
    }
}
