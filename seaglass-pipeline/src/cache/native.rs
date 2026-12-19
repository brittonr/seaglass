use polars::prelude::*;
use serde::{Deserialize, Serialize};

use crate::artifact_provenance::TypedArtifactProvenance;
use crate::cache::facts::{
    cache_entry_expired, cache_key_from_parts, cache_write_facts, compute_cache_stats_facts,
    lookup_cache_entry_fact, CacheCounterFacts, CacheEntryFacts, CacheExpiryFacts, CacheKey,
    CacheKeyParts, CacheLookupDecision, CacheStatsFacts,
    CacheWriteRequest as CacheFactsWriteRequest, StoredCacheEntryFacts,
};
use crate::cache::port::{
    CacheArtifact, CacheLookupOutcome, CacheLookupRequest, CachePort, CachePortError,
    CachePortMissReason, CachePortStats, CacheWriteOutcome,
    CacheWriteRequest as CachePortWriteRequest,
};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use thiserror::Error;
use web_time::{SystemTime, UNIX_EPOCH};

static CACHE_TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

const DEFAULT_METADATA_CAPACITY_COUNT: usize = 16;
const BYTES_PER_MEBIBYTE: f64 = 1_048_576.0;
const BYTES_PER_MEBIBYTE_U64: u64 = 1_048_576;

/// Cache operation error types
#[derive(Error, Debug)]
pub enum CacheError {
    #[error("Failed to create cache directory: {0}")]
    DirectoryCreation(#[from] std::io::Error),

    #[error("Failed to read cache metadata: {0}")]
    MetadataRead(String),

    #[error("Failed to write cache metadata: {0}")]
    MetadataWrite(String),

    #[error("Failed to serialize metadata: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("Failed to create cache file: {0}")]
    FileCreation(String),

    #[error("Failed to write cache data: {0}")]
    DataWrite(String),

    #[error("Failed to remove cache file: {0}")]
    FileRemoval(String),

    #[error("Cache entry not found for key: {0}")]
    EntryNotFound(String),

    #[error("Cache entry expired for key: {0}")]
    EntryExpired(String),

    #[error("Polars error: {0}")]
    Polars(#[from] PolarsError),

    #[error("Cache configuration error: {0}")]
    Configuration(String),

    #[error("Invalid cache key: {0}")]
    InvalidKey(String),
}

/// Cache configuration — defined in seaglass-types, re-exported here.
pub use seaglass_types::cache_config::CacheConfig;

/// Cache entry metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheEntry {
    /// Hash of the input data
    pub input_hash: u64,
    /// Hash of the node configuration or content-addressed node behavior.
    pub config_hash: u64,
    /// Timestamp when cached
    pub timestamp: u64,
    /// Size in bytes
    pub size_bytes: u64,
    /// Output data hash
    pub output_hash: u64,
    /// Optional typed provenance for cache replay and operator diagnostics.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance: Option<TypedArtifactProvenance>,
}

// --- Backend adapter helpers ---

/// Backend adapter helper: select entries to evict (oldest-first LRU).
/// Returns keys to remove. Empty vec if under limit.
fn select_entries_for_eviction(
    metadata: &HashMap<String, CacheEntry>,
    max_size_bytes: u64,
) -> Vec<String> {
    debug_assert!(max_size_bytes > 0, "max cache size must be positive");
    let total_size_bytes = metadata.values().fold(0_u64, |total_bytes, entry| {
        total_bytes.saturating_add(entry.size_bytes)
    });

    if total_size_bytes <= max_size_bytes {
        return Vec::new();
    }

    let mut entries: Vec<_> = metadata.iter().collect();
    entries.sort_by_key(|(_, e)| e.timestamp);

    let mut current_size_bytes = total_size_bytes;
    let mut to_remove = Vec::with_capacity(entries.len());

    for (key, entry) in entries {
        if current_size_bytes <= max_size_bytes {
            break;
        }
        to_remove.push(key.clone());
        current_size_bytes = current_size_bytes.saturating_sub(entry.size_bytes);
    }

    to_remove
}

// --- Native backend path safety ---

fn is_safe_cache_key(key: &str) -> bool {
    !key.is_empty()
        && !key.contains('/')
        && !key.contains('\\')
        && key != "."
        && key != ".."
        && !Path::new(key).is_absolute()
}

fn cache_artifact_path(cache_dir: &Path, key: &str) -> Result<PathBuf, CacheError> {
    if !is_safe_cache_key(key) {
        return Err(CacheError::InvalidKey(key.to_string()));
    }

    Ok(cache_dir.join(format!("{key}.parquet")))
}

fn stored_entry_facts<'a>(key: &'a str, entry: &CacheEntry) -> StoredCacheEntryFacts<'a> {
    StoredCacheEntryFacts {
        key,
        timestamp_secs: entry.timestamp,
        size_bytes: entry.size_bytes,
    }
}

fn cache_entry_from_facts(facts: CacheEntryFacts) -> CacheEntry {
    CacheEntry {
        input_hash: facts.input_hash,
        config_hash: facts.config_hash,
        timestamp: facts.timestamp_secs,
        size_bytes: facts.size_bytes,
        output_hash: facts.output_hash,
        provenance: facts.provenance,
    }
}

fn cache_stats_from_facts(facts: CacheStatsFacts) -> CacheStats {
    CacheStats {
        entry_count: facts.entry_count,
        total_size_mb: facts.total_size_bytes as f64 / BYTES_PER_MEBIBYTE,
        expired_count: facts.expired_count,
        cache_hits: facts.cache_hits,
        cache_misses: facts.cache_misses,
    }
}

// --- Imperative shell: cache I/O functions ---

/// Imperative shell: read a Parquet file from disk.
fn read_parquet_file(path: &std::path::Path, compress: bool) -> Result<DataFrame, CacheError> {
    let file = fs::File::open(path)
        .map_err(|e| CacheError::MetadataRead(format!("Failed to open cache file: {e}")))?;

    let dataframe = if compress {
        ParquetReader::new(file).finish()
    } else {
        ParquetReader::new(file).set_rechunk(false).finish()
    }?;

    Ok(dataframe)
}

/// Imperative shell: atomically replace a cache file through a sibling temp file.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "atomic cache writes must validate each filesystem transition before publishing"
    )
)]
fn atomic_cache_file(
    path: &Path,
    write: impl FnOnce(&mut fs::File) -> Result<(), CacheError>,
) -> Result<(), CacheError> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| {
            CacheError::MetadataWrite("cache write target has no file name".to_string())
        })?;
    let sequence = CACHE_TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp_path = parent.join(format!(
        ".{file_name}.{}.{sequence}.tmp",
        std::process::id()
    ));

    if temp_path.exists() {
        fs::remove_file(&temp_path).map_err(|error| CacheError::DataWrite(error.to_string()))?;
    }

    let mut temp_file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp_path)
        .map_err(|error| CacheError::FileCreation(error.to_string()))?;
    let write_result = write(&mut temp_file).and_then(|()| {
        temp_file
            .sync_all()
            .map_err(|error| CacheError::DataWrite(error.to_string()))
    });
    drop(temp_file);

    if let Err(error) = write_result {
        if temp_path.exists() {
            fs::remove_file(&temp_path)
                .map_err(|remove_error| CacheError::DataWrite(remove_error.to_string()))?;
        }
        return Err(error);
    }

    fs::rename(&temp_path, path).map_err(|error| CacheError::DataWrite(error.to_string()))?;
    if let Some(parent) = path.parent() {
        let parent_file =
            fs::File::open(parent).map_err(|error| CacheError::DataWrite(error.to_string()))?;
        parent_file
            .sync_all()
            .map_err(|error| CacheError::DataWrite(error.to_string()))?;
    }
    Ok(())
}

/// Imperative shell: write a DataFrame to a Parquet file.
fn write_parquet_file(
    path: &std::path::Path,
    data: &DataFrame,
    compress: bool,
) -> Result<u64, CacheError> {
    let mut size_bytes = 0_u64;
    atomic_cache_file(path, |file| {
        let writer = if compress {
            ParquetWriter::new(file).with_compression(ParquetCompression::Snappy)
        } else {
            // Polars 0.53 defaults to Zstd which requires the zstd C library.
            // Use Uncompressed explicitly since compress=false was requested.
            ParquetWriter::new(file).with_compression(ParquetCompression::Uncompressed)
        };

        size_bytes = writer
            .finish(&mut data.clone())
            .map_err(|e| CacheError::DataWrite(e.to_string()))?;
        Ok(())
    })?;

    Ok(size_bytes)
}

/// Imperative shell: persist metadata to disk as JSON.
fn persist_metadata(
    metadata: &HashMap<String, CacheEntry>,
    path: &std::path::Path,
) -> Result<(), CacheError> {
    let content = serde_json::to_string_pretty(metadata)?;
    atomic_cache_file(path, |file| {
        use std::io::Write;
        file.write_all(content.as_bytes())
            .map_err(|e| CacheError::MetadataWrite(e.to_string()))
    })?;
    Ok(())
}

/// Imperative shell: load metadata from disk.
fn load_metadata(path: &std::path::Path) -> Result<HashMap<String, CacheEntry>, CacheError> {
    if !path.exists() {
        // Pre-allocate for typical cache entry count (10-50 entries)
        return Ok(HashMap::with_capacity(DEFAULT_METADATA_CAPACITY_COUNT));
    }

    let content = fs::read_to_string(path).map_err(|e| {
        CacheError::MetadataRead(format!(
            "{}: failed to read cache metadata: {e}",
            path.display()
        ))
    })?;
    serde_json::from_str(&content).map_err(|e| {
        CacheError::MetadataRead(format!(
            "{}: failed to parse cache metadata JSON: {e}",
            path.display()
        ))
    })
}

/// Imperative shell: remove a cache file from disk.
fn remove_cache_file(cache_dir: &std::path::Path, key: &str) -> Result<(), CacheError> {
    let cache_path = cache_artifact_path(cache_dir, key)?;
    if cache_path.exists() {
        fs::remove_file(cache_path).map_err(|e| CacheError::FileRemoval(e.to_string()))?;
    }
    Ok(())
}

/// Functional core: convert a `SystemTime` to seconds since UNIX epoch.
fn timestamp_secs(now: SystemTime) -> Result<u64, CacheError> {
    now.duration_since(UNIX_EPOCH)
        .map_err(|e| CacheError::Configuration(format!("System time error: {e}")))
        .map(|d| d.as_secs())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(tigerstyle::ambient_clock, reason = "native cache wall-clock read")
)]
fn current_timestamp() -> Result<u64, CacheError> {
    timestamp_secs(SystemTime::now())
}

// --- Orchestrator: PipelineCache ---

/// Pipeline cache manager.
/// Orchestrator: coordinates pure state decisions with I/O operations.
pub struct PipelineCache {
    pub(crate) config: CacheConfig,
    pub(crate) metadata: HashMap<String, CacheEntry>,
    metadata_path: PathBuf,
    cache_hits: usize,
    cache_misses: usize,
}

impl PipelineCache {
    /// Create a new cache manager
    pub fn new(config: CacheConfig) -> Result<Self, CacheError> {
        fs::create_dir_all(&config.cache_dir)?;

        let metadata_path = config.cache_dir.join("cache_metadata.json");
        let metadata = load_metadata(&metadata_path)?;

        Ok(Self {
            config,
            metadata,
            metadata_path,
            cache_hits: 0,
            cache_misses: 0,
        })
    }

    /// Get cache key for a node.
    fn get_cache_key(node_id: &str, input_hash: u64, config_hash: u64) -> CacheKey {
        cache_key_from_parts(CacheKeyParts {
            node_id,
            input_hash,
            config_hash,
        })
    }

    /// Check if a cached result exists and is valid.
    /// Orchestrator: uses pure lookup decision, then performs I/O only on hit.
    pub fn get(
        &mut self,
        node_id: &str,
        input_hash: u64,
        config_hash: u64,
    ) -> Result<Option<DataFrame>, CacheError> {
        Ok(self
            .get_with_provenance(node_id, input_hash, config_hash)?
            .map(|cached| cached.0))
    }

    /// Retrieve from cache with typed provenance metadata when available.
    fn get_with_provenance(
        &mut self,
        node_id: &str,
        input_hash: u64,
        config_hash: u64,
    ) -> Result<Option<CachedDataFrame>, CacheError> {
        self.get_with_provenance_at(node_id, input_hash, config_hash, current_timestamp()?)
    }

    /// Retrieve from cache with a caller-supplied timestamp for deterministic replay/tests.
    fn get_with_provenance_at(
        &mut self,
        node_id: &str,
        input_hash: u64,
        config_hash: u64,
        now_secs: u64,
    ) -> Result<Option<CachedDataFrame>, CacheError> {
        let key = Self::get_cache_key(node_id, input_hash, config_hash);
        let expiry = CacheExpiryFacts {
            now_secs,
            expiration_secs: self.config.expiration_seconds,
        };
        let stored_entry = self
            .metadata
            .get(key.as_str())
            .map(|entry| stored_entry_facts(key.as_str(), entry));

        match lookup_cache_entry_fact(&key, stored_entry, expiry) {
            CacheLookupDecision::Hit(cache_key) => {
                let cache_key = cache_key.as_str();
                let provenance = self
                    .metadata
                    .get(cache_key)
                    .and_then(|entry| entry.provenance.clone());
                let cache_path = cache_artifact_path(&self.config.cache_dir, cache_key)?;
                if cache_path.exists() {
                    let data = read_parquet_file(&cache_path, self.config.compress)?;
                    self.cache_hits = self.cache_hits.saturating_add(1);
                    return Ok(Some((data, provenance)));
                }
                // File missing despite metadata entry — treat as miss
                self.cache_misses = self.cache_misses.saturating_add(1);
                Ok(None)
            }
            CacheLookupDecision::Miss(_) => {
                self.cache_misses = self.cache_misses.saturating_add(1);
                Ok(None)
            }
        }
    }

    /// Store a result in the cache.
    /// Orchestrator: writes data to disk, creates pure entry, updates state.
    pub fn put(
        &mut self,
        node_id: &str,
        input_hash: u64,
        config_hash: u64,
        output_hash: u64,
        data: &DataFrame,
    ) -> Result<(), CacheError> {
        self.put_with_provenance(node_id, input_hash, config_hash, output_hash, data, None)
    }

    /// Store a result in the cache with typed provenance metadata.
    pub fn put_with_provenance(
        &mut self,
        node_id: &str,
        input_hash: u64,
        config_hash: u64,
        output_hash: u64,
        data: &DataFrame,
        provenance: Option<TypedArtifactProvenance>,
    ) -> Result<(), CacheError> {
        self.put_with_provenance_at(
            node_id,
            input_hash,
            config_hash,
            output_hash,
            data,
            provenance,
            current_timestamp()?,
        )
    }

    /// Store a result in the cache with a caller-supplied timestamp for deterministic replay/tests.
    pub fn put_with_provenance_at(
        &mut self,
        node_id: &str,
        input_hash: u64,
        config_hash: u64,
        output_hash: u64,
        data: &DataFrame,
        provenance: Option<TypedArtifactProvenance>,
        timestamp_secs: u64,
    ) -> Result<(), CacheError> {
        let key = Self::get_cache_key(node_id, input_hash, config_hash);
        let cache_path = cache_artifact_path(&self.config.cache_dir, key.as_str())?;

        let size_bytes = write_parquet_file(&cache_path, data, self.config.compress)?;

        let write_facts = cache_write_facts(CacheFactsWriteRequest {
            node_id,
            input_hash,
            config_hash,
            output_hash,
            timestamp_secs,
            size_bytes,
            provenance,
        });
        debug_assert_eq!(
            write_facts.key.as_str(),
            key.as_str(),
            "cache write facts must preserve pre-write key"
        );
        let entry = cache_entry_from_facts(write_facts.entry);

        self.metadata.insert(write_facts.key.into_string(), entry);
        persist_metadata(&self.metadata, &self.metadata_path)?;

        // Check cache size and clean if necessary
        self.cleanup_if_needed()?;

        Ok(())
    }

    /// Save metadata to disk
    fn save_metadata(&self) -> Result<(), CacheError> {
        persist_metadata(&self.metadata, &self.metadata_path)
    }

    /// Clean up old or oversized cache entries.
    /// Orchestrator: uses pure eviction policy, then performs I/O to remove files.
    fn cleanup_if_needed(&mut self) -> Result<(), CacheError> {
        let max_size_bytes = self
            .config
            .max_size_mb
            .saturating_mul(BYTES_PER_MEBIBYTE_U64);
        let to_remove = select_entries_for_eviction(&self.metadata, max_size_bytes);

        for key in to_remove {
            self.remove_entry(&key)?;
        }

        Ok(())
    }

    /// Remove a cache entry (metadata + file).
    fn remove_entry(&mut self, key: &str) -> Result<(), CacheError> {
        self.metadata.remove(key);
        remove_cache_file(&self.config.cache_dir, key)
    }

    /// Clear all cache entries
    pub fn clear(&mut self) -> Result<(), CacheError> {
        for key in self.metadata.keys().cloned().collect::<Vec<_>>() {
            self.remove_entry(&key)?;
        }

        self.metadata.clear();
        self.save_metadata()?;

        Ok(())
    }

    /// Get cache statistics.
    /// Orchestrator: gets timestamp via I/O, delegates computation to pure function.
    pub fn stats(&self) -> Result<CacheStats, CacheError> {
        self.stats_at(current_timestamp()?)
    }

    /// Get cache statistics with a caller-supplied timestamp for deterministic replay/tests.
    pub fn stats_at(&self, now_secs: u64) -> Result<CacheStats, CacheError> {
        let stats_facts = compute_cache_stats_facts(
            self.metadata
                .iter()
                .map(|(key, entry)| stored_entry_facts(key, entry)),
            CacheExpiryFacts {
                now_secs,
                expiration_secs: self.config.expiration_seconds,
            },
            CacheCounterFacts {
                cache_hits: self.cache_hits,
                cache_misses: self.cache_misses,
            },
        );
        Ok(cache_stats_from_facts(stats_facts))
    }
}

/// Cache statistics
#[derive(Debug, Clone)]
pub struct CacheStats {
    pub entry_count: usize,
    pub total_size_mb: f64,
    pub expired_count: usize,
    pub cache_hits: usize,
    pub cache_misses: usize,
}

type CachedDataFrame = (DataFrame, Option<TypedArtifactProvenance>);

/// Native disk adapter for the application-owned cache port.
pub struct NativeCacheAdapter {
    cache: PipelineCache,
}

impl NativeCacheAdapter {
    pub fn new(config: CacheConfig) -> Result<Self, CacheError> {
        PipelineCache::new(config).map(|cache| Self { cache })
    }
}

impl CachePort for NativeCacheAdapter {
    fn lookup(
        &mut self,
        request: &CacheLookupRequest,
    ) -> Result<CacheLookupOutcome, CachePortError> {
        if request.node_id.trim().is_empty() {
            return Err(CachePortError::InvalidRequest {
                reason: "cache lookup node id must not be empty".to_string(),
            });
        }

        let key =
            PipelineCache::get_cache_key(&request.node_id, request.input_hash, request.config_hash);
        let stored_entry = self.cache.metadata.get(key.as_str()).cloned();
        let Some(stored_entry) = stored_entry else {
            self.cache.cache_misses = self.cache.cache_misses.saturating_add(1);
            return Ok(CacheLookupOutcome::Miss {
                reason: CachePortMissReason::NotFound,
            });
        };
        if cache_entry_expired(
            stored_entry.timestamp,
            CacheExpiryFacts {
                now_secs: request.now_secs,
                expiration_secs: self.cache.config.expiration_seconds,
            },
        ) {
            self.cache.cache_misses = self.cache.cache_misses.saturating_add(1);
            return Ok(CacheLookupOutcome::Miss {
                reason: CachePortMissReason::Expired,
            });
        }

        let cache_path = cache_artifact_path(&self.cache.config.cache_dir, key.as_str())
            .map_err(native_adapter_error)?;
        if !cache_path.exists() {
            self.cache.cache_misses = self.cache.cache_misses.saturating_add(1);
            return Ok(CacheLookupOutcome::Corrupt {
                reason: format!("cache artifact '{}' is missing", key.as_str()),
            });
        }
        let data = match read_parquet_file(&cache_path, self.cache.config.compress) {
            Ok(data) => data,
            Err(CacheError::Polars(error)) if is_malformed_parquet_error(&error) => {
                let metadata = fs::metadata(&cache_path).map_err(|io_error| {
                    CachePortError::AdapterFailure {
                        reason: format!("native cache payload metadata read failed: {io_error}"),
                    }
                })?;
                if !metadata.is_file() {
                    return Err(CachePortError::AdapterFailure {
                        reason: format!(
                            "native cache artifact '{}' is not a regular file",
                            key.as_str()
                        ),
                    });
                }
                self.cache.cache_misses = self.cache.cache_misses.saturating_add(1);
                return Ok(CacheLookupOutcome::Corrupt {
                    reason: format!(
                        "native cache artifact '{}' is malformed: {error}",
                        key.as_str()
                    ),
                });
            }
            Err(error) => {
                return Err(CachePortError::AdapterFailure {
                    reason: format!("native cache payload read failed: {error}"),
                });
            }
        };
        let table =
            crate::backend::polars::data_frame_to_runtime_table(&data).map_err(|error| {
                CachePortError::AdapterFailure {
                    reason: format!("native cache table conversion failed: {error}"),
                }
            })?;
        self.cache.cache_hits = self.cache.cache_hits.saturating_add(1);
        Ok(CacheLookupOutcome::Hit(Box::new(CacheArtifact {
            table,
            provenance: stored_entry.provenance,
        })))
    }

    fn write(
        &mut self,
        request: CachePortWriteRequest,
    ) -> Result<CacheWriteOutcome, CachePortError> {
        if request.node_id.trim().is_empty() {
            return Err(CachePortError::InvalidRequest {
                reason: "cache write node id must not be empty".to_string(),
            });
        }
        let data = crate::backend::polars::runtime_table_to_data_frame(request.artifact.table)
            .map_err(|error| CachePortError::AdapterFailure {
                reason: format!("native cache table conversion failed: {error}"),
            })?;
        self.cache
            .put_with_provenance_at(
                &request.node_id,
                request.input_hash,
                request.config_hash,
                request.output_hash,
                &data,
                request.artifact.provenance,
                request.now_secs,
            )
            .map_err(native_adapter_error)?;
        Ok(CacheWriteOutcome::Stored)
    }

    fn stats(&self, now_secs: u64) -> Result<Option<CachePortStats>, CachePortError> {
        let stats = self
            .cache
            .stats_at(now_secs)
            .map_err(native_adapter_error)?;
        let total_size_bytes = self
            .cache
            .metadata
            .values()
            .fold(0_u64, |total, entry| total.saturating_add(entry.size_bytes));
        Ok(Some(CachePortStats {
            entry_count: stats.entry_count,
            total_size_bytes,
            cache_hits: stats.cache_hits,
            cache_misses: stats.cache_misses,
        }))
    }

    fn clear(&mut self) -> Result<(), CachePortError> {
        self.cache.clear().map_err(native_adapter_error)
    }
}

/// Polars 0.55.2 erases its ParquetError variant when converting to PolarsError:
/// OutOfSpec becomes a ComputeError with this prefix. Exclude its conversions
/// from I/O and allocation failures; those are operational errors, not cache
/// corruption. Other Polars errors also remain operational errors.
fn is_malformed_parquet_error(error: &PolarsError) -> bool {
    match error {
        PolarsError::ComputeError(message) => message
            .as_ref()
            .strip_prefix("parquet: File out of specification: ")
            .is_some_and(|detail| {
                !detail.starts_with("underlying IO error:") && !detail.starts_with("OOM:")
            }),
        PolarsError::Context { error, .. } | PolarsError::ExprContext { error, .. } => {
            is_malformed_parquet_error(error)
        }
        _ => false,
    }
}

fn native_adapter_error(error: CacheError) -> CachePortError {
    CachePortError::AdapterFailure {
        reason: error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cache::facts::{cache_entry_expired, CacheExpiryFacts};
    use tempfile::TempDir;

    const CACHE_DIR_NAME: &str = "cache";
    const CACHE_METADATA_FILE_NAME: &str = "cache_metadata.json";
    const INVALID_METADATA_JSON: &str = "{not-json";
    const METADATA_PARSE_ERROR_TEXT: &str = "failed to parse cache metadata JSON";
    const NODE_ID: &str = "node";
    const PATH_LIKE_NODE_ID: &str = "../nested/../../outside";
    const UNSAFE_METADATA_KEY: &str = "../outside";
    const OUTSIDE_PARQUET_FILE: &str = "outside.parquet";
    const SENTINEL_BYTES: &[u8] = b"sentinel";
    const PREVIOUS_FILE_CONTENT: &str = "previous";
    const PARTIAL_FILE_CONTENT: &[u8] = b"partial";
    const SIMULATED_FAILURE_TEXT: &str = "simulated failure";
    const TEMP_FILE_SUFFIX: &str = ".tmp";
    const INPUT_HASH: u64 = 1;
    const CONFIG_HASH: u64 = 2;
    const OUTPUT_HASH: u64 = 3;
    const WRITE_TIMESTAMP_SECS: u64 = 10;
    const HIT_NOW_SECS: u64 = 12;
    const EXPIRED_NOW_SECS: u64 = 20;
    const CACHE_EXPIRATION_SECS: u64 = 5;
    const AMBIENT_CACHE_EXPIRATION_SECS: u64 = 60;
    const CACHE_MAX_SIZE_MB: u64 = 10;
    const FUTURE_ENTRY_TIMESTAMP_SECS: u64 = 200;
    const BEFORE_ENTRY_NOW_SECS: u64 = 100;
    const SHORT_EXPIRATION_SECS: u64 = 30;
    const PATH_INPUT_HASH: u64 = 10;
    const PATH_CONFIG_HASH: u64 = 20;
    const EXPECTED_PATH_KEY: &str = "_nested_.._.._outside_10_20";
    const TYPED_ROW_COUNT: usize = 1;
    const TYPED_DAY: i32 = 19_000;
    const TYPED_COUNT: i32 = 7;

    #[test]
    fn future_timestamp_is_not_expired() {
        assert!(!cache_entry_expired(
            FUTURE_ENTRY_TIMESTAMP_SECS,
            CacheExpiryFacts {
                now_secs: BEFORE_ENTRY_NOW_SECS,
                expiration_secs: SHORT_EXPIRATION_SECS,
            }
        ));
    }

    #[test]
    fn missing_metadata_file_returns_empty_map() {
        let tmp = TempDir::new().unwrap();
        let path = tmp.path().join(CACHE_METADATA_FILE_NAME);

        let metadata = load_metadata(&path).expect("missing metadata should be allowed");
        assert_eq!(metadata.len(), 0);
    }

    #[test]
    fn invalid_metadata_returns_structured_error() {
        let tmp = TempDir::new().unwrap();
        let path = tmp.path().join(CACHE_METADATA_FILE_NAME);
        fs::write(&path, INVALID_METADATA_JSON).unwrap();

        let error = load_metadata(&path).expect_err("invalid metadata should fail closed");
        let message = error.to_string();
        assert!(message.contains(METADATA_PARSE_ERROR_TEXT));
        assert!(message.contains(&path.display().to_string()));
    }

    #[test]
    fn cache_lookup_and_stats_accept_explicit_clock() {
        let tmp = TempDir::new().unwrap();
        let config = test_cache_config(&tmp, CACHE_EXPIRATION_SECS);
        let mut cache = PipelineCache::new(config).expect("cache should initialize");
        let data = df!("value" => [1_i64]).expect("dataframe should build");

        cache
            .put_with_provenance_at(
                NODE_ID,
                INPUT_HASH,
                CONFIG_HASH,
                OUTPUT_HASH,
                &data,
                None,
                WRITE_TIMESTAMP_SECS,
            )
            .expect("explicit timestamp cache write should succeed");

        let hit = cache
            .get_with_provenance_at(NODE_ID, INPUT_HASH, CONFIG_HASH, HIT_NOW_SECS)
            .expect("explicit timestamp cache lookup should succeed");
        assert!(hit.is_some());

        let miss = cache
            .get_with_provenance_at(NODE_ID, INPUT_HASH, CONFIG_HASH, EXPIRED_NOW_SECS)
            .expect("expired explicit timestamp cache lookup should not fail");
        assert!(miss.is_none());

        let stats = cache
            .stats_at(EXPIRED_NOW_SECS)
            .expect("explicit timestamp cache stats should succeed");
        assert_eq!(stats.entry_count, 1);
        assert_eq!(stats.expired_count, 1);
        assert_eq!(stats.cache_hits, 1);
        assert_eq!(stats.cache_misses, 1);
    }

    #[test]
    fn ambient_cache_wrappers_record_storage_metadata_without_replay_provenance() {
        let tmp = TempDir::new().unwrap();
        let config = test_cache_config(&tmp, AMBIENT_CACHE_EXPIRATION_SECS);
        let mut cache = PipelineCache::new(config).expect("cache should initialize");
        let data = df!("value" => [1_i64]).expect("dataframe should build");

        cache
            .put(NODE_ID, INPUT_HASH, CONFIG_HASH, OUTPUT_HASH, &data)
            .expect("ambient storage wrapper should write cache entry");

        let entry = cache
            .metadata
            .values()
            .next()
            .expect("cache metadata should contain the written entry");
        assert!(entry.timestamp > 0);
        assert!(
            entry.provenance.is_none(),
            "ambient storage wrappers must not synthesize replay/audit provenance"
        );

        let hit = cache
            .get_with_provenance_at(NODE_ID, INPUT_HASH, CONFIG_HASH, entry.timestamp)
            .expect("explicit lookup at stored maintenance timestamp should succeed");
        assert!(hit.is_some());
        assert!(
            hit.expect("cache hit should carry data").1.is_none(),
            "storage metadata timestamp must not appear as typed replay provenance"
        );
    }

    #[test]
    fn cache_key_sanitizes_path_like_node_ids() {
        let key =
            PipelineCache::get_cache_key(PATH_LIKE_NODE_ID, PATH_INPUT_HASH, PATH_CONFIG_HASH);

        assert_eq!(key.as_str(), EXPECTED_PATH_KEY);
        assert!(is_safe_cache_key(key.as_str()));
    }

    #[test]
    fn cache_artifact_path_rejects_unsafe_metadata_keys() {
        let tmp = TempDir::new().unwrap();
        let outside = tmp.path().parent().unwrap().join(OUTSIDE_PARQUET_FILE);
        fs::write(&outside, SENTINEL_BYTES).unwrap();

        let result = remove_cache_file(tmp.path(), UNSAFE_METADATA_KEY);

        assert!(matches!(result, Err(CacheError::InvalidKey(_))));
        assert!(outside.exists());
        fs::remove_file(outside).unwrap();
    }

    #[test]
    fn failed_atomic_cache_write_preserves_existing_file_and_removes_temp() {
        use std::io::Write;

        let tmp = TempDir::new().unwrap();
        let path = tmp.path().join(CACHE_METADATA_FILE_NAME);
        fs::write(&path, PREVIOUS_FILE_CONTENT).unwrap();

        let result = atomic_cache_file(&path, |file| {
            file.write_all(PARTIAL_FILE_CONTENT)
                .map_err(|error| CacheError::DataWrite(error.to_string()))?;
            Err(CacheError::DataWrite(SIMULATED_FAILURE_TEXT.to_string()))
        });

        assert!(matches!(result, Err(CacheError::DataWrite(_))));
        assert_eq!(fs::read_to_string(&path).unwrap(), PREVIOUS_FILE_CONTENT);
        let temp_count = fs::read_dir(tmp.path())
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .ends_with(TEMP_FILE_SUFFIX)
            })
            .count();
        assert_eq!(temp_count, 0);
    }

    #[test]
    fn native_adapter_roundtrip_preserves_frame_dtypes() {
        let tmp = TempDir::new().unwrap();
        let mut adapter = NativeCacheAdapter::new(test_cache_config(&tmp, CACHE_EXPIRATION_SECS))
            .expect("native cache adapter should initialize");
        let day = Series::new("day".into(), [TYPED_DAY])
            .cast(&DataType::Date)
            .expect("day column casts to Date");
        let data = DataFrame::new(
            TYPED_ROW_COUNT,
            vec![
                day.into(),
                Series::new("count".into(), [TYPED_COUNT]).into(),
            ],
        )
        .expect("typed dataframe should build");
        let table = crate::backend::polars::data_frame_to_runtime_table(&data)
            .expect("typed dataframe should wrap as runtime table");

        adapter
            .write(CachePortWriteRequest {
                node_id: NODE_ID.to_string(),
                input_hash: INPUT_HASH,
                config_hash: CONFIG_HASH,
                output_hash: OUTPUT_HASH,
                now_secs: WRITE_TIMESTAMP_SECS,
                artifact: CacheArtifact {
                    table,
                    provenance: None,
                },
            })
            .expect("typed cache write should succeed");
        let outcome = adapter
            .lookup(&CacheLookupRequest {
                node_id: NODE_ID.to_string(),
                input_hash: INPUT_HASH,
                config_hash: CONFIG_HASH,
                now_secs: HIT_NOW_SECS,
            })
            .expect("typed cache lookup should succeed");
        let artifact = match outcome {
            CacheLookupOutcome::Hit(artifact) => artifact,
            other => panic!("expected cache hit, got {other:?}"),
        };
        let cached = crate::backend::polars::runtime_table_to_data_frame(artifact.table)
            .expect("cached table should unwrap to its frame");

        assert_eq!(cached.dtypes(), data.dtypes());
        assert!(cached.equals_missing(&data));
    }

    #[test]
    fn native_adapter_preserves_payload_read_io_failures() {
        let tmp = TempDir::new().expect("cache tempdir");
        let mut adapter = NativeCacheAdapter::new(test_cache_config(&tmp, CACHE_EXPIRATION_SECS))
            .expect("native cache adapter should initialize");
        let data = df!("value" => [1_i64]).expect("test dataframe");
        adapter
            .cache
            .put_with_provenance_at(
                NODE_ID,
                INPUT_HASH,
                CONFIG_HASH,
                OUTPUT_HASH,
                &data,
                None,
                WRITE_TIMESTAMP_SECS,
            )
            .expect("cache write");
        let key = PipelineCache::get_cache_key(NODE_ID, INPUT_HASH, CONFIG_HASH);
        let artifact = cache_artifact_path(&adapter.cache.config.cache_dir, key.as_str())
            .expect("safe artifact path");
        fs::remove_file(&artifact).expect("remove artifact");
        fs::create_dir(&artifact).expect("replace artifact with unreadable directory");

        let result = adapter.lookup(&CacheLookupRequest {
            node_id: NODE_ID.to_string(),
            input_hash: INPUT_HASH,
            config_hash: CONFIG_HASH,
            now_secs: HIT_NOW_SECS,
        });
        assert!(
            matches!(result, Err(CachePortError::AdapterFailure { .. })),
            "filesystem read failure must not be classified as corrupt: {result:?}"
        );
    }

    fn test_cache_config(tmp: &TempDir, expiration_seconds: u64) -> CacheConfig {
        CacheConfig {
            cache_dir: tmp.path().join(CACHE_DIR_NAME),
            max_size_mb: CACHE_MAX_SIZE_MB,
            expiration_seconds,
            compress: true,
        }
    }
}
