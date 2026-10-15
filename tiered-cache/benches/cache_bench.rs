#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_clock,
        tigerstyle::non_trait_imports,
        tigerstyle::underscore_in_module_filename,
        reason = "criterion bench target keeps macro imports, target naming, and wall-clock instants for benchmark evidence"
    )
)]

//! Criterion benchmarks for tiered-cache operations.
//!
//! Measures insert throughput, lookup hit/miss latency, and eviction cost.
//! All in-memory with deterministic data.

use criterion::{criterion_group, criterion_main, Criterion};
use tiered_cache::item::CachePriority;
use tiered_cache::store::{PutOptions, TieredCache};
use web_time::Instant;

const BENCH_CACHE_SIZE_MB: u32 = 100;
const BENCH_ENTRY_COUNT: u32 = 100;
const BENCH_INSERT_COUNT: u32 = 1_000;
const BENCH_MISS_START: u32 = 1_000;
const BENCH_MISS_END: u32 = 1_100;
const BENCH_EVICTION_CACHE_SIZE_MB: u32 = 1;
const BENCH_EVICTION_FILL_COUNT: u32 = 100;
const BENCH_EVICTION_EXTRA_END: u32 = 150;
const BENCH_VALUE_SIZE_BYTES_USIZE: usize = 1_024;
const BENCH_VALUE_SIZE_BYTES: u64 = 1_024;
const BENCH_EVICTION_VALUE_BYTES_USIZE: usize = 10_240;
const BENCH_EVICTION_VALUE_BYTES: u64 = 10_240;
const BENCH_COMPUTE_TIME_MS: u64 = 10;
const BENCH_VALUE_FILL_BYTE: u8 = 42;

#[derive(Clone, Copy)]
struct BenchPutConfig {
    size_bytes: u64,
    computation_cost_ms: u64,
}

/// Create a cache entry value of the given size.
fn make_value(size_bytes: usize) -> Vec<u8> {
    vec![BENCH_VALUE_FILL_BYTE; size_bytes]
}

fn bench_put_options(config: BenchPutConfig) -> PutOptions {
    PutOptions {
        size_bytes: config.size_bytes,
        computation_cost_ms: config.computation_cost_ms,
        priority: CachePriority::Normal,
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_clock,
        reason = "criterion benches need benchmark-time instants for recency-aware cache behavior"
    )
)]
fn bench_now() -> Instant {
    Instant::now()
}

fn cache_insert_throughput(c: &mut Criterion) {
    c.bench_function("insert_1000_entries_1kb", |b| {
        b.iter(|| {
            let mut cache: TieredCache<Vec<u8>> = TieredCache::new(BENCH_CACHE_SIZE_MB);
            let now = bench_now();

            for i in 0..BENCH_INSERT_COUNT {
                let key = format!("key_{i}");
                let value = make_value(BENCH_VALUE_SIZE_BYTES_USIZE);
                let put_result = cache.put(
                    key,
                    value,
                    bench_put_options(BenchPutConfig {
                        size_bytes: BENCH_VALUE_SIZE_BYTES,
                        computation_cost_ms: BENCH_COMPUTE_TIME_MS,
                    }),
                    now,
                );
                assert!(
                    put_result.is_ok(),
                    "insert should succeed with 100MB budget"
                );
            }

            assert_eq!(cache.len(), BENCH_INSERT_COUNT);
        });
    });
}

fn cache_lookup_hit(c: &mut Criterion) {
    // Pre-populate cache, then measure hit latency.
    let mut cache: TieredCache<Vec<u8>> = TieredCache::new(BENCH_CACHE_SIZE_MB);
    let now = bench_now();

    for i in 0..BENCH_ENTRY_COUNT {
        let key = format!("key_{i}");
        let put_result = cache.put(
            key,
            make_value(BENCH_VALUE_SIZE_BYTES_USIZE),
            bench_put_options(BenchPutConfig {
                size_bytes: BENCH_VALUE_SIZE_BYTES,
                computation_cost_ms: BENCH_COMPUTE_TIME_MS,
            }),
            now,
        );
        assert!(
            put_result.is_ok(),
            "pre-populate hit benchmark should succeed"
        );
    }

    assert!(
        !cache.is_empty(),
        "lookup-hit benchmark should pre-populate the cache"
    );
    assert_eq!(cache.len(), BENCH_ENTRY_COUNT);

    c.bench_function("lookup_hit_100_entries", |b| {
        b.iter(|| {
            let now = bench_now();
            for i in 0..BENCH_ENTRY_COUNT {
                let key = format!("key_{i}");
                let result = cache.get(&key, None, now);
                assert!(result.is_some(), "all keys should hit");
            }
        });
    });
}

fn cache_lookup_miss(c: &mut Criterion) {
    let mut cache: TieredCache<Vec<u8>> = TieredCache::new(BENCH_CACHE_SIZE_MB);
    let now = bench_now();

    // Populate with keys 0..99.
    for i in 0..BENCH_ENTRY_COUNT {
        let put_result = cache.put(
            format!("key_{i}"),
            make_value(BENCH_VALUE_SIZE_BYTES_USIZE),
            bench_put_options(BenchPutConfig {
                size_bytes: BENCH_VALUE_SIZE_BYTES,
                computation_cost_ms: BENCH_COMPUTE_TIME_MS,
            }),
            now,
        );
        assert!(
            put_result.is_ok(),
            "pre-populate miss benchmark should succeed"
        );
    }

    assert!(
        !cache.is_empty(),
        "lookup-miss benchmark should pre-populate the cache"
    );
    assert_eq!(cache.len(), BENCH_ENTRY_COUNT);

    c.bench_function("lookup_miss_100_queries", |b| {
        b.iter(|| {
            let now = bench_now();
            for i in BENCH_MISS_START..BENCH_MISS_END {
                let key = format!("missing_{i}");
                let result = cache.get(&key, None, now);
                assert!(result.is_none(), "should miss for unknown keys");
            }
        });
    });
}

fn cache_eviction_at_capacity(c: &mut Criterion) {
    c.bench_function("eviction_fill_100_insert_50_more", |b| {
        b.iter(|| {
            // 1 MB cache, 10KB entries → ~100 entries fill it.
            let mut cache: TieredCache<Vec<u8>> = TieredCache::new(BENCH_EVICTION_CACHE_SIZE_MB);
            let now = bench_now();

            // Fill to capacity.
            for i in 0..BENCH_EVICTION_FILL_COUNT {
                let put_result = cache.put(
                    format!("key_{i}"),
                    make_value(BENCH_EVICTION_VALUE_BYTES_USIZE),
                    bench_put_options(BenchPutConfig {
                        size_bytes: BENCH_EVICTION_VALUE_BYTES,
                        computation_cost_ms: BENCH_COMPUTE_TIME_MS,
                    }),
                    now,
                );
                assert!(
                    put_result.is_ok(),
                    "fill phase should stay within the eviction budget"
                );
            }

            // Insert 50 more, triggering evictions.
            for i in BENCH_EVICTION_FILL_COUNT..BENCH_EVICTION_EXTRA_END {
                let put_result = cache.put(
                    format!("key_{i}"),
                    make_value(BENCH_EVICTION_VALUE_BYTES_USIZE),
                    bench_put_options(BenchPutConfig {
                        size_bytes: BENCH_EVICTION_VALUE_BYTES,
                        computation_cost_ms: BENCH_COMPUTE_TIME_MS,
                    }),
                    now,
                );
                assert!(
                    put_result.is_ok(),
                    "eviction phase should free enough space"
                );
            }

            // Cache should have evicted enough to stay within budget.
            assert!(
                cache.current_size_bytes() <= cache.max_size_bytes(),
                "cache must stay within budget"
            );
        });
    });
}

criterion_group!(
    benches,
    cache_insert_throughput,
    cache_lookup_hit,
    cache_lookup_miss,
    cache_eviction_at_capacity,
);
criterion_main!(benches);
