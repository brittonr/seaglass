//! Application-owned streaming I/O contracts.

pub const DEFAULT_SOURCE_LIMIT_BYTES: u64 = 268_435_456;

/// Bounded source request without file handles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceRequest {
    pub location: String,
    pub max_bytes: u64,
}

/// Bounded source observation returned to streaming parsers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceObservation {
    pub bytes: std::sync::Arc<[u8]>,
    pub byte_count: u64,
}

/// r[impl pipeline-execution.streaming-io-port-boundary.contract]
/// Source capability implemented by native or browser adapters.
pub trait SourcePort: Send + Sync {
    fn observe(&self, request: &SourceRequest) -> Result<SourceObservation, SourceError>;
}

/// Structured source adapter failure.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SourceError {
    #[error("streaming source is unavailable: {location}")]
    Unavailable { location: String },
    #[error("streaming source access denied: {location}")]
    Denied { location: String },
    #[error("streaming source exceeds limit: {observed_bytes} > {maximum_bytes}")]
    Oversized {
        observed_bytes: u64,
        maximum_bytes: u64,
    },
    #[error("streaming source location is empty")]
    EmptyLocation,
    #[error("streaming path sources are unsupported on this platform: {location}")]
    Unsupported { location: String },
}

/// Opaque sink location without a native path or handle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SinkLocation(pub String);

/// r[impl pipeline-execution.streaming-io-port-boundary.contract]
/// Application-owned publication and cleanup capability.
pub trait SinkPort {
    fn exists(&self, location: &SinkLocation) -> Result<bool, SinkError>;
    fn commit(&self, staged: &SinkLocation, target: &SinkLocation) -> Result<(), SinkError>;
    fn cleanup(&self, staged: &SinkLocation) -> Result<(), SinkError>;
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SinkError {
    #[error("streaming sink metadata unavailable for {location}: {reason}")]
    Metadata { location: String, reason: String },
    #[error("streaming sink commit failed: {reason}")]
    Commit { reason: String },
    #[error("streaming sink cleanup failed: {reason}")]
    Cleanup { reason: String },
}

/// Select the admitted source adapter for this target.
pub fn platform_source() -> std::sync::Arc<dyn SourcePort> {
    #[cfg(not(target_arch = "wasm32"))]
    let port: std::sync::Arc<dyn SourcePort> = std::sync::Arc::new(native::SourceAdapter);
    #[cfg(target_arch = "wasm32")]
    let port: std::sync::Arc<dyn SourcePort> = std::sync::Arc::new(UnsupportedSource);
    port
}

#[cfg(not(target_arch = "wasm32"))]
mod native;

#[cfg(target_arch = "wasm32")]
#[derive(Debug, Default, Clone, Copy)]
struct UnsupportedSource;

#[cfg(target_arch = "wasm32")]
impl SourcePort for UnsupportedSource {
    fn observe(&self, request: &SourceRequest) -> Result<SourceObservation, SourceError> {
        Err(SourceError::Unsupported {
            location: request.location.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_DATA_BYTES: u64 = 4;

    #[derive(Debug)]
    struct FakeSource {
        result: Result<SourceObservation, SourceError>,
    }

    impl SourcePort for FakeSource {
        fn observe(&self, _request: &SourceRequest) -> Result<SourceObservation, SourceError> {
            self.result.clone()
        }
    }

    #[test]
    fn fake_source_returns_bounded_bytes() {
        let port = FakeSource {
            result: Ok(SourceObservation {
                bytes: std::sync::Arc::from(&b"data"[..]),
                byte_count: TEST_DATA_BYTES,
            }),
        };
        let observation = port
            .observe(&SourceRequest {
                location: "fixture".to_string(),
                max_bytes: DEFAULT_SOURCE_LIMIT_BYTES,
            })
            .expect("fake should return bytes");

        assert_eq!(observation.byte_count, TEST_DATA_BYTES);
        assert_eq!(&*observation.bytes, b"data");
    }

    #[test]
    fn fake_source_preserves_denial() {
        let port = FakeSource {
            result: Err(SourceError::Denied {
                location: "denied".to_string(),
            }),
        };

        assert!(matches!(
            port.observe(&SourceRequest {
                location: "denied".to_string(),
                max_bytes: DEFAULT_SOURCE_LIMIT_BYTES,
            }),
            Err(SourceError::Denied { .. })
        ));
    }

    #[derive(Debug, Default)]
    struct FakeSink {
        calls: std::sync::Mutex<Vec<&'static str>>,
        should_fail_commit: bool,
    }

    impl SinkPort for FakeSink {
        fn exists(&self, _location: &SinkLocation) -> Result<bool, SinkError> {
            self.calls.lock().expect("call log lock").push("exists");
            Ok(false)
        }

        fn commit(&self, _staged: &SinkLocation, _target: &SinkLocation) -> Result<(), SinkError> {
            self.calls.lock().expect("call log lock").push("commit");
            if self.should_fail_commit {
                return Err(SinkError::Commit {
                    reason: "rejected".to_string(),
                });
            }
            Ok(())
        }

        fn cleanup(&self, _staged: &SinkLocation) -> Result<(), SinkError> {
            self.calls.lock().expect("call log lock").push("cleanup");
            Ok(())
        }
    }

    /// r[impl pipeline-execution.streaming-io-port-boundary.atomicity]
    #[test]
    fn failed_commit_requires_explicit_cleanup() {
        let sink = FakeSink {
            calls: std::sync::Mutex::new(Vec::new()),
            should_fail_commit: true,
        };
        let staged = SinkLocation("stage".to_string());
        let target = SinkLocation("target".to_string());

        assert!(sink.commit(&staged, &target).is_err());
        assert_eq!(
            sink.calls.lock().expect("call log lock").as_slice(),
            ["commit"]
        );
        sink.cleanup(&staged).expect("cleanup should succeed");
        assert_eq!(
            sink.calls.lock().expect("call log lock").as_slice(),
            ["commit", "cleanup"]
        );
    }
}
