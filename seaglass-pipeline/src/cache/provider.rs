//! Application-owned cache capability exports and test adapters.
//!
//! Composition roots construct native, web, or disabled capabilities. Reusable
//! execution depends only on the contracts re-exported from this module.

pub use super::port::{
    CacheArtifact, CacheCapability, CacheLookupOutcome, CacheLookupRequest, CachePort,
    CachePortError, CachePortMissReason, CachePortStats, CacheWriteOutcome, CacheWriteRequest,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::RuntimeTable;
    use std::collections::HashMap;

    const NODE_ID: &str = "node";
    const INPUT_HASH: u64 = 11;
    const CONFIG_HASH: u64 = 17;
    const OUTPUT_HASH: u64 = 23;
    const NOW_SECS: u64 = 29;

    #[test]
    fn fake_cache_roundtrips_backend_neutral_artifact() {
        let capability = CacheCapability::enabled(FakeCache::default());
        let write = capability
            .write(write_request())
            .expect("fake cache write should succeed");
        let lookup = capability
            .lookup(&lookup_request())
            .expect("fake cache lookup should succeed");

        assert_eq!(write, CacheWriteOutcome::Stored);
        assert!(matches!(lookup, CacheLookupOutcome::Hit(_)));
    }

    #[test]
    fn fake_cache_reports_miss_without_panicking() {
        let capability = CacheCapability::enabled(FakeCache::default());
        let lookup = capability
            .lookup(&lookup_request())
            .expect("empty fake cache lookup should succeed");

        assert_eq!(
            lookup,
            CacheLookupOutcome::Miss {
                reason: CachePortMissReason::NotFound,
            }
        );
    }

    #[test]
    fn fake_cache_can_report_stale_and_corrupt_outcomes() {
        let stale = CacheCapability::enabled(OutcomeCache {
            outcome: CacheLookupOutcome::Miss {
                reason: CachePortMissReason::Expired,
            },
        });
        let corrupt = CacheCapability::enabled(OutcomeCache {
            outcome: CacheLookupOutcome::Corrupt {
                reason: "bad payload".to_string(),
            },
        });

        assert!(matches!(
            stale.lookup(&lookup_request()).expect("stale outcome"),
            CacheLookupOutcome::Miss {
                reason: CachePortMissReason::Expired
            }
        ));
        assert!(matches!(
            corrupt.lookup(&lookup_request()).expect("corrupt outcome"),
            CacheLookupOutcome::Corrupt { .. }
        ));
    }

    #[derive(Default)]
    struct FakeCache {
        artifacts: HashMap<String, CacheArtifact>,
        hits: usize,
        misses: usize,
    }

    impl CachePort for FakeCache {
        fn lookup(
            &mut self,
            request: &CacheLookupRequest,
        ) -> Result<CacheLookupOutcome, CachePortError> {
            let key = cache_key(request);
            match self.artifacts.get(&key).cloned() {
                Some(artifact) => {
                    self.hits = self.hits.saturating_add(1);
                    Ok(CacheLookupOutcome::Hit(Box::new(artifact)))
                }
                None => {
                    self.misses = self.misses.saturating_add(1);
                    Ok(CacheLookupOutcome::Miss {
                        reason: CachePortMissReason::NotFound,
                    })
                }
            }
        }

        fn write(
            &mut self,
            request: CacheWriteRequest,
        ) -> Result<CacheWriteOutcome, CachePortError> {
            let key = cache_key(&CacheLookupRequest {
                node_id: request.node_id,
                input_hash: request.input_hash,
                config_hash: request.config_hash,
                now_secs: request.now_secs,
            });
            self.artifacts.insert(key, request.artifact);
            Ok(CacheWriteOutcome::Stored)
        }

        fn stats(&self, _now_secs: u64) -> Result<Option<CachePortStats>, CachePortError> {
            Ok(Some(CachePortStats {
                entry_count: self.artifacts.len(),
                total_size_bytes: 0,
                cache_hits: self.hits,
                cache_misses: self.misses,
            }))
        }

        fn clear(&mut self) -> Result<(), CachePortError> {
            self.artifacts.clear();
            Ok(())
        }
    }

    struct OutcomeCache {
        outcome: CacheLookupOutcome,
    }

    impl CachePort for OutcomeCache {
        fn lookup(
            &mut self,
            _request: &CacheLookupRequest,
        ) -> Result<CacheLookupOutcome, CachePortError> {
            Ok(self.outcome.clone())
        }

        fn write(
            &mut self,
            _request: CacheWriteRequest,
        ) -> Result<CacheWriteOutcome, CachePortError> {
            Ok(CacheWriteOutcome::Stored)
        }

        fn stats(&self, _now_secs: u64) -> Result<Option<CachePortStats>, CachePortError> {
            Ok(None)
        }

        fn clear(&mut self) -> Result<(), CachePortError> {
            Ok(())
        }
    }

    fn lookup_request() -> CacheLookupRequest {
        CacheLookupRequest {
            node_id: NODE_ID.to_string(),
            input_hash: INPUT_HASH,
            config_hash: CONFIG_HASH,
            now_secs: NOW_SECS,
        }
    }

    fn write_request() -> CacheWriteRequest {
        CacheWriteRequest {
            node_id: NODE_ID.to_string(),
            input_hash: INPUT_HASH,
            config_hash: CONFIG_HASH,
            output_hash: OUTPUT_HASH,
            now_secs: NOW_SECS,
            artifact: CacheArtifact {
                table: RuntimeTable::empty(),
                provenance: None,
            },
        }
    }

    fn cache_key(request: &CacheLookupRequest) -> String {
        format!(
            "{}_{}_{}",
            request.node_id, request.input_hash, request.config_hash
        )
    }
}
