#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::non_trait_imports,
        tigerstyle::underscore_in_module_filename,
        reason = "property-test harness keeps macro imports and generated target naming for Hegel discoverability"
    )
)]

use hegel::generators::*;
use hegel::TestCase;
use tiered_cache::item::{CacheEntry, CacheEntryRequest, CachePriority, CacheTier};
use tiered_cache::rank::{calculate_eviction_score, EvictionPolicy, TierThresholds};
use web_time::Instant;

const DEFAULT_RECENCY_WEIGHT: f64 = 0.3;
const DEFAULT_FREQUENCY_WEIGHT: f64 = 0.3;
const DEFAULT_COMPUTE_WEIGHT: f64 = 0.3;
const DEFAULT_SIZE_WEIGHT: f64 = 0.1;
const DEFAULT_MIN_AGE_SECONDS: u64 = 60;
const DEFAULT_HOT_FREQUENCY: f64 = 5.0;
const DEFAULT_WARM_FREQUENCY: f64 = 1.0;
const DEFAULT_COLD_AGE_SECONDS: u64 = 300;
static FIXED_NOW_INSTANT: std::sync::LazyLock<Instant> = std::sync::LazyLock::new(Instant::now);

#[derive(Clone, Copy)]
struct EntryCase {
    size_bytes: u64,
    compute_time_ms: u64,
    priority: CachePriority,
    tier: CacheTier,
    now: Instant,
}

fn make_entry(case: EntryCase) -> CacheEntry<u8> {
    let mut entry = CacheEntry::new(CacheEntryRequest {
        data: 0_u8,
        size_bytes: case.size_bytes,
        computation_cost_ms: case.compute_time_ms,
        priority: case.priority,
        now: case.now,
    });
    entry.tier = case.tier;
    entry
}

fn fixed_now() -> Instant {
    *FIXED_NOW_INSTANT
}

fn default_eviction_policy() -> EvictionPolicy {
    EvictionPolicy {
        recency_weight: DEFAULT_RECENCY_WEIGHT,
        frequency_weight: DEFAULT_FREQUENCY_WEIGHT,
        compute_weight: DEFAULT_COMPUTE_WEIGHT,
        footprint_weight: DEFAULT_SIZE_WEIGHT,
        min_age_seconds: DEFAULT_MIN_AGE_SECONDS,
    }
}

fn default_thresholds() -> TierThresholds {
    TierThresholds {
        hot_frequency: DEFAULT_HOT_FREQUENCY,
        warm_frequency: DEFAULT_WARM_FREQUENCY,
        cold_age_seconds: DEFAULT_COLD_AGE_SECONDS,
    }
}

fn priority_gen() -> impl hegel::Generator<CachePriority> {
    sampled_from(vec![
        CachePriority::Low,
        CachePriority::Normal,
        CachePriority::High,
        CachePriority::Critical,
    ])
}

fn tier_gen() -> impl hegel::Generator<CacheTier> {
    sampled_from(vec![CacheTier::Hot, CacheTier::Warm, CacheTier::Cold])
}

#[hegel::test]
fn score_is_non_negative(tc: TestCase) {
    let size_bytes = tc.draw(integers::<u64>().min_value(1).max_value(10_000_000));
    let compute_time_ms = tc.draw(integers::<u64>().min_value(0).max_value(5000));
    let priority = tc.draw(priority_gen());
    let tier = tc.draw(tier_gen());
    let now = fixed_now();

    let entry = make_entry(EntryCase {
        size_bytes,
        compute_time_ms,
        priority,
        tier,
        now,
    });
    let policy = default_eviction_policy();
    let score = calculate_eviction_score(&policy, &entry, now);

    assert!(
        score >= 0.0,
        "eviction score should be non-negative, got {score}"
    );
}

#[hegel::test]
fn higher_priority_higher_score(tc: TestCase) {
    let size_bytes = tc.draw(integers::<u64>().min_value(1).max_value(1_000_000));
    let compute_time_ms = tc.draw(integers::<u64>().min_value(0).max_value(5000));
    let now = fixed_now();

    let low = make_entry(EntryCase {
        size_bytes,
        compute_time_ms,
        priority: CachePriority::Low,
        tier: CacheTier::Warm,
        now,
    });
    let normal = make_entry(EntryCase {
        size_bytes,
        compute_time_ms,
        priority: CachePriority::Normal,
        tier: CacheTier::Warm,
        now,
    });
    let high = make_entry(EntryCase {
        size_bytes,
        compute_time_ms,
        priority: CachePriority::High,
        tier: CacheTier::Warm,
        now,
    });
    let critical = make_entry(EntryCase {
        size_bytes,
        compute_time_ms,
        priority: CachePriority::Critical,
        tier: CacheTier::Warm,
        now,
    });

    let policy = default_eviction_policy();
    let s_low = calculate_eviction_score(&policy, &low, now);
    let s_normal = calculate_eviction_score(&policy, &normal, now);
    let s_high = calculate_eviction_score(&policy, &high, now);
    let s_critical = calculate_eviction_score(&policy, &critical, now);

    assert!(
        s_low <= s_normal,
        "Low ({s_low}) should score <= Normal ({s_normal})"
    );
    assert!(
        s_normal <= s_high,
        "Normal ({s_normal}) should score <= High ({s_high})"
    );
    assert!(
        s_high <= s_critical,
        "High ({s_high}) should score <= Critical ({s_critical})"
    );
}

#[hegel::test]
fn hot_tier_scores_higher_than_cold(tc: TestCase) {
    let size_bytes = tc.draw(integers::<u64>().min_value(1).max_value(1_000_000));
    let compute_time_ms = tc.draw(integers::<u64>().min_value(0).max_value(5000));
    let priority = tc.draw(priority_gen());
    let now = fixed_now();

    let hot = make_entry(EntryCase {
        size_bytes,
        compute_time_ms,
        priority,
        tier: CacheTier::Hot,
        now,
    });
    let cold = make_entry(EntryCase {
        size_bytes,
        compute_time_ms,
        priority,
        tier: CacheTier::Cold,
        now,
    });

    let policy = default_eviction_policy();
    let s_hot = calculate_eviction_score(&policy, &hot, now);
    let s_cold = calculate_eviction_score(&policy, &cold, now);

    assert!(
        s_hot >= s_cold,
        "Hot ({s_hot}) should score >= Cold ({s_cold})"
    );
}

#[hegel::test]
fn score_is_finite(tc: TestCase) {
    let size_bytes = tc.draw(integers::<u64>().min_value(1).max_value(10_000_000));
    let compute_time_ms = tc.draw(integers::<u64>().min_value(0).max_value(100_000));
    let priority = tc.draw(priority_gen());
    let tier = tc.draw(tier_gen());
    let now = fixed_now();

    let entry = make_entry(EntryCase {
        size_bytes,
        compute_time_ms,
        priority,
        tier,
        now,
    });
    let policy = default_eviction_policy();
    let score = calculate_eviction_score(&policy, &entry, now);

    assert!(
        score.is_finite(),
        "eviction score should be finite, got {score}"
    );
}

#[hegel::test]
fn tier_thresholds_always_valid_tier(tc: TestCase) {
    let freq = tc.draw(
        floats::<f64>()
            .min_value(0.0)
            .max_value(100.0)
            .allow_nan(false),
    );
    let cost = tc.draw(integers::<u64>().min_value(0).max_value(5000));
    let now = fixed_now();

    let mut entry = CacheEntry::new(CacheEntryRequest {
        data: 0_u8,
        size_bytes: 100,
        computation_cost_ms: cost,
        priority: CachePriority::Normal,
        now,
    });
    entry.access_frequency = freq;

    let thresholds = default_thresholds();
    let tier = thresholds.determine_tier(&entry, now);

    assert!(
        matches!(tier, CacheTier::Hot | CacheTier::Warm | CacheTier::Cold),
        "tier should be Hot, Warm, or Cold"
    );
}

#[hegel::test]
fn high_frequency_promotes_to_hot(tc: TestCase) {
    let cost = tc.draw(integers::<u64>().min_value(0).max_value(5000));
    let now = fixed_now();
    let thresholds = default_thresholds();

    let freq = tc.draw(
        floats::<f64>()
            .min_value(thresholds.hot_frequency + 1.0)
            .max_value(100.0)
            .allow_nan(false),
    );

    let mut entry = CacheEntry::new(CacheEntryRequest {
        data: 0_u8,
        size_bytes: 100,
        computation_cost_ms: cost,
        priority: CachePriority::Normal,
        now,
    });
    entry.access_frequency = freq;

    let tier = thresholds.determine_tier(&entry, now);
    assert_eq!(
        tier,
        CacheTier::Hot,
        "frequency {freq} above hot threshold {} should be Hot",
        thresholds.hot_frequency
    );
}
