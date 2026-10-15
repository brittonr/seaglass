//! Native bounded source adapter.

use std::io::Read;

#[derive(Debug, Default, Clone, Copy)]
pub(super) struct SourceAdapter;

/// r[impl pipeline-execution.streaming-io-port-boundary.shell]
impl super::SourcePort for SourceAdapter {
    fn observe(
        &self,
        request: &super::SourceRequest,
    ) -> Result<super::SourceObservation, super::SourceError> {
        if request.location.trim().is_empty() {
            return Err(super::SourceError::EmptyLocation);
        }
        let read_limit_bytes =
            request
                .max_bytes
                .checked_add(1)
                .ok_or(super::SourceError::Oversized {
                    observed_bytes: u64::MAX,
                    maximum_bytes: request.max_bytes,
                })?;
        let capacity_bytes =
            usize::try_from(read_limit_bytes).map_err(|_| super::SourceError::Oversized {
                observed_bytes: read_limit_bytes,
                maximum_bytes: request.max_bytes,
            })?;
        let classify = |error: std::io::Error| {
            if error.kind() == std::io::ErrorKind::PermissionDenied {
                return super::SourceError::Denied {
                    location: request.location.clone(),
                };
            }
            super::SourceError::Unavailable {
                location: request.location.clone(),
            }
        };
        let file = std::fs::File::open(&request.location).map_err(&classify)?;
        let mut bytes = Vec::with_capacity(capacity_bytes);
        file.take(read_limit_bytes)
            .read_to_end(&mut bytes)
            .map_err(classify)?;
        let byte_count = u64::try_from(bytes.len()).map_err(|_| super::SourceError::Oversized {
            observed_bytes: u64::MAX,
            maximum_bytes: request.max_bytes,
        })?;
        if byte_count > request.max_bytes {
            return Err(super::SourceError::Oversized {
                observed_bytes: byte_count,
                maximum_bytes: request.max_bytes,
            });
        }
        Ok(super::SourceObservation {
            bytes: std::sync::Arc::from(bytes),
            byte_count,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    const TEST_LIMIT_BYTES: u64 = 8;

    #[test]
    fn native_source_reads_and_bounds_content() -> Result<(), Box<dyn std::error::Error>> {
        let mut file = tempfile::NamedTempFile::new()?;
        file.write_all(b"content")?;
        let observation = super::super::SourcePort::observe(
            &SourceAdapter,
            &super::super::SourceRequest {
                location: file.path().display().to_string(),
                max_bytes: TEST_LIMIT_BYTES,
            },
        )?;

        assert_eq!(&*observation.bytes, b"content");
        assert_eq!(observation.byte_count, 7);
        Ok(())
    }

    #[test]
    fn native_source_rejects_missing_and_oversized() -> Result<(), Box<dyn std::error::Error>> {
        assert!(matches!(
            super::super::SourcePort::observe(
                &SourceAdapter,
                &super::super::SourceRequest {
                    location: "missing-streaming-source".to_string(),
                    max_bytes: TEST_LIMIT_BYTES,
                },
            ),
            Err(super::super::SourceError::Unavailable { .. })
        ));

        let mut file = tempfile::NamedTempFile::new()?;
        file.write_all(b"too-large")?;
        assert!(matches!(
            super::super::SourcePort::observe(
                &SourceAdapter,
                &super::super::SourceRequest {
                    location: file.path().display().to_string(),
                    max_bytes: TEST_LIMIT_BYTES,
                },
            ),
            Err(super::super::SourceError::Oversized { .. })
        ));
        Ok(())
    }
}
