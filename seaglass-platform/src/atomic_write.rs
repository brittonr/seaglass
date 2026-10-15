//! Native atomic file replacement helpers.
//!
//! This source retains Seaglass publication authority after shared-mechanism pilots.
// r[verify file-io.durable-publication-pilot.inventory]
// r[verify file-io.durable-publication-pilot.inventory.scenario.complete]
// r[verify file-io.durable-publication-pilot.boundary]
// r[verify file-io.durable-publication-pilot.boundary.scenario.authorized-commit]
// r[verify file-io.durable-publication-pilot.boundary.scenario.durability-unknown]
// r[verify file-io.durable-publication-pilot.boundary.scenario.path-authority-rejected]
// r[verify file-io.durable-publication-pilot.parity]
// r[verify file-io.durable-publication-pilot.parity.scenario.no-replace-race]
// r[verify file-io.durable-publication-pilot.parity.scenario.preserve-existing]
// r[verify file-io.durable-publication-pilot.parity.scenario.unsupported-platform]
// r[verify file-io.durable-publication-pilot.source]
// r[verify file-io.durable-publication-pilot.source.scenario.source-agreement]
// r[verify file-io.durable-publication-pilot.admission]
// r[verify file-io.durable-publication-pilot.admission.scenario.adopt]
// r[verify file-io.durable-publication-pilot.admission.scenario.reject]
// r[verify seaglass.durable_publication.authority.scenario.overreach]
// r[verify seaglass.durable_publication.behavior.scenario.incomplete]
// r[verify seaglass.durable_publication.evidence]
// r[verify seaglass.durable_publication.evidence.scenario.overclaim]
// r[verify seaglass.durable_publication.mapping.scenario.precommit-failure]
// r[verify seaglass.durable_publication.mapping.scenario.success]
// r[verify seaglass.durable_publication.source]
// r[verify seaglass.durable_publication.source.scenario.drift]

use crate::PlatformError;
use std::path::Path;
#[cfg(not(any(target_os = "linux", target_os = "android")))]
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

const STAGE_COLLISION_ATTEMPT_LIMIT: usize = 16;
const PRIVATE_STATE_FILE_MODE: u32 = 0o600;
const MINIMUM_PAYLOAD_BOUND_BYTES: usize = 1;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn publication_parent(path: &Path) -> &Path {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    }
}

fn destination_leaf(path: &Path) -> Result<String, PlatformError> {
    path.file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .map(ToOwned::to_owned)
        .ok_or_else(|| {
            PlatformError::Storage("atomic write target must include a UTF-8 file name".to_string())
        })
}

fn stage_leaf(destination_leaf: &str, process_id: u32, sequence: u64) -> String {
    format!(".{destination_leaf}.seaglass-{process_id}-{sequence}.tmp")
}

#[cfg(any(target_os = "linux", target_os = "android"))]
mod supported {
    use durable_file_publication::core::{
        DurabilityMode, PublicationDisposition, PublicationRequest, ReplacementMode,
    };
    use durable_file_publication::shell::{publish_one_file, LinuxDirectory, StageNameSource};

    use super::*;

    struct AtomicStageNames {
        destination_leaf: String,
        process_id: u32,
    }

    impl StageNameSource for AtomicStageNames {
        fn next_stage_leaf(&mut self) -> String {
            let sequence = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
            stage_leaf(&self.destination_leaf, self.process_id, sequence)
        }
    }

    fn publication_request(destination_leaf: String, payload_bytes: usize) -> PublicationRequest {
        PublicationRequest {
            destination_leaf,
            payload_bytes,
            maximum_payload_bytes: payload_bytes.max(MINIMUM_PAYLOAD_BOUND_BYTES),
            collision_attempt_limit: STAGE_COLLISION_ATTEMPT_LIMIT,
            final_mode: PRIVATE_STATE_FILE_MODE,
            replacement: ReplacementMode::Replace,
            durability: DurabilityMode::DurabilityRequired,
        }
    }

    fn map_disposition(disposition: PublicationDisposition) -> Result<(), PlatformError> {
        match disposition {
            PublicationDisposition::CommittedAndParentSynchronized => Ok(()),
            PublicationDisposition::CommittedDurabilityUnknown => Err(PlatformError::Storage(
                "atomic write committed the destination, but parent durability is unknown"
                    .to_string(),
            )),
            PublicationDisposition::NotCommitted { failure, cleanup } => {
                Err(PlatformError::Storage(format!(
                    "atomic write did not commit: {failure:?}; stage cleanup: {cleanup:?}"
                )))
            }
            PublicationDisposition::DestinationExists { cleanup } => {
                Err(PlatformError::Storage(format!(
                    "atomic replace unexpectedly reported an existing destination; stage cleanup: {cleanup:?}"
                )))
            }
            PublicationDisposition::CommittedVisibilityOnly => Err(PlatformError::Storage(
                "atomic write committed without the required parent synchronization".to_string(),
            )),
        }
    }

    // r[impl seaglass.durable_publication.mapping]
    // r[impl seaglass.durable_publication.authority]
    pub(super) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), PlatformError> {
        let destination_leaf = destination_leaf(path)?;
        let parent = publication_parent(path);
        let directory = std::fs::File::open(parent)?;
        let mut publication = LinuxDirectory::from_open_directory(directory)?;
        let mut names = AtomicStageNames {
            destination_leaf: destination_leaf.clone(),
            process_id: std::process::id(),
        };
        let request = publication_request(destination_leaf, bytes.len());
        let classification = publish_one_file(&mut publication, &mut names, &request, bytes)
            .map_err(|error| {
                PlatformError::Storage(format!(
                    "atomic write produced an invalid publication classification: {error:?}"
                ))
            })?;
        map_disposition(classification.disposition)
    }
}

#[cfg(not(any(target_os = "linux", target_os = "android")))]
mod unsupported_fallback {
    use super::*;

    fn temporary_path(target: &Path) -> Result<PathBuf, PlatformError> {
        let parent = publication_parent(target);
        let file_name = destination_leaf(target)?;
        let sequence = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        Ok(parent.join(stage_leaf(&file_name, std::process::id(), sequence)))
    }

    pub(super) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), PlatformError> {
        use std::io::Write;

        let temp_path = temporary_path(path)?;
        let mut temp_file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp_path)?;
        if let Err(error) = temp_file
            .write_all(bytes)
            .and_then(|()| temp_file.sync_all())
        {
            drop(temp_file);
            let _cleanup_result = std::fs::remove_file(&temp_path);
            return Err(PlatformError::from(error));
        }
        drop(temp_file);
        std::fs::rename(&temp_path, path)?;
        std::fs::File::open(publication_parent(path))?.sync_all()?;
        Ok(())
    }
}

fn write_atomic_unlocked(path: &Path, bytes: &[u8]) -> Result<(), PlatformError> {
    #[cfg(any(target_os = "linux", target_os = "android"))]
    return supported::write_atomic(path, bytes);

    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    return unsupported_fallback::write_atomic(path, bytes);
}

#[cfg(test)]
static TEST_WRITE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), PlatformError> {
    #[cfg(test)]
    let _guard = TEST_WRITE_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    write_atomic_unlocked(path, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PREVIOUS_BYTES: &[u8] = b"previous";
    const REPLACEMENT_BYTES: &[u8] = b"replacement";

    fn stage_entry_count(directory: &Path) -> usize {
        std::fs::read_dir(directory)
            .expect("directory should be readable")
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
            .count()
    }

    // r[verify seaglass.durable_publication.mapping]
    // r[verify seaglass.durable_publication.behavior]
    #[test]
    fn atomic_write_replaces_complete_bytes_with_private_permissions() {
        use std::os::unix::fs::PermissionsExt;

        let directory = tempfile::tempdir().expect("tempdir should be created");
        let target = directory.path().join("state.json");
        std::fs::write(&target, PREVIOUS_BYTES).expect("previous file should write");

        write_atomic(&target, REPLACEMENT_BYTES).expect("replacement should commit");

        assert_eq!(
            std::fs::read(&target).expect("replacement should be readable"),
            REPLACEMENT_BYTES
        );
        assert_eq!(
            std::fs::metadata(&target)
                .expect("replacement metadata should be readable")
                .permissions()
                .mode()
                & 0o777,
            PRIVATE_STATE_FILE_MODE
        );
        assert_eq!(stage_entry_count(directory.path()), 0);
    }

    // r[verify seaglass.durable_publication.behavior]
    #[test]
    fn atomic_write_accepts_an_empty_payload() {
        let directory = tempfile::tempdir().expect("tempdir should be created");
        let target = directory.path().join("empty.json");

        write_atomic(&target, b"").expect("empty payload should commit");

        assert_eq!(
            std::fs::read(&target).expect("empty destination should be readable"),
            b""
        );
        assert_eq!(stage_entry_count(directory.path()), 0);
    }

    // r[verify seaglass.durable_publication.behavior]
    #[test]
    fn atomic_write_rejects_a_target_without_a_file_name() {
        let directory = tempfile::tempdir().expect("tempdir should be created");

        let result = write_atomic(directory.path(), REPLACEMENT_BYTES);

        assert!(matches!(result, Err(PlatformError::Storage(_))));
        assert_eq!(stage_entry_count(directory.path()), 0);
    }

    // r[verify seaglass.durable_publication.mapping]
    // r[verify seaglass.durable_publication.behavior]
    #[test]
    fn collision_exhaustion_preserves_existing_destination() {
        let _guard = TEST_WRITE_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let directory = tempfile::tempdir().expect("tempdir should be created");
        let target = directory.path().join("state.json");
        std::fs::write(&target, PREVIOUS_BYTES).expect("previous file should write");
        let first_sequence = TEMP_COUNTER.load(Ordering::Relaxed);
        let process_id = std::process::id();
        for offset in 0..STAGE_COLLISION_ATTEMPT_LIMIT {
            let sequence = first_sequence
                .checked_add(u64::try_from(offset).expect("offset should fit"))
                .expect("collision sequence should fit");
            let leaf = stage_leaf("state.json", process_id, sequence);
            std::fs::write(directory.path().join(leaf), b"collision")
                .expect("collision fixture should write");
        }

        let result = write_atomic_unlocked(&target, REPLACEMENT_BYTES);

        assert!(matches!(result, Err(PlatformError::Storage(_))));
        assert_eq!(
            std::fs::read(&target).expect("previous destination should remain"),
            PREVIOUS_BYTES
        );
        assert_eq!(
            stage_entry_count(directory.path()),
            STAGE_COLLISION_ATTEMPT_LIMIT
        );
    }
}
