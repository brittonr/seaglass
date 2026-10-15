#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Stress test: fill native cache to configured limit, verify eviction.
//!
//! Writes many entries to a 10MB cache and verifies:
//! - Disk usage stays within bounds after eviction
//! - Cache remains functional after hitting capacity
//! - No panics or corruption under load

use polars::prelude::*;
use seaglass_pipeline::cache::{CacheConfig, PipelineCache};
use tempfile::TempDir;

const RANDOM_SEED_FALLBACK: u64 = 1;
const ROW_COUNT_STRESS: u32 = 1000;
const ROW_COUNT_FINAL_WRITE: u32 = 100;
const ENTRY_COUNT: u32 = 200;
const CACHE_LIMIT_MB: u64 = 10;
const CACHE_EXPIRATION_SECONDS: u64 = 86_400;
const DISABLE_COMPRESSION: bool = false;
const CACHE_PUT_VERSION: u64 = 0;
const CACHE_PUT_CHUNK: u64 = 0;
const CACHE_GET_VERSION: u64 = 0;
const BYTES_PER_MEGABYTE: u64 = 1024 * 1024;
const DISK_TOLERANCE_BYTES: u64 = 500_000;
const FINAL_ENTRY_SEED: u64 = 999;
const MAX_REPORTED_CACHE_SIZE_MB: f64 = 11.0;
const COLUMN_ID: &str = "id";
const COLUMN_TEXT: &str = "text";
const NODE_PREFIX: &str = "stress_node_";
const FINAL_NODE_ID: &str = "final_node";
const TEXT_TEMPLATE: &str = "data_{seed}_{row}_padding_to_increase_size";
const DATAFRAME_HEIGHT_CONTEXT: &str = "stress cache DataFrame row count should fit usize";
const CACHE_PUT_CONTEXT: &str = "cache write during stress loop should succeed";
const FINAL_CACHE_PUT_CONTEXT: &str = "cache should accept new entries after eviction";
const FINAL_CACHE_GET_CONTEXT: &str = "cache get should not error";
const TEMP_DIR_CONTEXT: &str = "temporary cache directory should build";
const CACHE_CREATE_CONTEXT: &str = "cache creation should succeed";
const DATAFRAME_CREATE_CONTEXT: &str = "stress cache DataFrame should build";
const READ_DIR_CONTEXT: &str = "cache directory should be readable";
const METADATA_CONTEXT: &str = "cache entry metadata should be readable";
const RETRIEVAL_CONTEXT: &str = "should be able to retrieve freshly inserted entry";
const ENTRY_COUNT_CONTEXT: &str = "cache should have entries after stress test";
const SIZE_CONTEXT: &str = "reported cache size should be near limit";

fn u64_to_usize(value: u64, context: &str) -> usize {
    match usize::try_from(value) {
        Ok(converted) => converted,
        Err(error) => {
            assert!(false, "{context}: {error}");
            0
        }
    }
}

fn data_frame_or_return(result: PolarsResult<DataFrame>, context: &str) -> Option<DataFrame> {
    match result {
        Ok(data_frame) => Some(data_frame),
        Err(error) => {
            assert!(false, "{context}: {error:?}");
            None
        }
    }
}

fn temp_dir_or_return(context: &str) -> Option<TempDir> {
    match TempDir::new() {
        Ok(temp_dir) => Some(temp_dir),
        Err(error) => {
            assert!(false, "{context}: {error}");
            None
        }
    }
}

fn cache_or_return(config: CacheConfig, context: &str) -> Option<PipelineCache> {
    match PipelineCache::new(config) {
        Ok(cache) => Some(cache),
        Err(error) => {
            assert!(false, "{context}: {error:?}");
            None
        }
    }
}

fn make_df(rows: u32, seed: u64) -> Option<DataFrame> {
    debug_assert!(rows > 0);

    let stable_seed = seed.max(RANDOM_SEED_FALLBACK);
    let values: Vec<i64> = (0..rows)
        .map(|row_index| {
            i64::from(row_index)
                .wrapping_mul(stable_seed as i64)
                .wrapping_add(stable_seed as i64)
        })
        .collect();
    let strings: Vec<String> = (0..rows)
        .map(|row_index| {
            TEXT_TEMPLATE
                .replace("{seed}", &stable_seed.to_string())
                .replace("{row}", &row_index.to_string())
        })
        .collect();
    let height = u64_to_usize(u64::from(rows), DATAFRAME_HEIGHT_CONTEXT);
    data_frame_or_return(
        DataFrame::new(
            height,
            vec![
                Column::new(COLUMN_ID.into(), &values),
                Column::new(COLUMN_TEXT.into(), &strings),
            ],
        ),
        DATAFRAME_CREATE_CONTEXT,
    )
}

fn cache_disk_size(dir: &std::path::Path) -> Option<u64> {
    let entries = match std::fs::read_dir(dir) {
        Ok(directory_entries) => directory_entries,
        Err(error) => {
            assert!(false, "{READ_DIR_CONTEXT}: {error}");
            return None;
        }
    };

    let mut total_bytes = 0_u64;
    for entry_result in entries {
        let Ok(entry) = entry_result else {
            continue;
        };
        let metadata = match entry.metadata() {
            Ok(metadata) => metadata,
            Err(error) => {
                assert!(false, "{METADATA_CONTEXT}: {error}");
                return None;
            }
        };
        total_bytes = total_bytes.saturating_add(metadata.len());
    }
    Some(total_bytes)
}

fn stress_cache_config(cache_dir: std::path::PathBuf) -> CacheConfig {
    CacheConfig {
        cache_dir,
        max_size_mb: CACHE_LIMIT_MB,
        expiration_seconds: CACHE_EXPIRATION_SECONDS,
        compress: DISABLE_COMPRESSION,
    }
}

fn seed_cache_entries(cache: &mut PipelineCache) -> bool {
    debug_assert!(ENTRY_COUNT > 0);
    debug_assert!(ROW_COUNT_STRESS > 0);

    for entry_index in 0..ENTRY_COUNT {
        let seed = u64::from(entry_index).saturating_add(RANDOM_SEED_FALLBACK);
        let Some(data_frame) = make_df(ROW_COUNT_STRESS, seed) else {
            return false;
        };
        let node_id = format!("{NODE_PREFIX}{entry_index}");
        let put_result = cache.put(
            &node_id,
            u64::from(entry_index),
            CACHE_PUT_VERSION,
            CACHE_PUT_CHUNK,
            &data_frame,
        );
        assert!(
            put_result.is_ok(),
            "{CACHE_PUT_CONTEXT}: {:?}",
            put_result.err()
        );
    }
    true
}

fn assert_cache_within_limit(temp_dir: &TempDir) -> bool {
    let Some(disk_bytes) = cache_disk_size(temp_dir.path()) else {
        return false;
    };
    let limit_bytes = CACHE_LIMIT_MB
        .saturating_mul(BYTES_PER_MEGABYTE)
        .saturating_add(DISK_TOLERANCE_BYTES);
    assert!(
        disk_bytes <= limit_bytes,
        "cache disk size {disk_bytes} bytes exceeds limit {limit_bytes} bytes after {ENTRY_COUNT} writes"
    );
    true
}

fn assert_final_entry_roundtrip(cache: &mut PipelineCache) -> bool {
    let Some(final_data_frame) = make_df(ROW_COUNT_FINAL_WRITE, FINAL_ENTRY_SEED) else {
        return false;
    };
    let final_put_result = cache.put(
        FINAL_NODE_ID,
        FINAL_ENTRY_SEED,
        CACHE_PUT_VERSION,
        CACHE_PUT_CHUNK,
        &final_data_frame,
    );
    assert!(
        final_put_result.is_ok(),
        "{FINAL_CACHE_PUT_CONTEXT}: {:?}",
        final_put_result.err()
    );

    let final_get_result = cache.get(FINAL_NODE_ID, FINAL_ENTRY_SEED, CACHE_GET_VERSION);
    assert!(
        final_get_result.is_ok(),
        "{FINAL_CACHE_GET_CONTEXT}: {:?}",
        final_get_result.err()
    );
    let retrieved_entry = final_get_result.ok().flatten();
    assert!(retrieved_entry.is_some(), "{RETRIEVAL_CONTEXT}");
    true
}

fn assert_cache_stats_valid(cache: &PipelineCache) {
    let Ok(stats) = cache.stats() else {
        assert!(false, "{ENTRY_COUNT_CONTEXT}");
        return;
    };
    assert!(stats.entry_count > 0, "{ENTRY_COUNT_CONTEXT}");
    assert!(
        stats.total_size_mb <= MAX_REPORTED_CACHE_SIZE_MB,
        "{SIZE_CONTEXT}: {:.2}MB",
        stats.total_size_mb
    );
}

#[test]
#[ignore = "reserved for opt-in property and stress coverage"]
fn stress_native_cache_eviction_at_capacity() {
    debug_assert!(CACHE_LIMIT_MB > 0);
    debug_assert!(ENTRY_COUNT > 0);

    let Some(temp_dir) = temp_dir_or_return(TEMP_DIR_CONTEXT) else {
        return;
    };
    let Some(mut cache) = cache_or_return(
        stress_cache_config(temp_dir.path().to_path_buf()),
        CACHE_CREATE_CONTEXT,
    ) else {
        return;
    };

    if !seed_cache_entries(&mut cache) {
        return;
    }
    if !assert_cache_within_limit(&temp_dir) {
        return;
    }
    if !assert_final_entry_roundtrip(&mut cache) {
        return;
    }

    assert_cache_stats_valid(&cache);
}
