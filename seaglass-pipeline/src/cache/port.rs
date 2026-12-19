//! Application-owned cache capability contracts.
//!
//! Reusable execution exchanges Seaglass runtime tables and typed provenance
//! through this port. Concrete adapters own files, browser storage, and
//! backend serialization.

use crate::artifact_provenance::TypedArtifactProvenance;
use crate::runtime::RuntimeTable;

/// One cache lookup request from reusable execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheLookupRequest {
    /// Stable pipeline node identifier.
    pub node_id: String,
    /// Hash of the resolved primary input.
    pub input_hash: u64,
    /// Hash of the node behavior or configuration.
    pub config_hash: u64,
    /// Caller-supplied evaluation time in seconds since the Unix epoch.
    pub now_secs: u64,
}

/// Backend-neutral cached execution artifact.
#[derive(Debug, Clone, PartialEq)]
pub struct CacheArtifact {
    /// Seaglass-owned columnar table payload.
    pub table: RuntimeTable,
    /// Typed provenance used for fail-closed replay checks.
    pub provenance: Option<TypedArtifactProvenance>,
}

/// One cache write request from reusable execution.
#[derive(Debug, Clone, PartialEq)]
pub struct CacheWriteRequest {
    /// Stable pipeline node identifier.
    pub node_id: String,
    /// Hash of the resolved primary input.
    pub input_hash: u64,
    /// Hash of the node behavior or configuration.
    pub config_hash: u64,
    /// Hash of the materialized output.
    pub output_hash: u64,
    /// Caller-supplied write time in seconds since the Unix epoch.
    pub now_secs: u64,
    /// Backend-neutral artifact to persist.
    pub artifact: CacheArtifact,
}

/// Structured cache miss reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CachePortMissReason {
    /// No matching artifact exists.
    NotFound,
    /// The matching artifact expired.
    Expired,
}

/// Structured cache lookup outcome.
#[derive(Debug, Clone, PartialEq)]
pub enum CacheLookupOutcome {
    /// A reusable artifact was loaded.
    Hit(Box<CacheArtifact>),
    /// No reusable artifact exists.
    Miss { reason: CachePortMissReason },
    /// The injected capability explicitly disables caching.
    Disabled,
    /// Stored bytes or metadata are malformed.
    Corrupt { reason: String },
    /// The concrete backend cannot be reached.
    Unavailable { reason: String },
}

/// Structured cache write outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheWriteOutcome {
    /// The adapter stored the artifact.
    Stored,
    /// The injected capability explicitly disables caching.
    Disabled,
}

/// Backend-neutral cache statistics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CachePortStats {
    pub entry_count: usize,
    pub total_size_bytes: u64,
    pub cache_hits: usize,
    pub cache_misses: usize,
}

/// Application-owned cache operation failure.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CachePortError {
    #[error("cache request is invalid: {reason}")]
    InvalidRequest { reason: String },
    #[error("cache adapter failed: {reason}")]
    AdapterFailure { reason: String },
}

/// Native object bounds for injected cache adapters.
#[cfg(not(target_arch = "wasm32"))]
pub trait CachePortObjectBounds: Send + Sync {}

#[cfg(not(target_arch = "wasm32"))]
impl<T> CachePortObjectBounds for T where T: Send + Sync {}

/// WASM object bounds for injected cache adapters.
#[cfg(target_arch = "wasm32")]
pub trait CachePortObjectBounds {}

#[cfg(target_arch = "wasm32")]
impl<T> CachePortObjectBounds for T {}

/// Application-owned storage capability used by reusable execution.
pub trait CachePort: CachePortObjectBounds {
    fn lookup(
        &mut self,
        request: &CacheLookupRequest,
    ) -> Result<CacheLookupOutcome, CachePortError>;

    fn write(&mut self, request: CacheWriteRequest) -> Result<CacheWriteOutcome, CachePortError>;

    fn stats(&self, now_secs: u64) -> Result<Option<CachePortStats>, CachePortError>;

    fn clear(&mut self) -> Result<(), CachePortError>;
}

#[cfg(not(target_arch = "wasm32"))]
type SharedCachePort = std::sync::Arc<std::sync::Mutex<Box<dyn CachePort>>>;
#[cfg(target_arch = "wasm32")]
type SharedCachePort = std::rc::Rc<std::cell::RefCell<Box<dyn CachePort>>>;

/// Completed cache capability injected by a composition root.
#[derive(Clone)]
pub struct CacheCapability {
    inner: Option<SharedCachePort>,
}

impl core::fmt::Debug for CacheCapability {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter
            .debug_struct("CacheCapability")
            .field("enabled", &self.is_enabled())
            .finish()
    }
}

impl CacheCapability {
    /// Construct an explicit disabled-cache capability.
    pub fn disabled() -> Self {
        Self { inner: None }
    }

    /// Complete the port with one concrete adapter.
    pub fn enabled(adapter: impl CachePort + 'static) -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        let inner = std::sync::Arc::new(std::sync::Mutex::new(
            Box::new(adapter) as Box<dyn CachePort>
        ));
        #[cfg(target_arch = "wasm32")]
        let inner = std::rc::Rc::new(std::cell::RefCell::new(
            Box::new(adapter) as Box<dyn CachePort>
        ));
        Self { inner: Some(inner) }
    }

    /// Whether a composition root injected an enabled adapter.
    pub fn is_enabled(&self) -> bool {
        self.inner.is_some()
    }

    pub fn lookup(
        &self,
        request: &CacheLookupRequest,
    ) -> Result<CacheLookupOutcome, CachePortError> {
        let Some(inner) = self.inner.as_ref() else {
            return Ok(CacheLookupOutcome::Disabled);
        };

        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut adapter = inner.lock().map_err(|_| CachePortError::AdapterFailure {
                reason: "cache adapter lock is poisoned".to_string(),
            })?;
            adapter.lookup(request)
        }
        #[cfg(target_arch = "wasm32")]
        {
            inner.borrow_mut().lookup(request)
        }
    }

    pub fn write(&self, request: CacheWriteRequest) -> Result<CacheWriteOutcome, CachePortError> {
        let Some(inner) = self.inner.as_ref() else {
            return Ok(CacheWriteOutcome::Disabled);
        };

        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut adapter = inner.lock().map_err(|_| CachePortError::AdapterFailure {
                reason: "cache adapter lock is poisoned".to_string(),
            })?;
            adapter.write(request)
        }
        #[cfg(target_arch = "wasm32")]
        {
            inner.borrow_mut().write(request)
        }
    }

    pub fn stats(&self, now_secs: u64) -> Result<Option<CachePortStats>, CachePortError> {
        let Some(inner) = self.inner.as_ref() else {
            return Ok(None);
        };

        #[cfg(not(target_arch = "wasm32"))]
        {
            let adapter = inner.lock().map_err(|_| CachePortError::AdapterFailure {
                reason: "cache adapter lock is poisoned".to_string(),
            })?;
            adapter.stats(now_secs)
        }
        #[cfg(target_arch = "wasm32")]
        {
            inner.borrow().stats(now_secs)
        }
    }

    pub fn clear(&self) -> Result<(), CachePortError> {
        let Some(inner) = self.inner.as_ref() else {
            return Ok(());
        };

        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut adapter = inner.lock().map_err(|_| CachePortError::AdapterFailure {
                reason: "cache adapter lock is poisoned".to_string(),
            })?;
            adapter.clear()
        }
        #[cfg(target_arch = "wasm32")]
        {
            inner.borrow_mut().clear()
        }
    }
}

impl Default for CacheCapability {
    fn default() -> Self {
        Self::disabled()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FORBIDDEN_PUBLIC_PORT_MARKERS: [&str; 7] = [
        concat!("Data", "Frame"),
        concat!("pol", "ars"),
        concat!("Path", "Buf"),
        concat!("std", "::fs"),
        concat!("web", "_sys"),
        concat!("seaglass", "_platform"),
        concat!("Unified", "Cache"),
    ];

    #[test]
    fn public_port_contract_excludes_vendor_and_backend_types() {
        let source = include_str!("port.rs");
        let mut findings = Vec::new();
        for marker in FORBIDDEN_PUBLIC_PORT_MARKERS {
            if source.contains(marker) {
                findings.push(marker);
            }
        }

        assert_eq!(
            findings.len(),
            0,
            "public cache port contains forbidden markers: {findings:?}"
        );
    }

    #[test]
    fn disabled_capability_returns_explicit_disabled_outcomes() {
        let capability = CacheCapability::disabled();
        let lookup = capability
            .lookup(&lookup_request())
            .expect("disabled lookup should be a valid outcome");
        let write = capability
            .write(write_request())
            .expect("disabled write should be a valid outcome");

        assert_eq!(lookup, CacheLookupOutcome::Disabled);
        assert_eq!(write, CacheWriteOutcome::Disabled);
        assert!(!capability.is_enabled());
        assert_eq!(
            capability.stats(1).expect("disabled stats should work"),
            None
        );
    }

    #[test]
    fn adapter_failure_remains_structured() {
        let capability = CacheCapability::enabled(FailingCache);
        let error = capability
            .lookup(&lookup_request())
            .expect_err("failing adapter must return an error");

        assert!(matches!(
            error,
            CachePortError::AdapterFailure { reason } if reason.contains("lookup failed")
        ));
    }

    fn lookup_request() -> CacheLookupRequest {
        CacheLookupRequest {
            node_id: "node".to_string(),
            input_hash: 1,
            config_hash: 2,
            now_secs: 3,
        }
    }

    fn write_request() -> CacheWriteRequest {
        CacheWriteRequest {
            node_id: "node".to_string(),
            input_hash: 1,
            config_hash: 2,
            output_hash: 4,
            now_secs: 3,
            artifact: CacheArtifact {
                table: RuntimeTable::empty(),
                provenance: None,
            },
        }
    }

    struct FailingCache;

    impl CachePort for FailingCache {
        fn lookup(
            &mut self,
            _request: &CacheLookupRequest,
        ) -> Result<CacheLookupOutcome, CachePortError> {
            Err(CachePortError::AdapterFailure {
                reason: "lookup failed".to_string(),
            })
        }

        fn write(
            &mut self,
            _request: CacheWriteRequest,
        ) -> Result<CacheWriteOutcome, CachePortError> {
            Err(CachePortError::AdapterFailure {
                reason: "write failed".to_string(),
            })
        }

        fn stats(&self, _now_secs: u64) -> Result<Option<CachePortStats>, CachePortError> {
            Ok(None)
        }

        fn clear(&mut self) -> Result<(), CachePortError> {
            Ok(())
        }
    }
}
