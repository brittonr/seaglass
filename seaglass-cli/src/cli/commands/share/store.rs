//! Symlink-safe key file and revocation registry I/O for P2P tickets.

type Error = crate::cli::errors::Error;
type Result<T> = crate::cli::errors::Result<T>;

/// Stable schema version for persisted ticket revocation lists.
pub const REVOCATION_SCHEMA_VERSION: &str = "seaglass.p2p-share-revocations.v1";

const fn default_empty_vec<T>() -> Vec<T> {
    Vec::new()
}

/// Persisted revocation registry storing sorted, deduplicated revoked ticket IDs.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RevocationRegistry {
    pub schema_version: String,
    #[serde(default = "default_empty_vec")]
    pub revoked_ticket_ids: Vec<String>,
}

/// Imperative shell: read a signing key file without following symlinks or leaking bytes.
pub fn read_key_file(path: &std::path::Path) -> Result<Vec<u8>> {
    debug_assert_ne!(path.as_os_str(), "");
    let meta = std::fs::symlink_metadata(path).map_err(|_| Error::InputFileNotFound {
        path: path.to_path_buf(),
    })?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(Error::PipelineValidation {
            details: format!(
                "key file '{}' must be a regular file (symlinks rejected)",
                path.display()
            ),
        });
    }
    let max_len = u64::from(super::model::MAX_KEY_BYTES);
    if meta.len() == 0 || meta.len() > max_len {
        return Err(Error::PipelineValidation {
            details: format!(
                "key file '{}' must be 1..={} bytes",
                path.display(),
                super::model::MAX_KEY_BYTES
            ),
        });
    }
    let bytes = std::fs::read(path).map_err(|err| Error::InputDataRead {
        path: path.to_path_buf(),
        source: Box::new(err),
    })?;
    super::model::validate_key_bytes(&bytes)
        .map_err(|details| Error::PipelineValidation { details })?;
    debug_assert_ne!(bytes.len(), 0);
    Ok(bytes)
}

/// Imperative shell: load a revocation registry fail-closed (symlink and schema checked).
pub fn load_revocation_set(path: &std::path::Path) -> Result<std::collections::BTreeSet<String>> {
    debug_assert_ne!(path.as_os_str(), "");
    let meta = std::fs::symlink_metadata(path).map_err(|_| Error::InputFileNotFound {
        path: path.to_path_buf(),
    })?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(Error::PipelineValidation {
            details: format!(
                "revocation file '{}' must be a regular file (symlinks rejected)",
                path.display()
            ),
        });
    }
    let bytes = std::fs::read(path).map_err(|err| Error::InputDataRead {
        path: path.to_path_buf(),
        source: Box::new(err),
    })?;
    let registry: RevocationRegistry =
        serde_json::from_slice(&bytes).map_err(|err| Error::PipelineValidation {
            details: format!("invalid revocation registry '{}': {err}", path.display()),
        })?;
    if registry.schema_version != REVOCATION_SCHEMA_VERSION {
        return Err(Error::PipelineValidation {
            details: format!(
                "unsupported revocation schema_version '{}', expected '{REVOCATION_SCHEMA_VERSION}'",
                registry.schema_version
            ),
        });
    }
    debug_assert_eq!(registry.schema_version, REVOCATION_SCHEMA_VERSION);
    Ok(registry.revoked_ticket_ids.into_iter().collect())
}

/// Imperative shell: record a revoked ticket ID into a revocation file (creating it if absent).
pub fn record_revocation(path: &std::path::Path, ticket_id: &str) -> Result<RevocationRegistry> {
    debug_assert_ne!(path.as_os_str(), "");
    let validated_id = super::model::validate_identifier(ticket_id)
        .map_err(|details| Error::InvalidArguments { message: details })?;
    let mut set = match std::fs::symlink_metadata(path) {
        Ok(meta) => {
            if meta.file_type().is_symlink() || !meta.is_file() {
                return Err(Error::PipelineValidation {
                    details: format!(
                        "revocation file '{}' must be a regular file (symlinks rejected)",
                        path.display()
                    ),
                });
            }
            load_revocation_set(path)?
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => std::collections::BTreeSet::new(),
        Err(err) => {
            return Err(Error::InputDataRead {
                path: path.to_path_buf(),
                source: Box::new(err),
            });
        }
    };
    set.insert(validated_id);
    let registry = RevocationRegistry {
        schema_version: REVOCATION_SCHEMA_VERSION.to_string(),
        revoked_ticket_ids: set.into_iter().collect(),
    };
    let encoded = serde_json::to_vec_pretty(&registry).map_err(|err| Error::ExecutionFailure {
        stage: crate::cli::errors::FailedStage::Execution,
        reason: Error::operator_failure_reason(format!(
            "failed to encode revocation registry: {err}"
        )),
    })?;
    std::fs::write(path, &encoded).map_err(|err| Error::OutputWrite {
        path: path.to_path_buf(),
        source: Box::new(err),
    })?;
    debug_assert_ne!(registry.revoked_ticket_ids.len(), 0);
    Ok(registry)
}
