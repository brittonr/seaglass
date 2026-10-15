#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::excessive_file_length,
        tigerstyle::non_trait_imports,
        tigerstyle::underscore_in_module_filename,
        reason = "property-test harness keeps macro imports and generated target naming for Hegel discoverability"
    )
)]

use hegel::generators::*;
use hegel::TestCase;
use std::collections::HashMap;
use tiered_cache::item::CachePriority;
use tiered_cache::store::{PutOptions, TieredCache, MAX_CACHE_ENTRIES};
use web_time::Instant;

const CACHE_SIZE_MB: u32 = 100;
const VALUE_FILL_BYTE: u8 = 42;
const DEFAULT_PUT_SIZE_BYTES: u64 = 8;
const DEFAULT_PUT_COST_MS: u64 = 10;
static FIXED_NOW_INSTANT: std::sync::LazyLock<Instant> = std::sync::LazyLock::new(Instant::now);

fn fixed_now() -> Instant {
    *FIXED_NOW_INSTANT
}

#[derive(Clone, Copy)]
struct DefaultPutCase {
    size_bytes: u64,
    computation_cost_ms: u64,
    priority: CachePriority,
}

fn default_put_options(case: DefaultPutCase) -> PutOptions {
    PutOptions {
        size_bytes: case.size_bytes,
        computation_cost_ms: case.computation_cost_ms,
        priority: case.priority,
    }
}

fn assert_ok<E: core::fmt::Debug>(result: Result<(), E>, context: &str) {
    assert!(result.is_ok(), "{context}: {result:?}");
}

// ── Generators ──────────────────────────────────────────────────────

fn key_gen() -> impl hegel::Generator<String> {
    // Short keys to increase collision rate and exercise overwrites
    text().min_size(1).max_size(8)
}

fn size_gen() -> impl hegel::Generator<u64> {
    integers::<u64>().min_value(1).max_value(1024)
}

fn cost_gen() -> impl hegel::Generator<u64> {
    integers::<u64>().min_value(0).max_value(5000)
}

fn priority_gen() -> impl hegel::Generator<CachePriority> {
    sampled_from(vec![
        CachePriority::Low,
        CachePriority::Normal,
        CachePriority::High,
        CachePriority::Critical,
    ])
}

// ── Stateful Test ───────────────────────────────────────────────────

/// Model: simple HashMap tracking what we've put in.
/// We check the real cache against this model after every operation.
struct CacheModel {
    cache: TieredCache<Vec<u8>>,
    model: HashMap<String, Vec<u8>>,
    total_puts: u64,
    total_gets: u64,
}

#[hegel::state_machine]
impl CacheModel {
    // Hegel rules receive owned `TestCase` values from the macro-generated harness.
    #[allow(clippy::needless_pass_by_value)]
    #[rule]
    fn put_entry(&mut self, tc: TestCase) {
        let key = tc.draw(key_gen());
        let size_bytes = tc.draw(size_gen());
        let compute_time_ms = tc.draw(cost_gen());
        let priority = tc.draw(priority_gen());
        let data_len_option = usize::try_from(size_bytes).ok();
        assert!(
            data_len_option.is_some(),
            "generated size should fit usize on supported targets"
        );
        let data_len = data_len_option.unwrap_or(0);
        let data = vec![VALUE_FILL_BYTE; data_len];
        let now = fixed_now();

        let result = self.cache.put(
            key.clone(),
            data.clone(),
            default_put_options(DefaultPutCase {
                size_bytes,
                computation_cost_ms: compute_time_ms,
                priority,
            }),
            now,
        );
        if result.is_ok() {
            self.model.insert(key, data);
        }
        self.total_puts += 1;
    }

    // Hegel rules receive owned `TestCase` values from the macro-generated harness.
    #[allow(clippy::needless_pass_by_value)]
    #[rule]
    fn get_entry(&mut self, tc: TestCase) {
        let key = tc.draw(key_gen());
        let now = fixed_now();

        let result = self.cache.get(&key, None, now);
        if let Some(value) = result {
            let model_value = self.model.get(&key);
            assert!(
                model_value.is_some(),
                "cache returned value for key '{key}' not in model"
            );
            let expected_bytes = model_value.map_or(&[][..], Vec::as_slice);
            assert_eq!(
                value.as_slice(),
                expected_bytes,
                "cache value differs from model for key '{key}'"
            );
        }
        self.total_gets += 1;
    }

    #[rule]
    fn clear_cache(&mut self, _tc: TestCase) {
        self.cache.clear();
        self.model.clear();
    }

    #[invariant]
    fn entry_count_bounded(&mut self, _tc: TestCase) {
        assert!(
            self.cache.len() <= MAX_CACHE_ENTRIES,
            "cache len {} exceeds MAX_CACHE_ENTRIES {}",
            self.cache.len(),
            MAX_CACHE_ENTRIES
        );
    }

    #[invariant]
    fn size_within_budget(&mut self, _tc: TestCase) {
        assert!(
            self.cache.current_size_bytes() <= self.cache.max_size_bytes(),
            "current size {} exceeds max {}",
            self.cache.current_size_bytes(),
            self.cache.max_size_bytes()
        );
    }

    #[invariant]
    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::missing_const_fn,
            reason = "the Hegel runtime requires a mutable non-const invariant method"
        )
    )]
    fn empty_means_zero_size(&mut self, _tc: TestCase) {
        if self.cache.is_empty() {
            assert_eq!(
                self.cache.current_size_bytes(),
                0,
                "empty cache should have zero size"
            );
        }
    }

    #[invariant]
    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::missing_const_fn,
            reason = "the Hegel runtime requires a mutable non-const invariant method"
        )
    )]
    fn len_matches_is_empty(&mut self, _tc: TestCase) {
        match self.cache.len() {
            0 => assert!(self.cache.is_empty(), "len()==0 and is_empty() disagree"),
            _ => assert!(!self.cache.is_empty(), "len()==0 and is_empty() disagree"),
        }
    }

    #[invariant]
    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::missing_const_fn,
            reason = "the Hegel runtime requires a mutable non-const invariant method"
        )
    )]
    fn stats_entry_count_matches(&mut self, _tc: TestCase) {
        let stats = self.cache.stats();
        assert_eq!(
            stats.total_entries,
            self.cache.len(),
            "stats entry count doesn't match len()"
        );
    }

    #[invariant]
    fn hit_rate_in_range(&mut self, _tc: TestCase) {
        let stats = self.cache.stats();
        assert!(
            (0.0..=1.0).contains(&stats.hit_rate),
            "hit rate {} out of [0, 1]",
            stats.hit_rate
        );
    }
}

#[hegel::test(test_cases = 200)]
fn test_cache_state_machine(tc: TestCase) {
    let model = CacheModel {
        cache: TieredCache::new(1),
        model: HashMap::new(),
        total_puts: 0,
        total_gets: 0,
    };
    hegel::stateful::run(model, tc);
}

// ── Property Tests ──────────────────────────────────────────────────

#[hegel::test]
fn put_then_get_returns_value(tc: TestCase) {
    let mut cache: TieredCache<u64> = TieredCache::new(CACHE_SIZE_MB);
    let key = tc.draw(key_gen());
    let value = tc.draw(integers::<u64>());
    let now = fixed_now();

    assert_ok(
        cache.put(
            key.clone(),
            value,
            default_put_options(DefaultPutCase {
                size_bytes: DEFAULT_PUT_SIZE_BYTES,
                computation_cost_ms: DEFAULT_PUT_COST_MS,
                priority: CachePriority::Normal,
            }),
            now,
        ),
        "put_then_get_returns_value put should succeed",
    );

    let got = cache.get(&key, None, now);
    assert_eq!(got, Some(value), "get after put should return the value");
}

#[hegel::test]
fn get_missing_key_returns_none(tc: TestCase) {
    let mut cache: TieredCache<u64> = TieredCache::new(CACHE_SIZE_MB);
    let key = tc.draw(key_gen());
    let now = fixed_now();

    assert_eq!(
        cache.get(&key, None, now),
        None,
        "get on empty cache should return None"
    );
}

#[hegel::test]
fn clear_empties_everything(tc: TestCase) {
    let mut cache: TieredCache<u64> = TieredCache::new(CACHE_SIZE_MB);
    let n = tc.draw(integers::<u32>().min_value(1).max_value(50));
    let now = fixed_now();

    for i in 0..n {
        assert_ok(
            cache.put(
                format!("k{i}"),
                i as u64,
                default_put_options(DefaultPutCase {
                    size_bytes: DEFAULT_PUT_SIZE_BYTES,
                    computation_cost_ms: DEFAULT_PUT_COST_MS,
                    priority: CachePriority::Normal,
                }),
                now,
            ),
            "clear_empties_everything setup put should succeed",
        );
    }

    cache.clear();

    assert!(cache.is_empty());
    assert_eq!(cache.len(), 0);
    assert_eq!(cache.current_size_bytes(), 0);
}

#[hegel::test]
fn overwrite_preserves_latest_value(tc: TestCase) {
    let mut cache: TieredCache<u64> = TieredCache::new(CACHE_SIZE_MB);
    let key = tc.draw(key_gen());
    let v1 = tc.draw(integers::<u64>());
    let v2 = tc.draw(integers::<u64>());
    let now = fixed_now();

    assert_ok(
        cache.put(
            key.clone(),
            v1,
            default_put_options(DefaultPutCase {
                size_bytes: DEFAULT_PUT_SIZE_BYTES,
                computation_cost_ms: DEFAULT_PUT_COST_MS,
                priority: CachePriority::Normal,
            }),
            now,
        ),
        "overwrite_preserves_latest_value first put should succeed",
    );
    assert_ok(
        cache.put(
            key.clone(),
            v2,
            default_put_options(DefaultPutCase {
                size_bytes: DEFAULT_PUT_SIZE_BYTES,
                computation_cost_ms: DEFAULT_PUT_COST_MS,
                priority: CachePriority::Normal,
            }),
            now,
        ),
        "overwrite_preserves_latest_value second put should succeed",
    );

    let got = cache.get(&key, None, now);
    assert_eq!(got, Some(v2), "overwrite should store latest value");
}

#[hegel::test]
fn size_tracks_insertions(tc: TestCase) {
    let mut cache: TieredCache<u64> = TieredCache::new(CACHE_SIZE_MB);
    let entry_sizes_bytes: Vec<u64> = tc.draw(vecs(size_gen()).min_size(1).max_size(20));
    let now = fixed_now();

    let mut expected_size_bytes: u64 = 0;
    for (i, &entry_size_bytes) in entry_sizes_bytes.iter().enumerate() {
        let key = format!("k{i}");
        if cache
            .put(
                key,
                0u64,
                default_put_options(DefaultPutCase {
                    size_bytes: entry_size_bytes,
                    computation_cost_ms: DEFAULT_PUT_COST_MS,
                    priority: CachePriority::Normal,
                }),
                now,
            )
            .is_ok()
        {
            expected_size_bytes = expected_size_bytes.saturating_add(entry_size_bytes);
        }
    }

    assert_eq!(
        cache.current_size_bytes(),
        expected_size_bytes,
        "tracked size should equal sum of inserted sizes"
    );
}

#[hegel::test]
fn stats_hits_plus_misses_equal_total_gets(tc: TestCase) {
    let mut cache: TieredCache<u64> = TieredCache::new(CACHE_SIZE_MB);
    let now = fixed_now();

    let n_puts = tc.draw(integers::<u32>().min_value(0).max_value(10));
    for i in 0..n_puts {
        assert_ok(
            cache.put(
                format!("k{i}"),
                i as u64,
                default_put_options(DefaultPutCase {
                    size_bytes: DEFAULT_PUT_SIZE_BYTES,
                    computation_cost_ms: DEFAULT_PUT_COST_MS,
                    priority: CachePriority::Normal,
                }),
                now,
            ),
            "stats_hits_plus_misses_equal_total_gets setup put should succeed",
        );
    }

    let n_gets = tc.draw(integers::<u32>().min_value(1).max_value(30));
    for _ in 0..n_gets {
        let idx = tc.draw(integers::<u32>().min_value(0).max_value(20));
        let _ = cache.get(&format!("k{idx}"), None, now);
    }

    let stats = cache.stats();
    assert_eq!(
        stats.total_hits.saturating_add(stats.total_misses),
        n_gets as u64,
        "hits + misses should equal total get calls"
    );
}
