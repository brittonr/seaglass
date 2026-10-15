//! Native file adapter for mapping source observations.

use std::io::Read;

/// Native shell adapter that performs bounded file reads.
#[derive(Debug, Default, Clone, Copy)]
pub struct Adapter;

impl super::Port for Adapter {
    fn resolve(&mut self, request: &super::Request) -> Result<super::Observation, super::Error> {
        debug_assert!(!request.reference.is_empty());
        debug_assert!(request.limit.max_bytes() > 0);

        let classify_io_error = |error: std::io::Error| {
            if error.kind() == std::io::ErrorKind::PermissionDenied {
                return super::Error::Denied {
                    reference: request.reference.clone(),
                };
            }
            super::Error::Unavailable {
                reference: request.reference.clone(),
            }
        };
        let file = std::fs::File::open(&request.reference).map_err(&classify_io_error)?;
        let read_limit_bytes =
            request
                .limit
                .max_bytes()
                .checked_add(1)
                .ok_or_else(|| super::Error::InvalidLimit {
                    requested_bytes: request.limit.max_bytes(),
                    maximum_bytes: request.limit.max_bytes(),
                })?;
        let buffer_capacity_bytes =
            usize::try_from(read_limit_bytes).map_err(|_| super::Error::InvalidLimit {
                requested_bytes: read_limit_bytes,
                maximum_bytes: request.limit.max_bytes(),
            })?;
        let mut bytes = Vec::with_capacity(buffer_capacity_bytes);
        file.take(read_limit_bytes)
            .read_to_end(&mut bytes)
            .map_err(classify_io_error)?;
        let observed_bytes = u64::try_from(bytes.len()).map_err(|_| super::Error::Oversized {
            reference: request.reference.clone(),
            observed_bytes: u64::MAX,
            maximum_bytes: request.limit.max_bytes(),
        })?;
        if observed_bytes > request.limit.max_bytes() {
            return Err(super::Error::Oversized {
                reference: request.reference.clone(),
                observed_bytes,
                maximum_bytes: request.limit.max_bytes(),
            });
        }

        let content = String::from_utf8(bytes).map_err(|_| super::Error::InvalidUtf8 {
            reference: request.reference.clone(),
        })?;
        let observation = super::Observation {
            reference: request.reference.clone(),
            byte_count: observed_bytes,
            content,
        };
        super::validate_observation(&observation, request.limit)?;
        Ok(observation)
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    const TEST_LIMIT_BYTES: u64 = 64;
    const OVERSIZED_TEST_BYTES: u64 = TEST_LIMIT_BYTES + 1;

    fn request(path: &std::path::Path) -> super::super::Request {
        super::super::Request {
            reference: path.display().to_string(),
            limit: super::super::Limit::new(TEST_LIMIT_BYTES).expect("test limit should be valid"),
        }
    }

    #[test]
    fn adapter_reads_bounded_utf8_content() -> Result<(), Box<dyn std::error::Error>> {
        let mut file = tempfile::NamedTempFile::new()?;
        file.write_all(b"{\"mappings\":[]}")?;
        let mut adapter = Adapter;
        let observation = super::super::Port::resolve(&mut adapter, &request(file.path()))?;

        assert_eq!(observation.reference, file.path().display().to_string());
        assert_eq!(observation.content, "{\"mappings\":[]}");
        assert_eq!(
            observation.byte_count,
            u64::try_from(observation.content.len()).expect("test content length should fit")
        );
        Ok(())
    }

    #[test]
    fn adapter_rejects_missing_source() {
        let mut adapter = Adapter;
        let error = super::super::Port::resolve(
            &mut adapter,
            &super::super::Request {
                reference: "missing-mapping-source.ncl".to_string(),
                limit: super::super::Limit::default(),
            },
        )
        .expect_err("missing source should fail");

        assert!(matches!(error, super::super::Error::Unavailable { .. }));
    }

    #[test]
    fn adapter_rejects_oversized_source() -> Result<(), Box<dyn std::error::Error>> {
        let mut file = tempfile::NamedTempFile::new()?;
        let oversized_length =
            usize::try_from(OVERSIZED_TEST_BYTES).expect("test length should fit");
        file.write_all(&vec![b'x'; oversized_length])?;
        let mut adapter = Adapter;
        let error = super::super::Port::resolve(&mut adapter, &request(file.path()))
            .expect_err("oversized source should fail");

        assert!(matches!(error, super::super::Error::Oversized { .. }));
        Ok(())
    }

    #[test]
    fn adapter_rejects_invalid_utf8() -> Result<(), Box<dyn std::error::Error>> {
        let mut file = tempfile::NamedTempFile::new()?;
        file.write_all(&[u8::MAX])?;
        let mut adapter = Adapter;
        let error = super::super::Port::resolve(&mut adapter, &request(file.path()))
            .expect_err("invalid UTF-8 should fail");

        assert!(matches!(error, super::super::Error::InvalidUtf8 { .. }));
        Ok(())
    }
}
