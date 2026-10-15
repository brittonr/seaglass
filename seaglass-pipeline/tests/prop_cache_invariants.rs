#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Property tests for pipeline cache invariants.
//!
//! Tests the native PipelineCache to verify:
//! - Cache never exceeds configured max size
//! - Insert-then-lookup returns data
//! - Eviction preserves recently-accessed entries

use hegel::generators::*;
use hegel::TestCase;
use polars::prelude::*;
use seaglass_pipeline::cache::{CacheConfig, PipelineCache};
use std::path::Path;
use tempfile::TempDir;

const SMALL_CACHE_MB: u64 = 1;
const LARGE_CACHE_MB: u64 = 100;
const CACHE_EXPIRATION_SECONDS: u64 = 86_400;
const METADATA_TOLERANCE_BYTES: u64 = 100_000;
const BYTES_PER_MEGABYTE: u64 = 1_048_576;
const MIN_CACHE_SIZE_BYTES: u64 = SMALL_CACHE_MB.saturating_mul(BYTES_PER_MEGABYTE);
const MIN_OPERATION_COUNT: u32 = 5;
const MAX_OPERATION_COUNT: u32 = 30;
const MIN_ROW_COUNT: u32 = 1;
const SMALL_MAX_ROW_COUNT: u32 = 200;
const MEDIUM_MIN_ROW_COUNT: u32 = 10;
const MEDIUM_MAX_ROW_COUNT: u32 = 500;
const EVICTION_ENTRY_ROW_COUNT: u32 = 200;
const EXTRA_EVICTION_INSERTIONS: u32 = 5;
const RECENT_ENTRY_DIVISOR: u32 = 3;
const CACHE_GENERATION_ZERO: u64 = 0;
const TEST_NODE_ID: &str = "test_node";
const CACHE_COLUMN_VALUE: &str = "val";
const PARQUET_EXTENSION: &str = "parquet";

enum CacheLookup {
    Hit(DataFrame),
    Miss,
}

fn some_or_return<T>(value: Option<T>, context: &str) -> Option<T> {
    match value {
        Some(present) => Some(present),
        None => {
            assert!(false, "{context}");
            None
        }
    }
}

fn ok_or_return<T, E: std::fmt::Debug>(result: Result<T, E>, context: &str) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(error) => {
            assert!(false, "{context}: {error:?}");
            None
        }
    }
}

fn usize_from_u32(value: u32, context: &str) -> Option<usize> {
    match usize::try_from(value) {
        Ok(converted) => Some(converted),
        Err(error) => {
            assert!(false, "{context}: {error:?}");
            None
        }
    }
}

fn make_df(rows: u32, seed: u64) -> Option<DataFrame> {
    let values: Vec<u64> = (0..rows)
        .map(|row_index| u64::from(row_index).wrapping_mul(seed))
        .collect();
    let height = usize_from_u32(rows, "dataframe height should fit usize")?;
    ok_or_return(
        DataFrame::new(
            height,
            vec![Column::new(CACHE_COLUMN_VALUE.into(), &values)],
        ),
        "test dataframe creation should succeed",
    )
}

fn make_cache(temp_dir: &TempDir, max_size_mb: u64) -> Option<PipelineCache> {
    let config = CacheConfig {
        cache_dir: temp_dir.path().to_path_buf(),
        max_size_mb,
        expiration_seconds: CACHE_EXPIRATION_SECONDS,
        compress: false,
    };
    ok_or_return(PipelineCache::new(config), "cache creation should succeed")
}

fn cache_disk_size(directory: &Path) -> Option<u64> {
    debug_assert!(!PARQUET_EXTENSION.is_empty());
    debug_assert!(METADATA_TOLERANCE_BYTES > CACHE_GENERATION_ZERO);
    let entries = ok_or_return(
        std::fs::read_dir(directory),
        "cache directory should be readable",
    )?;
    let mut total_bytes = 0_u64;
    for entry_result in entries {
        let entry = ok_or_return(entry_result, "cache directory entry should be readable")?;
        let path = entry.path();
        let is_parquet_file = path
            .extension()
            .is_some_and(|extension| extension == PARQUET_EXTENSION);
        if !is_parquet_file {
            continue;
        }
        let metadata = ok_or_return(entry.metadata(), "cache entry metadata should be readable")?;
        total_bytes = total_bytes.saturating_add(metadata.len());
    }
    Some(total_bytes)
}

struct CachePutArgs<'a> {
    node_id: &'a str,
    input_hash: u64,
    config_hash: u64,
    execution_hash: u64,
    dataframe: &'a DataFrame,
    context: &'a str,
}

fn cache_put(cache: &mut PipelineCache, args: CachePutArgs<'_>) {
    let result = cache.put(
        args.node_id,
        args.input_hash,
        args.config_hash,
        args.execution_hash,
        args.dataframe,
    );
    assert!(
        result.is_ok(),
        "{}: {:?}",
        args.context,
        result.as_ref().err()
    );
}

#[derive(Clone, Copy)]
struct CacheLookupArgs<'a> {
    node_id: &'a str,
    input_hash: u64,
    config_hash: u64,
    context: &'a str,
}

fn cache_lookup(cache: &mut PipelineCache, args: CacheLookupArgs<'_>) -> Option<CacheLookup> {
    let maybe_dataframe = ok_or_return(
        cache.get(args.node_id, args.input_hash, args.config_hash),
        args.context,
    )?;
    Some(match maybe_dataframe {
        Some(dataframe) => CacheLookup::Hit(dataframe),
        None => CacheLookup::Miss,
    })
}

fn cache_hit(cache: &mut PipelineCache, args: CacheLookupArgs<'_>) -> bool {
    matches!(cache_lookup(cache, args), Some(CacheLookup::Hit(_)))
}

#[ignore = "reserved for opt-in property and stress coverage"]
#[hegel::test(test_cases = 50)]
fn cache_never_exceeds_max_size(tc: TestCase) {
    let Some(temp_dir) = ok_or_return(TempDir::new(), "temporary cache directory should build")
    else {
        return;
    };
    let Some(mut cache) = make_cache(&temp_dir, SMALL_CACHE_MB) else {
        return;
    };

    let operation_count = tc.draw(
        integers::<u32>()
            .min_value(MIN_OPERATION_COUNT)
            .max_value(MAX_OPERATION_COUNT),
    );

    for operation_index in 0..operation_count {
        let rows = tc.draw(
            integers::<u32>()
                .min_value(MEDIUM_MIN_ROW_COUNT)
                .max_value(MEDIUM_MAX_ROW_COUNT),
        );
        let Some(dataframe) = make_df(rows, u64::from(operation_index).saturating_add(1_u64))
        else {
            return;
        };
        let node_id = format!("node_{operation_index}");
        let hash = u64::from(operation_index);
        cache_put(
            &mut cache,
            CachePutArgs {
                node_id: &node_id,
                input_hash: hash,
                config_hash: hash,
                execution_hash: hash,
                dataframe: &dataframe,
                context: "cache insert during size invariant test should succeed",
            },
        );
    }

    let Some(disk_bytes) = cache_disk_size(temp_dir.path()) else {
        return;
    };
    let limit_bytes = MIN_CACHE_SIZE_BYTES.saturating_add(METADATA_TOLERANCE_BYTES);
    assert!(
        disk_bytes <= limit_bytes,
        "cache disk size {disk_bytes} exceeds limit {limit_bytes}"
    );
}

#[ignore = "reserved for opt-in property and stress coverage"]
#[hegel::test(test_cases = 50)]
fn insert_then_lookup_returns_data(tc: TestCase) {
    let Some(temp_dir) = ok_or_return(TempDir::new(), "temporary cache directory should build")
    else {
        return;
    };
    let Some(mut cache) = make_cache(&temp_dir, LARGE_CACHE_MB) else {
        return;
    };

    let rows = tc.draw(
        integers::<u32>()
            .min_value(MIN_ROW_COUNT)
            .max_value(SMALL_MAX_ROW_COUNT),
    );
    let input_hash = tc.draw(integers::<u64>().min_value(1).max_value(u64::MAX));
    let config_hash = tc.draw(integers::<u64>().min_value(1).max_value(u64::MAX));
    let Some(dataframe) = make_df(rows, input_hash) else {
        return;
    };

    cache_put(
        &mut cache,
        CachePutArgs {
            node_id: TEST_NODE_ID,
            input_hash,
            config_hash,
            execution_hash: CACHE_GENERATION_ZERO,
            dataframe: &dataframe,
            context: "cache insert should succeed",
        },
    );

    let Some(cache_lookup) = cache_lookup(
        &mut cache,
        CacheLookupArgs {
            node_id: TEST_NODE_ID,
            input_hash,
            config_hash,
            context: "cache lookup should not error",
        },
    ) else {
        return;
    };
    let Some(cached_dataframe) = some_or_return(
        match cache_lookup {
            CacheLookup::Hit(dataframe) => Some(dataframe),
            CacheLookup::Miss => None,
        },
        "lookup after insert should return data",
    ) else {
        return;
    };
    assert_eq!(cached_dataframe.height(), dataframe.height());
    assert_eq!(cached_dataframe.width(), dataframe.width());
}

#[ignore = "reserved for opt-in property and stress coverage"]
#[hegel::test(test_cases = 30)]
fn eviction_preserves_recent_entries(tc: TestCase) {
    let Some(temp_dir) = ok_or_return(TempDir::new(), "temporary cache directory should build")
    else {
        return;
    };
    let Some(mut cache) = make_cache(&temp_dir, SMALL_CACHE_MB) else {
        return;
    };

    let entry_count = tc.draw(
        integers::<u32>()
            .min_value(MEDIUM_MIN_ROW_COUNT)
            .max_value(MAX_OPERATION_COUNT),
    );
    for entry_index in 0..entry_count {
        let Some(dataframe) = make_df(
            EVICTION_ENTRY_ROW_COUNT,
            u64::from(entry_index).saturating_add(1_u64),
        ) else {
            return;
        };
        let node_id = format!("node_{entry_index}");
        cache_put(
            &mut cache,
            CachePutArgs {
                node_id: &node_id,
                input_hash: u64::from(entry_index),
                config_hash: CACHE_GENERATION_ZERO,
                execution_hash: CACHE_GENERATION_ZERO,
                dataframe: &dataframe,
                context: "initial eviction-seeding insert should succeed",
            },
        );
    }

    let recent_count = (entry_count / RECENT_ENTRY_DIVISOR).max(1);
    let recent_start = entry_count.saturating_sub(recent_count);
    for entry_index in recent_start..entry_count {
        let _ = cache_hit(
            &mut cache,
            CacheLookupArgs {
                node_id: &format!("node_{entry_index}"),
                input_hash: u64::from(entry_index),
                config_hash: CACHE_GENERATION_ZERO,
                context: "recent-entry cache lookup should not error",
            },
        );
    }

    let eviction_end = entry_count.saturating_add(EXTRA_EVICTION_INSERTIONS);
    for entry_index in entry_count..eviction_end {
        let Some(dataframe) = make_df(
            EVICTION_ENTRY_ROW_COUNT,
            u64::from(entry_index).saturating_add(1_u64),
        ) else {
            return;
        };
        let node_id = format!("node_{entry_index}");
        cache_put(
            &mut cache,
            CachePutArgs {
                node_id: &node_id,
                input_hash: u64::from(entry_index),
                config_hash: CACHE_GENERATION_ZERO,
                execution_hash: CACHE_GENERATION_ZERO,
                dataframe: &dataframe,
                context: "post-access eviction insert should succeed",
            },
        );
    }

    let mut recent_hits = 0_u32;
    for entry_index in recent_start..entry_count {
        if cache_hit(
            &mut cache,
            CacheLookupArgs {
                node_id: &format!("node_{entry_index}"),
                input_hash: u64::from(entry_index),
                config_hash: CACHE_GENERATION_ZERO,
                context: "recent-entry survival lookup should not error",
            },
        ) {
            recent_hits = recent_hits.saturating_add(1_u32);
        }
    }

    let mut oldest_hits = 0_u32;
    let oldest_end = recent_count.min(entry_count);
    for entry_index in 0..oldest_end {
        if cache_hit(
            &mut cache,
            CacheLookupArgs {
                node_id: &format!("node_{entry_index}"),
                input_hash: u64::from(entry_index),
                config_hash: CACHE_GENERATION_ZERO,
                context: "oldest-entry survival lookup should not error",
            },
        ) {
            oldest_hits = oldest_hits.saturating_add(1_u32);
        }
    }

    assert!(
        recent_hits >= oldest_hits,
        "recent entries ({recent_hits} hits) should survive at least as well as oldest ({oldest_hits} hits)"
    );
}
