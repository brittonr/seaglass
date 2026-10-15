use std::fs::File;
use std::io::Read;
use std::path::Path;

use super::{audit_receipt, data_loading, ExecutorError};

const BYTES_PER_KIBIBYTE: usize = 1024;
const DEFAULT_DIGEST_BUFFER_KIBIBYTES: usize = 64;
pub(crate) const DEFAULT_DIGEST_READ_BUFFER_BYTES: usize =
    DEFAULT_DIGEST_BUFFER_KIBIBYTES * BYTES_PER_KIBIBYTE;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ArtifactDigestPhase {
    SourcePreRun,
    SinkPostPublication,
}

impl ArtifactDigestPhase {
    fn as_str(self) -> &'static str {
        match self {
            Self::SourcePreRun => "source_pre_run",
            Self::SinkPostPublication => "sink_post_publication",
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct ArtifactDigestPolicy {
    file_load_policy: data_loading::FileLoadPolicy,
    read_buffer_bytes: usize,
}

impl ArtifactDigestPolicy {
    pub(crate) fn new(file_load_policy: data_loading::FileLoadPolicy) -> Self {
        Self {
            file_load_policy,
            read_buffer_bytes: DEFAULT_DIGEST_READ_BUFFER_BYTES,
        }
    }

    #[cfg(test)]
    fn with_read_buffer_bytes(mut self, read_buffer_bytes: usize) -> Self {
        self.read_buffer_bytes = read_buffer_bytes;
        self
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ArtifactDigestRequest<'a> {
    pub(crate) path: &'a Path,
    pub(crate) phase: ArtifactDigestPhase,
    pub(crate) policy: &'a ArtifactDigestPolicy,
}

pub(crate) enum ArtifactDigestCapture {
    Captured { algorithm: String, hex: String },
    Unavailable(String),
}

impl ArtifactDigestCapture {
    pub(crate) fn into_receipt_parts(self) -> (Option<String>, Option<String>, Option<String>) {
        match self {
            Self::Captured { algorithm, hex } => (Some(algorithm), Some(hex), None),
            Self::Unavailable(reason) => (None, None, Some(reason)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DigestAdmissionDecision {
    Admit,
    RejectOversize { size_bytes: u64, limit_bytes: u64 },
}

pub(crate) fn decide_digest_admission(
    size_bytes: u64,
    max_read_bytes: u64,
) -> DigestAdmissionDecision {
    if size_bytes > max_read_bytes {
        return DigestAdmissionDecision::RejectOversize {
            size_bytes,
            limit_bytes: max_read_bytes,
        };
    }
    DigestAdmissionDecision::Admit
}

pub(crate) fn capture_artifact_digest(request: ArtifactDigestRequest<'_>) -> ArtifactDigestCapture {
    match capture_artifact_digest_inner(request) {
        Ok(capture) => capture,
        Err(reason) => ArtifactDigestCapture::Unavailable(reason),
    }
}

fn capture_artifact_digest_inner(
    request: ArtifactDigestRequest<'_>,
) -> Result<ArtifactDigestCapture, String> {
    validate_buffer_size(request.policy.read_buffer_bytes, request.phase)?;
    let requested = path_to_string(request.path, request.phase)?;
    let approved_path =
        data_loading::validate_input_path(&requested, &request.policy.file_load_policy)
            .map_err(|error| digest_unavailable_reason(request.phase, error))?;
    let size_bytes = data_loading::enforce_whole_file_read_limit(
        &approved_path,
        &request.policy.file_load_policy,
    )
    .map_err(|error| digest_unavailable_reason(request.phase, error))?;
    match decide_digest_admission(
        size_bytes,
        request.policy.file_load_policy.max_whole_file_read_bytes,
    ) {
        DigestAdmissionDecision::Admit => {}
        DigestAdmissionDecision::RejectOversize {
            size_bytes,
            limit_bytes,
        } => {
            return Err(oversize_reason(request.phase, size_bytes, limit_bytes));
        }
    }

    let mut file = File::open(&approved_path).map_err(|_| {
        format!(
            "{} digest unavailable: artifact file could not be opened",
            request.phase.as_str()
        )
    })?;
    stream_blake3_digest(&mut file, request.policy.read_buffer_bytes)
        .map(|hex| ArtifactDigestCapture::Captured {
            algorithm: audit_receipt::AUDIT_DIGEST_ALGORITHM.to_string(),
            hex,
        })
        .map_err(|_| {
            format!(
                "{} digest unavailable: artifact bytes could not be read",
                request.phase.as_str()
            )
        })
}

fn validate_buffer_size(
    read_buffer_bytes: usize,
    phase: ArtifactDigestPhase,
) -> Result<(), String> {
    if read_buffer_bytes == 0 {
        return Err(format!(
            "{} digest unavailable: digest read buffer must be positive",
            phase.as_str()
        ));
    }
    Ok(())
}

fn path_to_string(path: &Path, phase: ArtifactDigestPhase) -> Result<String, String> {
    path.to_str().map(ToOwned::to_owned).ok_or_else(|| {
        format!(
            "{} digest unavailable: artifact path is not valid UTF-8",
            phase.as_str()
        )
    })
}

fn stream_blake3_digest(
    reader: &mut impl Read,
    read_buffer_bytes: usize,
) -> std::io::Result<String> {
    let mut hasher = blake3::Hasher::new();
    let mut buffer = vec![0u8; read_buffer_bytes];
    loop {
        let bytes_read = reader.read(&mut buffer)?;
        if bytes_read == 0 {
            break;
        }
        hasher.update(&buffer[..bytes_read]);
    }
    Ok(hasher.finalize().to_hex().to_string())
}

fn digest_unavailable_reason(phase: ArtifactDigestPhase, error: ExecutorError) -> String {
    match error {
        ExecutorError::PathNotApproved { .. } => format!(
            "{} digest unavailable: artifact path is outside approved roots",
            phase.as_str()
        ),
        ExecutorError::WholeFileReadLimitExceeded {
            size_bytes,
            limit_bytes,
            ..
        } => oversize_reason(phase, size_bytes, limit_bytes),
        ExecutorError::Configuration(_) => format!(
            "{} digest unavailable: digest policy is invalid",
            phase.as_str()
        ),
        _ => format!(
            "{} digest unavailable: artifact path could not be accessed",
            phase.as_str()
        ),
    }
}

fn oversize_reason(phase: ArtifactDigestPhase, size_bytes: u64, limit_bytes: u64) -> String {
    format!(
        "{} digest unavailable: artifact size {} exceeds digest budget {}",
        phase.as_str(),
        size_bytes,
        limit_bytes
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    const TEST_BUFFER_BYTES: usize = 8;
    const BLAKE3_HEX_LENGTH: usize = 64;
    const SMALL_DIGEST_LIMIT_BYTES: u64 = 4;
    const LARGE_DIGEST_LIMIT_BYTES: u64 = 1024;

    #[test]
    fn streaming_digest_matches_full_artifact_blake3() -> Result<(), String> {
        let dir = tempfile::tempdir().map_err(|error| error.to_string())?;
        let path = dir.path().join("large.csv");
        let content = b"name,age\nalice,30\nbob,20\ncarol,40\n";
        fs::write(&path, content).map_err(|error| error.to_string())?;
        let policy = policy_for_root(dir.path().to_path_buf(), LARGE_DIGEST_LIMIT_BYTES)
            .with_read_buffer_bytes(TEST_BUFFER_BYTES);

        let capture = capture_artifact_digest(ArtifactDigestRequest {
            path: &path,
            phase: ArtifactDigestPhase::SourcePreRun,
            policy: &policy,
        });

        let ArtifactDigestCapture::Captured { algorithm, hex } = capture else {
            return Err("expected successful digest capture".to_string());
        };
        assert_eq!(algorithm, audit_receipt::AUDIT_DIGEST_ALGORITHM);
        assert_eq!(hex.len(), BLAKE3_HEX_LENGTH);
        assert_eq!(hex, blake3::hash(content).to_hex().to_string());
        Ok(())
    }

    #[test]
    fn oversized_artifact_records_unavailable_reason() -> Result<(), String> {
        let dir = tempfile::tempdir().map_err(|error| error.to_string())?;
        let path = dir.path().join("oversize.csv");
        fs::write(&path, b"too-large").map_err(|error| error.to_string())?;
        let policy = policy_for_root(dir.path().to_path_buf(), SMALL_DIGEST_LIMIT_BYTES);

        let capture = capture_artifact_digest(ArtifactDigestRequest {
            path: &path,
            phase: ArtifactDigestPhase::SourcePreRun,
            policy: &policy,
        });

        let ArtifactDigestCapture::Unavailable(reason) = capture else {
            return Err("oversized artifact should not produce a digest".to_string());
        };
        assert!(reason.contains("source_pre_run digest unavailable"));
        assert!(reason.contains("exceeds digest budget"));
        assert!(!reason.contains(path.to_string_lossy().as_ref()));
        Ok(())
    }

    #[test]
    fn unauthorized_artifact_path_is_unavailable() -> Result<(), String> {
        let allowed = tempfile::tempdir().map_err(|error| error.to_string())?;
        let outside = tempfile::tempdir().map_err(|error| error.to_string())?;
        let path = outside.path().join("secret.csv");
        fs::write(&path, b"secret").map_err(|error| error.to_string())?;
        let policy = policy_for_root(allowed.path().to_path_buf(), LARGE_DIGEST_LIMIT_BYTES);

        let capture = capture_artifact_digest(ArtifactDigestRequest {
            path: &path,
            phase: ArtifactDigestPhase::SinkPostPublication,
            policy: &policy,
        });

        let ArtifactDigestCapture::Unavailable(reason) = capture else {
            return Err("unauthorized artifact should not produce a digest".to_string());
        };
        assert!(reason.contains("sink_post_publication digest unavailable"));
        assert!(reason.contains("outside approved roots"));
        assert!(!reason.contains(path.to_string_lossy().as_ref()));
        Ok(())
    }

    #[test]
    fn missing_artifact_path_is_unavailable() -> Result<(), String> {
        let dir = tempfile::tempdir().map_err(|error| error.to_string())?;
        let path = dir.path().join("missing.csv");
        let policy = policy_for_root(dir.path().to_path_buf(), LARGE_DIGEST_LIMIT_BYTES);

        let capture = capture_artifact_digest(ArtifactDigestRequest {
            path: &path,
            phase: ArtifactDigestPhase::SourcePreRun,
            policy: &policy,
        });

        let ArtifactDigestCapture::Unavailable(reason) = capture else {
            return Err("missing artifact should not produce a digest".to_string());
        };
        assert!(reason.contains("artifact path could not be accessed"));
        assert!(!reason.contains(path.to_string_lossy().as_ref()));
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn unreadable_artifact_path_is_unavailable() -> Result<(), String> {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().map_err(|error| error.to_string())?;
        let path = dir.path().join("unreadable.csv");
        fs::write(&path, b"blocked").map_err(|error| error.to_string())?;
        let mut permissions = fs::metadata(&path)
            .map_err(|error| error.to_string())?
            .permissions();
        permissions.set_mode(0o000);
        fs::set_permissions(&path, permissions).map_err(|error| error.to_string())?;
        let policy = policy_for_root(dir.path().to_path_buf(), LARGE_DIGEST_LIMIT_BYTES);

        let capture = capture_artifact_digest(ArtifactDigestRequest {
            path: &path,
            phase: ArtifactDigestPhase::SourcePreRun,
            policy: &policy,
        });

        restore_read_permissions(&path)?;
        let ArtifactDigestCapture::Unavailable(reason) = capture else {
            return Err("unreadable artifact should not produce a digest".to_string());
        };
        assert!(
            reason.contains("artifact file could not be opened")
                || reason.contains("artifact bytes could not be read")
        );
        assert!(!reason.contains(path.to_string_lossy().as_ref()));
        Ok(())
    }

    #[test]
    fn zero_buffer_policy_is_unavailable_without_digest() -> Result<(), String> {
        let dir = tempfile::tempdir().map_err(|error| error.to_string())?;
        let path = dir.path().join("input.csv");
        fs::write(&path, b"data").map_err(|error| error.to_string())?;
        let policy = policy_for_root(dir.path().to_path_buf(), LARGE_DIGEST_LIMIT_BYTES)
            .with_read_buffer_bytes(0);

        let capture = capture_artifact_digest(ArtifactDigestRequest {
            path: &path,
            phase: ArtifactDigestPhase::SourcePreRun,
            policy: &policy,
        });

        let ArtifactDigestCapture::Unavailable(reason) = capture else {
            return Err("zero buffer should not produce a digest".to_string());
        };
        assert!(reason.contains("digest read buffer must be positive"));
        Ok(())
    }

    #[test]
    fn digest_admission_rejects_oversize_without_shell_effects() {
        assert_eq!(
            decide_digest_admission(LARGE_DIGEST_LIMIT_BYTES, SMALL_DIGEST_LIMIT_BYTES),
            DigestAdmissionDecision::RejectOversize {
                size_bytes: LARGE_DIGEST_LIMIT_BYTES,
                limit_bytes: SMALL_DIGEST_LIMIT_BYTES,
            }
        );
        assert_eq!(
            decide_digest_admission(SMALL_DIGEST_LIMIT_BYTES, LARGE_DIGEST_LIMIT_BYTES),
            DigestAdmissionDecision::Admit
        );
    }

    fn policy_for_root(root: PathBuf, limit_bytes: u64) -> ArtifactDigestPolicy {
        ArtifactDigestPolicy::new(data_loading::FileLoadPolicy::new(vec![root], limit_bytes))
    }

    #[cfg(unix)]
    fn restore_read_permissions(path: &Path) -> Result<(), String> {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = fs::metadata(path)
            .map_err(|error| error.to_string())?
            .permissions();
        permissions.set_mode(0o600);
        fs::set_permissions(path, permissions).map_err(|error| error.to_string())
    }
}
