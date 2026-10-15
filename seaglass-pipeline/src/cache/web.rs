/// Enhanced web cache with compression support for WASM environments.
pub mod compressed_cache {
    use super::super::port::{
        CacheArtifact, CacheLookupOutcome, CacheLookupRequest, CachePort, CachePortError,
        CachePortMissReason, CachePortStats, CacheWriteOutcome, CacheWriteRequest,
    };
    use super::super::web_storage::{
        CacheStoragePort, WebCacheStorageError, CACHE_ENTRY_KEY_PREFIX, CACHE_INDEX_STORAGE_KEY,
        CACHE_METADATA_STORAGE_KEY,
    };
    use crate::artifact_provenance::TypedArtifactProvenance;
    use polars::prelude::*;
    use serde::{de::DeserializeOwned, Deserialize, Serialize};
    use std::collections::{BTreeMap, HashMap};

    const MAX_COMPRESSED_WEB_CACHE_ENTRIES: usize = 50;
    const BYTES_PER_MEBIBYTE: f64 = 1_048_576.0;
    const DEFAULT_COMPRESSION_RATIO: f32 = 1.0;
    const EMPTY_HIT_RATE: f64 = 0.0;
    const INITIAL_ACCESS_COUNT: u32 = 1;
    const CACHE_KEY_SEPARATOR: &str = "_";
    const FOUR_SPACES: &str = "    ";
    const TAB: &str = "\t";
    const TWO_SPACES: &str = "  ";
    const ONE_SPACE: &str = " ";
    const DOUBLE_NEWLINE: &str = "\n\n";
    const SINGLE_NEWLINE: &str = "\n";
    const EMPTY_FIELD_PATTERN: &str = ",,";
    const EMPTY_FIELD_MARKER: &str = ",\0,";

    /// Enhanced cache entry with LRU tracking.
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct CacheEntryV2 {
        pub input_hash: u64,
        pub config_hash: u64,
        pub output_hash: u64,
        pub timestamp_created: f64,
        pub timestamp_accessed: f64,
        pub access_count: u32,
        pub size_bytes: usize,
        pub compressed_size_bytes: usize,
        pub compression_ratio: f32,
        pub row_count: usize,
        pub column_count: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub provenance: Option<TypedArtifactProvenance>,
    }

    /// LRU index for efficient eviction.
    #[derive(Debug, Clone, Serialize, Deserialize, Default)]
    pub struct LRUIndex {
        /// Maps cache key to last access time.
        pub access_times: BTreeMap<String, f64>,
        /// Total size of cached data.
        pub total_size: usize,
        /// Number of entries.
        pub entry_count: usize,
    }

    /// Compressed web cache with LRU eviction.
    pub struct CompressedWebCache<S> {
        storage: S,
        max_size_bytes: usize,
        metadata: HashMap<String, CacheEntryV2>,
        lru_index: LRUIndex,
        cache_hits: usize,
        cache_misses: usize,
        compression_savings: usize,
    }

    impl<S> CompressedWebCache<S>
    where
        S: CacheStoragePort,
    {
        /// Create a compressed web cache from an explicit storage port and limit.
        pub(crate) fn from_storage(
            storage: S,
            max_size_bytes: usize,
        ) -> Result<Self, WebCacheStorageError> {
            let metadata = load_json_or_default(&storage, CACHE_METADATA_STORAGE_KEY)?;
            let lru_index = load_json_or_default(&storage, CACHE_INDEX_STORAGE_KEY)?;

            Ok(Self {
                storage,
                max_size_bytes,
                metadata,
                lru_index,
                cache_hits: 0,
                cache_misses: 0,
                compression_savings: 0,
            })
        }

        /// Get cached DataFrame with LRU update.
        pub fn get(
            &mut self,
            node_id: &str,
            input_hash: u64,
            config_hash: u64,
            now: f64,
        ) -> Option<DataFrame> {
            let key = cache_key(node_id, input_hash, config_hash);
            match self.load_dataframe(&key, now) {
                Ok(data) => data,
                Err(error) => {
                    tracing::debug!("Failed to load web cache data: {error}");
                    None
                }
            }
        }

        fn load_dataframe(
            &mut self,
            key: &str,
            now: f64,
        ) -> Result<Option<DataFrame>, WebCacheStorageError> {
            if !self.touch_metadata_entry(key, now) {
                self.record_miss();
                return Ok(None);
            }

            let storage_key = storage_key_for_cache_key(key);
            let compressed_data = match self.storage.get_item(&storage_key) {
                Ok(Some(compressed_data)) => compressed_data,
                Ok(None) => {
                    self.record_miss();
                    return Ok(None);
                }
                Err(error) => {
                    self.record_miss();
                    return Err(error);
                }
            };
            let data = match Self::decompress_dataframe(&compressed_data) {
                Ok(data) => data,
                Err(error) => {
                    self.record_miss();
                    return Err(error);
                }
            };
            self.cache_hits = self.cache_hits.saturating_add(1);
            self.save_metadata()?;
            Ok(Some(data))
        }

        /// Store DataFrame with compression.
        pub fn put(
            &mut self,
            node_id: &str,
            input_hash: u64,
            config_hash: u64,
            output_hash: u64,
            data: &DataFrame,
            provenance: Option<TypedArtifactProvenance>,
            now: f64,
        ) -> Result<(), WebCacheStorageError> {
            let key = cache_key(node_id, input_hash, config_hash);
            let storage_key = storage_key_for_cache_key(&key);
            let (compressed_data, original_size) = Self::compress_dataframe(data)?;
            let compressed_size = compressed_data.len();

            self.evict_if_needed(compressed_size)?;
            self.storage.set_item(&storage_key, &compressed_data)?;

            let entry = create_cache_entry(CacheEntryRequest {
                input_hash,
                config_hash,
                output_hash,
                original_size,
                compressed_size,
                row_count: data.height(),
                column_count: data.width(),
                provenance,
                now,
            });
            self.compression_savings = self
                .compression_savings
                .saturating_add(original_size.saturating_sub(compressed_size));
            insert_cache_entry(&mut self.metadata, &mut self.lru_index, key, entry, now);

            self.save_metadata()?;
            self.save_index()?;

            Ok(())
        }

        /// Clear all cache entries.
        pub fn clear(&mut self) -> Result<(), WebCacheStorageError> {
            let keys_to_remove: Vec<String> = self.metadata.keys().cloned().collect();
            for key in keys_to_remove {
                self.evict_entry(&key)?;
            }

            self.metadata.clear();
            self.lru_index = LRUIndex::default();
            self.save_metadata()?;
            self.save_index()?;

            Ok(())
        }

        /// Get comprehensive cache statistics.
        pub fn stats(&self) -> CompressedCacheStats {
            let total_original_size: usize = self.metadata.values().map(|e| e.size_bytes).sum();
            let total_compressed_size: usize = self
                .metadata
                .values()
                .map(|e| e.compressed_size_bytes)
                .sum();
            let avg_compression_ratio = average_compression_ratio(&self.metadata);
            let total_lookups = self.cache_hits.saturating_add(self.cache_misses);

            CompressedCacheStats {
                entry_count: self.metadata.len(),
                total_size_mb: total_compressed_size as f64 / BYTES_PER_MEBIBYTE,
                original_size_mb: total_original_size as f64 / BYTES_PER_MEBIBYTE,
                compression_ratio: avg_compression_ratio,
                cache_hits: self.cache_hits,
                cache_misses: self.cache_misses,
                hit_rate: hit_rate(self.cache_hits, total_lookups),
                compression_savings_mb: self.compression_savings as f64 / BYTES_PER_MEBIBYTE,
            }
        }

        /// Construct a web adapter from explicit storage and byte limit.
        pub fn from_cache_storage(
            storage: S,
            max_size_bytes: usize,
        ) -> Result<Self, WebCacheStorageError> {
            Self::from_storage(storage, max_size_bytes)
        }

        /// Compress DataFrame to string representation.
        fn compress_dataframe(df: &DataFrame) -> Result<(String, usize), WebCacheStorageError> {
            let mut csv_buffer = Vec::new();
            CsvWriter::new(&mut csv_buffer)
                .finish(&mut df.clone())
                .map_err(|error| {
                    WebCacheStorageError::serialization_failed(
                        CACHE_ENTRY_KEY_PREFIX,
                        format!("Failed to serialize DataFrame: {error}"),
                    )
                })?;

            let original_size = csv_buffer.len();
            let csv_string = String::from_utf8(csv_buffer).map_err(|error| {
                WebCacheStorageError::serialization_failed(
                    CACHE_ENTRY_KEY_PREFIX,
                    format!("Failed to convert CSV to string: {error}"),
                )
            })?;
            let compressed = simple_compress(&csv_string);

            Ok((compressed, original_size))
        }

        /// Decompress DataFrame from storage.
        fn decompress_dataframe(compressed_data: &str) -> Result<DataFrame, WebCacheStorageError> {
            let decompressed = simple_decompress(compressed_data);

            CsvReadOptions::default()
                .with_has_header(true)
                .into_reader_with_file_handle(std::io::Cursor::new(decompressed))
                .finish()
                .map_err(|error| {
                    WebCacheStorageError::malformed_payload(
                        CACHE_ENTRY_KEY_PREFIX,
                        format!("Failed to parse decompressed CSV: {error}"),
                    )
                })
        }

        /// Imperative shell: evict entries identified by `plan_eviction`.
        fn evict_if_needed(&mut self, new_size: usize) -> Result<(), WebCacheStorageError> {
            if new_size > self.max_size_bytes {
                return Err(WebCacheStorageError::CapacityExceeded {
                    requested_bytes: new_size,
                    max_bytes: self.max_size_bytes,
                });
            }
            let keys = plan_eviction(
                &self.metadata,
                &self.lru_index,
                new_size,
                self.max_size_bytes,
                MAX_COMPRESSED_WEB_CACHE_ENTRIES,
            );
            for key in keys {
                self.evict_entry(&key)?;
            }
            Ok(())
        }

        /// Evict a single cache entry.
        fn evict_entry(&mut self, key: &str) -> Result<(), WebCacheStorageError> {
            let storage_key = storage_key_for_cache_key(key);
            self.storage.remove_item(&storage_key)?;
            remove_cache_entry(&mut self.metadata, &mut self.lru_index, key);
            Ok(())
        }

        /// Save metadata to storage.
        fn save_metadata(&self) -> Result<(), WebCacheStorageError> {
            save_json(&self.storage, CACHE_METADATA_STORAGE_KEY, &self.metadata)
        }

        /// Save LRU index.
        fn save_index(&self) -> Result<(), WebCacheStorageError> {
            save_json(&self.storage, CACHE_INDEX_STORAGE_KEY, &self.lru_index)
        }

        fn touch_metadata_entry(&mut self, key: &str, now: f64) -> bool {
            if let Some(entry) = self.metadata.get_mut(key) {
                entry.timestamp_accessed = now;
                entry.access_count = entry.access_count.saturating_add(1);
                self.lru_index.access_times.insert(key.to_string(), now);
                return true;
            }
            false
        }

        fn record_miss(&mut self) {
            self.cache_misses = self.cache_misses.saturating_add(1);
        }
    }

    impl<S> CachePort for CompressedWebCache<S>
    where
        S: CacheStoragePort + Send + Sync,
    {
        fn lookup(
            &mut self,
            request: &CacheLookupRequest,
        ) -> Result<CacheLookupOutcome, CachePortError> {
            if request.node_id.trim().is_empty() {
                return Err(CachePortError::InvalidRequest {
                    reason: "cache lookup node id must not be empty".to_string(),
                });
            }
            let key = cache_key(&request.node_id, request.input_hash, request.config_hash);
            if !self.metadata.contains_key(&key) {
                self.record_miss();
                return Ok(CacheLookupOutcome::Miss {
                    reason: CachePortMissReason::NotFound,
                });
            }
            let data = match self.load_dataframe(&key, request.now_secs as f64 * 1_000.0) {
                Ok(Some(data)) => data,
                Ok(None) => {
                    return Ok(CacheLookupOutcome::Corrupt {
                        reason: "web cache payload is missing".to_string(),
                    });
                }
                Err(
                    WebCacheStorageError::Unavailable { reason }
                    | WebCacheStorageError::OperationFailed { reason, .. }
                    | WebCacheStorageError::EnumerationFailed { reason, .. },
                ) => {
                    return Ok(CacheLookupOutcome::Unavailable { reason });
                }
                Err(error) => {
                    return Ok(CacheLookupOutcome::Corrupt {
                        reason: error.to_string(),
                    });
                }
            };
            let provenance = self
                .metadata
                .get(&key)
                .and_then(|entry| entry.provenance.clone());
            let table =
                crate::backend::polars::data_frame_to_runtime_table(&data).map_err(|error| {
                    CachePortError::AdapterFailure {
                        reason: format!("web cache table conversion failed: {error}"),
                    }
                })?;
            Ok(CacheLookupOutcome::Hit(Box::new(CacheArtifact {
                table,
                provenance,
            })))
        }

        fn write(
            &mut self,
            request: CacheWriteRequest,
        ) -> Result<CacheWriteOutcome, CachePortError> {
            if request.node_id.trim().is_empty() {
                return Err(CachePortError::InvalidRequest {
                    reason: "cache write node id must not be empty".to_string(),
                });
            }
            let data = crate::backend::polars::runtime_table_to_data_frame(request.artifact.table)
                .map_err(|error| CachePortError::AdapterFailure {
                    reason: format!("web cache table conversion failed: {error}"),
                })?;
            self.put(
                &request.node_id,
                request.input_hash,
                request.config_hash,
                request.output_hash,
                &data,
                request.artifact.provenance,
                request.now_secs as f64 * 1_000.0,
            )
            .map_err(web_adapter_error)?;
            Ok(CacheWriteOutcome::Stored)
        }

        fn stats(&self, _now_secs: u64) -> Result<Option<CachePortStats>, CachePortError> {
            let stats = self.stats();
            let total_size_bytes = self.metadata.values().fold(0_u64, |total, entry| {
                total.saturating_add(entry.compressed_size_bytes as u64)
            });
            Ok(Some(CachePortStats {
                entry_count: stats.entry_count,
                total_size_bytes,
                cache_hits: stats.cache_hits,
                cache_misses: stats.cache_misses,
            }))
        }

        fn clear(&mut self) -> Result<(), CachePortError> {
            self.clear().map_err(web_adapter_error)
        }
    }

    fn web_adapter_error(error: WebCacheStorageError) -> CachePortError {
        CachePortError::AdapterFailure {
            reason: error.to_string(),
        }
    }

    /// Functional core: determine which keys to evict to fit `new_size`.
    fn plan_eviction(
        metadata: &HashMap<String, CacheEntryV2>,
        lru_index: &LRUIndex,
        new_size: usize,
        max_size: usize,
        max_entries: usize,
    ) -> Vec<String> {
        let mut keys_to_evict = Vec::new();
        let mut projected_size = lru_index.total_size;
        let mut projected_count = lru_index.entry_count;

        let mut access_times: Vec<(&String, &f64)> = lru_index.access_times.iter().collect();
        access_times.sort_by(|left, right| left.1.total_cmp(right.1));

        for (key, _) in access_times {
            if (projected_size.saturating_add(new_size) <= max_size)
                && (projected_count < max_entries)
            {
                break;
            }
            if let Some(entry) = metadata.get(key) {
                projected_size = projected_size.saturating_sub(entry.compressed_size_bytes);
                projected_count = projected_count.saturating_sub(1);
            }
            keys_to_evict.push(key.clone());
        }

        keys_to_evict
    }

    /// Named request for cache entry metadata construction.
    struct CacheEntryRequest {
        input_hash: u64,
        config_hash: u64,
        output_hash: u64,
        original_size: usize,
        compressed_size: usize,
        row_count: usize,
        column_count: usize,
        provenance: Option<TypedArtifactProvenance>,
        now: f64,
    }

    /// Functional core: build cache entry metadata from measurements.
    fn create_cache_entry(request: CacheEntryRequest) -> CacheEntryV2 {
        let compression_ratio = if request.original_size > 0 {
            request.compressed_size as f32 / request.original_size as f32
        } else {
            DEFAULT_COMPRESSION_RATIO
        };
        CacheEntryV2 {
            input_hash: request.input_hash,
            config_hash: request.config_hash,
            output_hash: request.output_hash,
            timestamp_created: request.now,
            timestamp_accessed: request.now,
            access_count: INITIAL_ACCESS_COUNT,
            size_bytes: request.original_size,
            compressed_size_bytes: request.compressed_size,
            compression_ratio,
            row_count: request.row_count,
            column_count: request.column_count,
            provenance: request.provenance,
        }
    }

    fn cache_key(node_id: &str, input_hash: u64, config_hash: u64) -> String {
        [
            node_id.to_string(),
            input_hash.to_string(),
            config_hash.to_string(),
        ]
        .join(CACHE_KEY_SEPARATOR)
    }

    fn storage_key_for_cache_key(key: &str) -> String {
        format!("{CACHE_ENTRY_KEY_PREFIX}{key}")
    }

    fn simple_compress(data: &str) -> String {
        data.replace(FOUR_SPACES, TAB)
            .replace(TWO_SPACES, ONE_SPACE)
            .replace(DOUBLE_NEWLINE, SINGLE_NEWLINE)
            .replace(EMPTY_FIELD_PATTERN, EMPTY_FIELD_MARKER)
    }

    fn simple_decompress(compressed_data: &str) -> String {
        compressed_data
            .replace(TAB, FOUR_SPACES)
            .replace(EMPTY_FIELD_MARKER, EMPTY_FIELD_PATTERN)
    }

    fn load_json_or_default<T>(
        storage: &impl CacheStoragePort,
        key: &str,
    ) -> Result<T, WebCacheStorageError>
    where
        T: DeserializeOwned + Default,
    {
        match storage.get_item(key)? {
            Some(data) => serde_json::from_str(&data)
                .map_err(|error| WebCacheStorageError::corrupt_json(key, error.to_string())),
            None => Ok(T::default()),
        }
    }

    fn save_json<T>(
        storage: &impl CacheStoragePort,
        key: &str,
        value: &T,
    ) -> Result<(), WebCacheStorageError>
    where
        T: Serialize,
    {
        let json = serde_json::to_string(value)
            .map_err(|error| WebCacheStorageError::serialization_failed(key, error.to_string()))?;
        storage.set_item(key, &json)
    }

    fn insert_cache_entry(
        metadata: &mut HashMap<String, CacheEntryV2>,
        lru_index: &mut LRUIndex,
        key: String,
        entry: CacheEntryV2,
        now: f64,
    ) {
        let compressed_size = entry.compressed_size_bytes;
        if let Some(previous) = metadata.insert(key.clone(), entry) {
            lru_index.total_size = lru_index
                .total_size
                .saturating_sub(previous.compressed_size_bytes);
        } else {
            lru_index.entry_count = lru_index.entry_count.saturating_add(1);
        }
        lru_index.total_size = lru_index.total_size.saturating_add(compressed_size);
        lru_index.access_times.insert(key, now);
    }

    fn remove_cache_entry(
        metadata: &mut HashMap<String, CacheEntryV2>,
        lru_index: &mut LRUIndex,
        key: &str,
    ) {
        if let Some(entry) = metadata.remove(key) {
            lru_index.total_size = lru_index
                .total_size
                .saturating_sub(entry.compressed_size_bytes);
            lru_index.entry_count = lru_index.entry_count.saturating_sub(1);
        }
        lru_index.access_times.remove(key);
    }

    fn average_compression_ratio(metadata: &HashMap<String, CacheEntryV2>) -> f32 {
        if metadata.is_empty() {
            return DEFAULT_COMPRESSION_RATIO;
        }
        metadata.values().map(|e| e.compression_ratio).sum::<f32>() / metadata.len() as f32
    }

    fn hit_rate(cache_hits: usize, total_lookups: usize) -> f64 {
        if total_lookups == 0 {
            return EMPTY_HIT_RATE;
        }
        cache_hits as f64 / total_lookups as f64
    }

    #[derive(Debug)]
    #[allow(dead_code)]
    pub struct CompressedCacheStats {
        pub entry_count: usize,
        pub total_size_mb: f64,
        pub original_size_mb: f64,
        pub compression_ratio: f32,
        pub cache_hits: usize,
        pub cache_misses: usize,
        pub hit_rate: f64,
        pub compression_savings_mb: f64,
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::artifact_provenance::{
            dataframe_schema_provenance, ArtifactProducer, TypedArtifactKind,
            TypedArtifactProvenance, TypedArtifactProvenanceInput,
        };
        use crate::cache::web_storage::{
            StorageEntry, WebCacheStorageError, WebCacheStorageOperation,
        };
        use polars::df;
        use seaglass_types::pipeline::ContentFingerprint;
        use std::cell::RefCell;
        use std::rc::Rc;
        use std::sync::{Arc, Mutex};

        const NODE_ID: &str = "node-a";
        const INPUT_HASH: u64 = 11;
        const CONFIG_HASH: u64 = 22;
        const OUTPUT_HASH: u64 = 33;
        const WRITE_TIME: f64 = 44.0;
        const READ_TIME: f64 = 55.0;
        const ROW_COUNT: usize = 1;
        const COLUMN_COUNT: usize = 1;
        const VALUE: i64 = 7;
        const EXPECTED_STORAGE_KEY: &str = "seaglass_cache_v2_node-a_11_22";
        const CACHE_KEY: &str = "node-a_11_22";
        const OLDEST_KEY: &str = "oldest";
        const NEWEST_KEY: &str = "newest";
        const OLDEST_TIME: f64 = 1.0;
        const NEWEST_TIME: f64 = 2.0;
        const ORIGINAL_SIZE: usize = 128;
        const COMPRESSED_SIZE: usize = 64;
        const SECOND_COMPRESSED_SIZE: usize = 32;
        const NEW_ENTRY_SIZE: usize = 48;
        const MAX_SIZE_AFTER_EVICTION: usize = 96;
        const MAX_ENTRIES_AFTER_EVICTION: usize = 2;
        const ZERO_SIZE: usize = 0;
        const FIRST_ACCESS: u32 = 1;
        const SECOND_ACCESS: u32 = 2;
        const UNAVAILABLE_REASON: &str = "No window object";
        const QUOTA_REASON: &str = "quota exceeded";
        const REMOVE_REASON: &str = "remove failed";
        const CORRUPT_METADATA: &str = "{not-json";
        const TEST_CACHE_MAX_SIZE_BYTES: usize = 4 * 1_024 * 1_024;
        const PIPELINE_DIGEST: &str =
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        const NODE_DIGEST: &str =
            "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        const OPTIONS_DIGEST: &str =
            "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";

        #[test]
        fn valid_put_get_roundtrip_preserves_storage_key_and_stats() {
            let storage = FakeCacheStorage::default();
            let inspection = storage.clone();
            let mut cache = CompressedWebCache::from_storage(storage, TEST_CACHE_MAX_SIZE_BYTES)
                .expect("cache should initialize");
            let data = test_dataframe();

            cache
                .put(
                    NODE_ID,
                    INPUT_HASH,
                    CONFIG_HASH,
                    OUTPUT_HASH,
                    &data,
                    None,
                    WRITE_TIME,
                )
                .expect("put should store compressed data");

            assert!(inspection.contains_key(EXPECTED_STORAGE_KEY));
            assert!(inspection.contains_key(CACHE_METADATA_STORAGE_KEY));
            assert!(inspection.contains_key(CACHE_INDEX_STORAGE_KEY));

            let cached = cache
                .get(NODE_ID, INPUT_HASH, CONFIG_HASH, READ_TIME)
                .expect("stored dataframe should hit");
            let stats = cache.stats();

            assert_eq!(cached.height(), ROW_COUNT);
            assert_eq!(cached.width(), COLUMN_COUNT);
            assert_eq!(stats.entry_count, ROW_COUNT);
            assert_eq!(stats.cache_hits, ROW_COUNT);
            assert_eq!(stats.cache_misses, ZERO_SIZE);
            assert!(stats.hit_rate > EMPTY_HIT_RATE);
        }

        #[test]
        fn port_roundtrip_preserves_typed_provenance() {
            let storage = ThreadSafeCacheStorage::default();
            let mut cache = CompressedWebCache::from_storage(storage, TEST_CACHE_MAX_SIZE_BYTES)
                .expect("cache should initialize");
            let provenance = test_provenance();
            let table = crate::backend::polars::data_frame_to_runtime_table(&test_dataframe())
                .expect("test table should adapt");
            CachePort::write(
                &mut cache,
                CacheWriteRequest {
                    node_id: NODE_ID.to_string(),
                    input_hash: INPUT_HASH,
                    config_hash: CONFIG_HASH,
                    output_hash: OUTPUT_HASH,
                    now_secs: WRITE_TIME as u64,
                    artifact: CacheArtifact {
                        table,
                        provenance: Some(provenance.clone()),
                    },
                },
            )
            .expect("port write should succeed");

            let outcome = CachePort::lookup(
                &mut cache,
                &CacheLookupRequest {
                    node_id: NODE_ID.to_string(),
                    input_hash: INPUT_HASH,
                    config_hash: CONFIG_HASH,
                    now_secs: READ_TIME as u64,
                },
            )
            .expect("port lookup should succeed");

            let CacheLookupOutcome::Hit(artifact) = outcome else {
                panic!("port lookup should return a hit");
            };
            assert_eq!(artifact.provenance, Some(provenance));
        }

        #[test]
        fn payload_over_configured_budget_fails_before_storage_write() {
            let storage = FakeCacheStorage::default();
            let inspection = storage.clone();
            let mut cache = CompressedWebCache::from_storage(storage, ZERO_SIZE)
                .expect("cache should initialize");

            let error = cache
                .put(
                    NODE_ID,
                    INPUT_HASH,
                    CONFIG_HASH,
                    OUTPUT_HASH,
                    &test_dataframe(),
                    None,
                    WRITE_TIME,
                )
                .expect_err("payload over the explicit limit must fail");

            assert!(matches!(
                error,
                WebCacheStorageError::CapacityExceeded {
                    requested_bytes,
                    max_bytes: ZERO_SIZE,
                } if requested_bytes > ZERO_SIZE
            ));
            assert!(!inspection.contains_key(EXPECTED_STORAGE_KEY));
        }

        #[test]
        fn cache_entry_metadata_core_handles_empty_original_size() {
            let entry = create_cache_entry(CacheEntryRequest {
                input_hash: INPUT_HASH,
                config_hash: CONFIG_HASH,
                output_hash: OUTPUT_HASH,
                original_size: ZERO_SIZE,
                compressed_size: ZERO_SIZE,
                row_count: ZERO_SIZE,
                column_count: ZERO_SIZE,
                provenance: None,
                now: WRITE_TIME,
            });

            assert_eq!(entry.compression_ratio, DEFAULT_COMPRESSION_RATIO);
            assert_eq!(entry.access_count, FIRST_ACCESS);
        }

        #[test]
        fn lru_eviction_core_selects_oldest_entries_until_limits_fit() {
            let mut metadata = HashMap::new();
            metadata.insert(
                OLDEST_KEY.to_string(),
                cache_entry_with_size(COMPRESSED_SIZE, OLDEST_TIME),
            );
            metadata.insert(
                NEWEST_KEY.to_string(),
                cache_entry_with_size(SECOND_COMPRESSED_SIZE, NEWEST_TIME),
            );
            let lru_index = LRUIndex {
                access_times: BTreeMap::from([
                    (OLDEST_KEY.to_string(), OLDEST_TIME),
                    (NEWEST_KEY.to_string(), NEWEST_TIME),
                ]),
                total_size: COMPRESSED_SIZE.saturating_add(SECOND_COMPRESSED_SIZE),
                entry_count: MAX_ENTRIES_AFTER_EVICTION,
            };

            let keys = plan_eviction(
                &metadata,
                &lru_index,
                NEW_ENTRY_SIZE,
                MAX_SIZE_AFTER_EVICTION,
                MAX_ENTRIES_AFTER_EVICTION,
            );

            assert_eq!(keys, vec![OLDEST_KEY.to_string()]);
        }

        #[test]
        fn corrupt_metadata_json_fails_initialization_with_structured_error() {
            let storage = FakeCacheStorage::default();
            storage.insert_raw(CACHE_METADATA_STORAGE_KEY, CORRUPT_METADATA);

            let error = expect_cache_initialization_error(
                CompressedWebCache::from_storage(storage, TEST_CACHE_MAX_SIZE_BYTES),
                "corrupt metadata must fail closed",
            );

            assert!(matches!(
                error,
                WebCacheStorageError::CorruptJson { key, .. }
                    if key == CACHE_METADATA_STORAGE_KEY
            ));
        }

        #[test]
        fn unavailable_storage_fails_initialization_with_structured_error() {
            let storage = FakeCacheStorage::default();
            storage.fail_reads_with(WebCacheStorageError::Unavailable {
                reason: UNAVAILABLE_REASON.to_string(),
            });

            let error = expect_cache_initialization_error(
                CompressedWebCache::from_storage(storage, TEST_CACHE_MAX_SIZE_BYTES),
                "unavailable browser storage must fail",
            );

            assert!(matches!(
                error,
                WebCacheStorageError::Unavailable { reason } if reason == UNAVAILABLE_REASON
            ));
        }

        #[test]
        fn storage_read_failure_is_a_cache_miss_without_stale_reuse() {
            let storage = FakeCacheStorage::default();
            seed_metadata(&storage);
            storage.insert_raw(EXPECTED_STORAGE_KEY, "not,a,dataframe");
            let mut cache =
                CompressedWebCache::from_storage(storage.clone(), TEST_CACHE_MAX_SIZE_BYTES)
                    .expect("cache should initialize");
            storage.fail_reads_with(WebCacheStorageError::operation_failed(
                WebCacheStorageOperation::Read,
                EXPECTED_STORAGE_KEY,
                QUOTA_REASON,
            ));

            assert!(cache
                .get(NODE_ID, INPUT_HASH, CONFIG_HASH, READ_TIME)
                .is_none());
            assert_eq!(cache.stats().cache_misses, ROW_COUNT);
        }

        #[test]
        fn quota_like_write_failure_surfaces_structured_error() {
            let storage = FakeCacheStorage::default();
            let mut cache =
                CompressedWebCache::from_storage(storage.clone(), TEST_CACHE_MAX_SIZE_BYTES)
                    .expect("cache should initialize");
            storage.fail_writes_with(WebCacheStorageError::operation_failed(
                WebCacheStorageOperation::Write,
                EXPECTED_STORAGE_KEY,
                QUOTA_REASON,
            ));

            let error = cache
                .put(
                    NODE_ID,
                    INPUT_HASH,
                    CONFIG_HASH,
                    OUTPUT_HASH,
                    &test_dataframe(),
                    None,
                    WRITE_TIME,
                )
                .expect_err("write failure should surface");

            assert!(matches!(
                error,
                WebCacheStorageError::OperationFailed {
                    operation: WebCacheStorageOperation::Write,
                    key,
                    reason,
                } if key == EXPECTED_STORAGE_KEY && reason == QUOTA_REASON
            ));
        }

        #[test]
        fn failed_remove_surfaces_structured_error() {
            let storage = FakeCacheStorage::default();
            let mut cache =
                CompressedWebCache::from_storage(storage.clone(), TEST_CACHE_MAX_SIZE_BYTES)
                    .expect("cache should initialize");
            cache
                .put(
                    NODE_ID,
                    INPUT_HASH,
                    CONFIG_HASH,
                    OUTPUT_HASH,
                    &test_dataframe(),
                    None,
                    WRITE_TIME,
                )
                .expect("put should seed storage");
            storage.fail_removes_with(WebCacheStorageError::operation_failed(
                WebCacheStorageOperation::Remove,
                EXPECTED_STORAGE_KEY,
                REMOVE_REASON,
            ));

            let error = cache.clear().expect_err("remove failure should surface");

            assert!(matches!(
                error,
                WebCacheStorageError::OperationFailed {
                    operation: WebCacheStorageOperation::Remove,
                    key,
                    reason,
                } if key == EXPECTED_STORAGE_KEY && reason == REMOVE_REASON
            ));
        }

        fn test_dataframe() -> DataFrame {
            df!("value" => [VALUE]).expect("test dataframe should build")
        }

        fn test_provenance() -> TypedArtifactProvenance {
            let pipeline = fingerprint(PIPELINE_DIGEST);
            let node = fingerprint(NODE_DIGEST);
            let options = fingerprint(OPTIONS_DIGEST);
            TypedArtifactProvenance::new(TypedArtifactProvenanceInput {
                kind: TypedArtifactKind::CacheEntry,
                pipeline_fingerprint: &pipeline,
                node_fingerprint: Some(&node),
                input_hash: INPUT_HASH,
                output_hash: Some(OUTPUT_HASH),
                schema: dataframe_schema_provenance(&test_dataframe()),
                report_type: None,
                execution_options_fingerprint: &options,
                producer: ArtifactProducer::seaglass_pipeline(),
            })
        }

        fn fingerprint(hex: &str) -> ContentFingerprint {
            ContentFingerprint {
                canonicalization: "test.behavior.v1".to_string(),
                algorithm: "blake3-256".to_string(),
                hex: hex.to_string(),
            }
        }

        fn cache_entry_with_size(compressed_size: usize, now: f64) -> CacheEntryV2 {
            create_cache_entry(CacheEntryRequest {
                input_hash: INPUT_HASH,
                config_hash: CONFIG_HASH,
                output_hash: OUTPUT_HASH,
                original_size: ORIGINAL_SIZE,
                compressed_size,
                row_count: ROW_COUNT,
                column_count: COLUMN_COUNT,
                provenance: None,
                now,
            })
        }

        fn seed_metadata(storage: &FakeCacheStorage) {
            let mut metadata = HashMap::new();
            let mut entry = cache_entry_with_size(COMPRESSED_SIZE, WRITE_TIME);
            entry.access_count = SECOND_ACCESS;
            metadata.insert(CACHE_KEY.to_string(), entry);
            let metadata_json =
                serde_json::to_string(&metadata).expect("metadata fixture should serialize");
            storage.insert_raw(CACHE_METADATA_STORAGE_KEY, &metadata_json);
        }

        fn expect_cache_initialization_error<S>(
            result: Result<CompressedWebCache<S>, WebCacheStorageError>,
            message: &str,
        ) -> WebCacheStorageError {
            match result {
                Ok(_) => panic!("{message}"),
                Err(error) => error,
            }
        }

        #[derive(Clone, Default)]
        struct ThreadSafeCacheStorage {
            items: Arc<Mutex<HashMap<String, String>>>,
        }

        impl CacheStoragePort for ThreadSafeCacheStorage {
            fn get_item(&self, key: &str) -> Result<Option<String>, WebCacheStorageError> {
                self.items
                    .lock()
                    .map(|items| items.get(key).cloned())
                    .map_err(|error| WebCacheStorageError::Unavailable {
                        reason: error.to_string(),
                    })
            }

            fn set_item(&self, key: &str, value: &str) -> Result<(), WebCacheStorageError> {
                self.items
                    .lock()
                    .map(|mut items| {
                        items.insert(key.to_string(), value.to_string());
                    })
                    .map_err(|error| WebCacheStorageError::Unavailable {
                        reason: error.to_string(),
                    })
            }

            fn remove_item(&self, key: &str) -> Result<(), WebCacheStorageError> {
                self.items
                    .lock()
                    .map(|mut items| {
                        items.remove(key);
                    })
                    .map_err(|error| WebCacheStorageError::Unavailable {
                        reason: error.to_string(),
                    })
            }

            fn entries_with_prefix(
                &self,
                prefix: &str,
            ) -> Result<Vec<StorageEntry>, WebCacheStorageError> {
                self.items
                    .lock()
                    .map(|items| {
                        items
                            .iter()
                            .filter(|(key, _)| key.starts_with(prefix))
                            .map(|(key, value)| StorageEntry::new(key.clone(), value.len()))
                            .collect()
                    })
                    .map_err(|error| WebCacheStorageError::Unavailable {
                        reason: error.to_string(),
                    })
            }
        }

        #[derive(Clone, Default)]
        struct FakeCacheStorage {
            items: Rc<RefCell<HashMap<String, String>>>,
            failures: Rc<RefCell<FakeFailures>>,
        }

        impl FakeCacheStorage {
            fn insert_raw(&self, key: &str, value: &str) {
                self.items
                    .borrow_mut()
                    .insert(key.to_string(), value.to_string());
            }

            fn contains_key(&self, key: &str) -> bool {
                self.items.borrow().contains_key(key)
            }

            fn fail_reads_with(&self, error: WebCacheStorageError) {
                self.failures.borrow_mut().read = Some(error);
            }

            fn fail_writes_with(&self, error: WebCacheStorageError) {
                self.failures.borrow_mut().write = Some(error);
            }

            fn fail_removes_with(&self, error: WebCacheStorageError) {
                self.failures.borrow_mut().remove = Some(error);
            }
        }

        #[derive(Default)]
        struct FakeFailures {
            read: Option<WebCacheStorageError>,
            write: Option<WebCacheStorageError>,
            remove: Option<WebCacheStorageError>,
            enumerate: Option<WebCacheStorageError>,
        }

        impl CacheStoragePort for FakeCacheStorage {
            fn get_item(&self, key: &str) -> Result<Option<String>, WebCacheStorageError> {
                if let Some(error) = self.failures.borrow().read.clone() {
                    return Err(error);
                }
                Ok(self.items.borrow().get(key).cloned())
            }

            fn set_item(&self, key: &str, value: &str) -> Result<(), WebCacheStorageError> {
                if let Some(error) = self.failures.borrow().write.clone() {
                    return Err(error);
                }
                self.insert_raw(key, value);
                Ok(())
            }

            fn remove_item(&self, key: &str) -> Result<(), WebCacheStorageError> {
                if let Some(error) = self.failures.borrow().remove.clone() {
                    return Err(error);
                }
                self.items.borrow_mut().remove(key);
                Ok(())
            }

            fn entries_with_prefix(
                &self,
                prefix: &str,
            ) -> Result<Vec<StorageEntry>, WebCacheStorageError> {
                if let Some(error) = self.failures.borrow().enumerate.clone() {
                    return Err(error);
                }
                let mut entries: Vec<StorageEntry> = self
                    .items
                    .borrow()
                    .iter()
                    .filter(|(key, _)| key.starts_with(prefix))
                    .map(|(key, value)| StorageEntry::new(key.clone(), value.len()))
                    .collect();
                entries.sort_by(|left, right| left.key.cmp(&right.key));
                Ok(entries)
            }
        }
    }
}
