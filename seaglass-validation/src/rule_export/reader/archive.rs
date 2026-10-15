use super::*;

#[cfg(not(target_arch = "wasm32"))]
pub(super) static BACKUP_UNIQUE_SUFFIX: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

#[cfg(not(target_arch = "wasm32"))]
pub(super) const BACKUP_LINK_ATTEMPTS: usize = 16;

/// Imperative shell: atomically write a validation-rule backup in the platform temp directory.
/// Reads `std::env::temp_dir()` which is an environment I/O operation.
#[cfg(not(target_arch = "wasm32"))]
pub(super) struct BackupWriteRequest<'a> {
    pub(super) timestamp: &'a str,
    pub(super) backup_data: &'a str,
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn write_backup_file_atomically(
    request: BackupWriteRequest<'_>,
) -> Result<std::path::PathBuf, crate::rule_export::ValidationRuleExportError> {
    let backup_dir = std::env::temp_dir();
    write_backup_file_atomically_in(&backup_dir, request)
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn write_backup_file_atomically_in(
    backup_dir: &std::path::Path,
    request: BackupWriteRequest<'_>,
) -> Result<std::path::PathBuf, crate::rule_export::ValidationRuleExportError> {
    debug_assert!(BACKUP_LINK_ATTEMPTS > 0);
    debug_assert!(!request.timestamp.is_empty());
    std::fs::create_dir_all(backup_dir)
        .map_err(|error| backup_file_error("create backup directory", backup_dir, error))?;

    let data_hash = backup_data_hash(request.backup_data);
    for _ in 0..BACKUP_LINK_ATTEMPTS {
        let unique_suffix = next_backup_unique_suffix();
        let parts = BackupPathParts {
            timestamp: request.timestamp,
            data_hash: &data_hash,
            unique_suffix: &unique_suffix,
        };
        let backup_path = build_backup_path(backup_dir, parts);
        let staging_path = build_staging_backup_path(backup_dir, parts);

        write_staging_backup(&staging_path, request.backup_data)?;
        match std::fs::hard_link(&staging_path, &backup_path) {
            Ok(()) => {
                remove_staging_backup(&staging_path)?;
                return Ok(backup_path);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                remove_staging_backup(&staging_path)?;
            }
            Err(error) => {
                if let Err(cleanup_error) = std::fs::remove_file(&staging_path) {
                    return Err(backup_file_error(
                        "remove staging backup after publish failure",
                        &staging_path,
                        cleanup_error,
                    ));
                }
                return Err(backup_file_error("publish backup", &backup_path, error));
            }
        }
    }

    Err(
        crate::rule_export::ValidationRuleExportError::FileOperation(format!(
            "Failed to create unique validation-rule backup after {BACKUP_LINK_ATTEMPTS} attempts"
        )),
    )
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn write_staging_backup(
    staging_path: &std::path::Path,
    backup_data: &str,
) -> Result<(), crate::rule_export::ValidationRuleExportError> {
    debug_assert!(staging_path.file_name().is_some());
    debug_assert!(!backup_data.is_empty());
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(staging_path)
        .map_err(|error| backup_file_error("create staging backup", staging_path, error))?;

    let write_result = file
        .write_all(backup_data.as_bytes())
        .and_then(|()| file.sync_all());
    if let Err(error) = write_result {
        if let Err(cleanup_error) = std::fs::remove_file(staging_path) {
            return Err(backup_file_error(
                "remove staging backup after write failure",
                staging_path,
                cleanup_error,
            ));
        }
        return Err(backup_file_error(
            "write staging backup",
            staging_path,
            error,
        ));
    }

    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn remove_staging_backup(
    staging_path: &std::path::Path,
) -> Result<(), crate::rule_export::ValidationRuleExportError> {
    std::fs::remove_file(staging_path)
        .map_err(|error| backup_file_error("remove staging backup", staging_path, error))
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn backup_file_error(
    action: &str,
    path: &std::path::Path,
    error: std::io::Error,
) -> crate::rule_export::ValidationRuleExportError {
    crate::rule_export::ValidationRuleExportError::FileOperation(format!(
        "Failed to {action} at {}: {error}",
        path.display()
    ))
}

#[derive(Clone, Copy)]
struct BackupPathParts<'a> {
    timestamp: &'a str,
    data_hash: &'a str,
    unique_suffix: &'a str,
}

/// Functional core: generate a collision-resistant backup file path.
#[cfg(not(target_arch = "wasm32"))]
fn build_backup_path(
    backup_dir: &std::path::Path,
    parts: BackupPathParts<'_>,
) -> std::path::PathBuf {
    backup_dir.join(format!(
        "validation_rules_backup_{}_{}_{}.json",
        parts.timestamp, parts.data_hash, parts.unique_suffix
    ))
}

#[cfg(not(target_arch = "wasm32"))]
fn build_staging_backup_path(
    backup_dir: &std::path::Path,
    parts: BackupPathParts<'_>,
) -> std::path::PathBuf {
    backup_dir.join(format!(
        ".validation_rules_backup_{}_{}_{}.tmp",
        parts.timestamp, parts.data_hash, parts.unique_suffix
    ))
}

#[cfg(not(target_arch = "wasm32"))]
fn backup_data_hash(backup_data: &str) -> String {
    let hash = blake3::hash(backup_data.as_bytes());
    hash.to_hex().as_str()[..16].to_string()
}

#[cfg(not(target_arch = "wasm32"))]
fn next_backup_unique_suffix() -> String {
    let counter = BACKUP_UNIQUE_SUFFIX.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("{:x}_{counter:x}", std::process::id())
}

/// Functional core: serialize validation rules to pretty-printed JSON
pub(super) fn serialize_rules_json(
    rules: &[crate::advanced::AdvancedValidationRule],
) -> Result<String, crate::rule_export::ValidationRuleExportError> {
    serde_json::to_string_pretty(rules)
        .map_err(|e| crate::rule_export::ValidationRuleExportError::Serialization(e.to_string()))
}
