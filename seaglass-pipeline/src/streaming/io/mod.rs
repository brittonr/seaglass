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

/// Writable staged artifact. The adapter owns the backing storage and its durability operation.
/// Implementations must not retain the entire output in memory.
pub trait SinkWrite: std::io::Write + Send {
    fn sync_all(&self) -> std::io::Result<()>;
    fn try_clone(&self) -> std::io::Result<Box<dyn SinkWrite>>;
}

/// r[impl pipeline-execution.streaming-io-port-boundary.contract]
/// Application-owned staged write, publication, and cleanup capability.
pub trait SinkPort: Send + Sync {
    fn exists(&self, location: &SinkLocation) -> Result<bool, SinkError>;
    fn create_staged(&self, staged: &SinkLocation) -> Result<Box<dyn SinkWrite>, SinkError>;
    fn commit(&self, staged: &SinkLocation, target: &SinkLocation) -> Result<(), SinkError>;
    fn cleanup(&self, staged: &SinkLocation) -> Result<(), SinkError>;
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SinkError {
    #[error("streaming sink metadata unavailable for {location}: {reason}")]
    Metadata { location: String, reason: String },
    #[error("streaming sink staged creation failed: {reason}")]
    Create { reason: String },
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
