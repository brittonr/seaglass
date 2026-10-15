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
        tigerstyle::renamed_imports,
        reason = "public-surface compatibility tests need fixed process instants and root-vs-owner import aliases"
    )
)]

use tiered_cache::item::CachePriority;
use tiered_cache::policy::{adapt_cache_size_limit, AdaptiveSizeFacts, CachePolicyError};
use tiered_cache::store::{PutOptions, TieredCache};
use tiered_cache::{
    adapt_cache_size_limit as root_adapt_cache_size_limit,
    AdaptiveSizeFacts as RootAdaptiveSizeFacts, CachePolicyError as RootCachePolicyError,
    CachePriority as RootCachePriority, MemoryPressure, PutOptions as RootPutOptions,
    TieredCache as RootTieredCache,
};
use web_time::Instant;

const CACHE_SIZE_MB: u32 = 1;
const KIBIBYTE_BYTES: u64 = 1_024;
const CURRENT_MAX_KIBIBYTES: u64 = 4;
const MEBIBYTE_BYTES: u64 = KIBIBYTE_BYTES.saturating_mul(KIBIBYTE_BYTES);
const CACHE_SIZE_BYTES: u64 = MEBIBYTE_BYTES;
const ENTRY_SIZE_BYTES: u64 = KIBIBYTE_BYTES;
const OVERSIZED_ENTRY_BYTES: u64 = CACHE_SIZE_BYTES.saturating_add(ENTRY_SIZE_BYTES);
const COMPUTATION_COST_MS: u64 = 7;
const OWNER_VALUE: u64 = 11;
const ROOT_VALUE: u64 = 13;
const EXPECTED_SINGLE_MISS: u64 = 1;
const CURRENT_MAX_BYTES: u64 = CURRENT_MAX_KIBIBYTES.saturating_mul(KIBIBYTE_BYTES);
const MIN_CACHE_SIZE_BYTES: u64 = KIBIBYTE_BYTES;
const SHRINK_DIVISOR: u64 = 8;
const CRITICAL_SHRINK_DIVISOR: u64 = 2;
const ZERO_DIVISOR: u64 = 0;
const OWNER_KEY: &str = "owner-key";
const ROOT_KEY: &str = "root-key";
const MISSING_KEY: &str = "missing-key";
const OVERSIZED_KEY: &str = "oversized-key";
const EXPECTED_EVICTION_FAILURE_FRAGMENT: &str = "Could not free enough space";
static FIXED_NOW_INSTANT: std::sync::LazyLock<Instant> = std::sync::LazyLock::new(Instant::now);

fn fixed_now() -> Instant {
    *FIXED_NOW_INSTANT
}

fn owner_put_options() -> PutOptions {
    PutOptions {
        size_bytes: ENTRY_SIZE_BYTES,
        computation_cost_ms: COMPUTATION_COST_MS,
        priority: CachePriority::Normal,
    }
}

fn root_put_options() -> RootPutOptions {
    RootPutOptions {
        size_bytes: ENTRY_SIZE_BYTES,
        computation_cost_ms: COMPUTATION_COST_MS,
        priority: RootCachePriority::Normal,
    }
}

fn oversized_put_options() -> PutOptions {
    PutOptions {
        size_bytes: OVERSIZED_ENTRY_BYTES,
        computation_cost_ms: COMPUTATION_COST_MS,
        priority: CachePriority::Normal,
    }
}

fn invalid_owner_facts() -> AdaptiveSizeFacts {
    AdaptiveSizeFacts {
        current_max_bytes: CURRENT_MAX_BYTES,
        min_cache_size_bytes: MIN_CACHE_SIZE_BYTES,
        growth_divisor: ZERO_DIVISOR,
        shrink_divisor: SHRINK_DIVISOR,
        critical_shrink_divisor: CRITICAL_SHRINK_DIVISOR,
        pressure: MemoryPressure::Low,
    }
}

fn invalid_root_facts() -> RootAdaptiveSizeFacts {
    RootAdaptiveSizeFacts {
        current_max_bytes: CURRENT_MAX_BYTES,
        min_cache_size_bytes: MIN_CACHE_SIZE_BYTES,
        growth_divisor: ZERO_DIVISOR,
        shrink_divisor: SHRINK_DIVISOR,
        critical_shrink_divisor: CRITICAL_SHRINK_DIVISOR,
        pressure: MemoryPressure::Low,
    }
}

#[test]
fn owner_and_root_store_paths_cache_same_value() {
    let now = fixed_now();
    let mut owner_cache: TieredCache<u64> = TieredCache::new(CACHE_SIZE_MB);
    let mut root_cache: RootTieredCache<u64> = RootTieredCache::new(CACHE_SIZE_MB);

    let owner_result =
        owner_cache.put(OWNER_KEY.to_string(), OWNER_VALUE, owner_put_options(), now);
    let root_result = root_cache.put(ROOT_KEY.to_string(), ROOT_VALUE, root_put_options(), now);

    assert!(owner_result.is_ok(), "owner store put should succeed");
    assert!(root_result.is_ok(), "root compatibility put should succeed");
    assert_eq!(owner_cache.get(OWNER_KEY, None, now), Some(OWNER_VALUE));
    assert_eq!(root_cache.get(ROOT_KEY, None, now), Some(ROOT_VALUE));
}

#[test]
fn owner_store_reports_missing_entries_as_none() {
    let now = fixed_now();
    let mut cache: TieredCache<u64> = TieredCache::new(CACHE_SIZE_MB);

    let missing = cache.get(MISSING_KEY, None, now);

    assert_eq!(missing, None, "missing owner-store entries should miss");
    assert_eq!(cache.stats().total_misses, EXPECTED_SINGLE_MISS);
}

#[test]
fn owner_store_rejects_oversized_entry_without_panic() {
    let now = fixed_now();
    let mut cache: TieredCache<u64> = TieredCache::new(CACHE_SIZE_MB);

    let result = cache.put(
        OVERSIZED_KEY.to_string(),
        OWNER_VALUE,
        oversized_put_options(),
        now,
    );

    let Err(error) = result else {
        assert!(false, "oversized owner-store entry should be rejected");
        return;
    };
    assert!(
        error.contains(EXPECTED_EVICTION_FAILURE_FRAGMENT),
        "oversized-entry error should explain eviction failure: {error}"
    );
    assert!(
        cache.is_empty(),
        "failed oversized put must not insert data"
    );
    assert_eq!(cache.current_size_bytes(), 0);
}

#[test]
fn policy_owner_rejects_invalid_growth_divisor() {
    let result = adapt_cache_size_limit(invalid_owner_facts());

    assert_eq!(result, Err(CachePolicyError::GrowthDivisorIsZero));
}

#[test]
fn root_policy_compatibility_rejects_invalid_growth_divisor() {
    let result = root_adapt_cache_size_limit(invalid_root_facts());

    assert_eq!(result, Err(RootCachePolicyError::GrowthDivisorIsZero));
}
