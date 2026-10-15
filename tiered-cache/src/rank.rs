//! Eviction policy and scoring.
//!
//! The eviction score is a weighted combination of four factors:
//!
//! | Factor    | Meaning                                      |
//! |-----------|----------------------------------------------|
//! | Recency   | How recently was the entry accessed           |
//! | Frequency | How often is the entry accessed               |
//! | Cost      | How expensive was the entry to compute        |
//! | Size      | Larger entries are cheaper to evict per-byte  |
//!
//! The raw score is multiplied by priority and tier modifiers. Lower scores
//! are evicted first.

const NORMALIZED_SCORE_MAX: f64 = 1.0;
const POLICY_WEIGHT_SUM: f64 = 1.0;
const POLICY_WEIGHT_TOLERANCE: f64 = 0.01;
const DEFAULT_RECENCY_WEIGHT: f64 = 0.3;
const DEFAULT_FREQUENCY_WEIGHT: f64 = 0.3;
const DEFAULT_COMPUTE_WEIGHT: f64 = 0.3;
const DEFAULT_SIZE_WEIGHT: f64 = 0.1;
const DEFAULT_MIN_AGE_SECONDS: u64 = 60;
const DEFAULT_HOT_FREQUENCY: f64 = 5.0;
const DEFAULT_WARM_FREQUENCY: f64 = 1.0;
const DEFAULT_COLD_AGE_SECONDS: u64 = 300;
const RECENCY_REFERENCE_AGE_SECONDS: f64 = 3600.0;
const FREQUENCY_REFERENCE_COUNT: f64 = 10.0;
const COMPUTE_TIME_REFERENCE_MS: f64 = 1000.0;
const EVICTION_SIZE_REFERENCE_BYTES: f64 = 10_485_760.0;
const LOW_PRIORITY_MULTIPLIER: f64 = 0.5;
const NORMAL_PRIORITY_MULTIPLIER: f64 = 1.0;
const HIGH_PRIORITY_MULTIPLIER: f64 = 2.0;
const CRITICAL_PRIORITY_MULTIPLIER: f64 = 10.0;
const HOT_TIER_MULTIPLIER: f64 = 2.0;
const WARM_TIER_MULTIPLIER: f64 = 1.0;
const COLD_TIER_MULTIPLIER: f64 = 0.5;

/// Eviction policy weights.
///
/// The four weights should sum to 1.0. The `Default` implementation uses
/// 0.3/0.3/0.3/0.1 and validates the sum with a debug assertion.
#[derive(Debug, Clone)]
pub struct EvictionPolicy {
    /// Weight for recency (0.0–1.0)
    pub recency_weight: f64,
    /// Weight for frequency (0.0–1.0)
    pub frequency_weight: f64,
    /// Weight for recomputation time (0.0–1.0)
    pub compute_weight: f64,
    /// Weight for size (0.0–1.0)
    pub footprint_weight: f64,
    /// Minimum age in seconds before an entry can be evicted
    pub min_age_seconds: u64,
}

impl Default for EvictionPolicy {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "the standard Default trait method cannot be declared const"
        )
    )]
    fn default() -> Self {
        let policy = Self {
            recency_weight: DEFAULT_RECENCY_WEIGHT,
            frequency_weight: DEFAULT_FREQUENCY_WEIGHT,
            compute_weight: DEFAULT_COMPUTE_WEIGHT,
            footprint_weight: DEFAULT_SIZE_WEIGHT,
            min_age_seconds: DEFAULT_MIN_AGE_SECONDS,
        };
        let sum = policy.recency_weight
            + policy.frequency_weight
            + policy.compute_weight
            + policy.footprint_weight;
        debug_assert!(
            (sum - POLICY_WEIGHT_SUM).abs() < POLICY_WEIGHT_TOLERANCE,
            "EvictionPolicy weights must sum to 1.0, got {sum}"
        );
        policy
    }
}

/// Thresholds for tier promotion/demotion.
///
/// Entries with access frequency above `hot_frequency` are Hot. Between
/// `warm_frequency` and `hot_frequency` they're Warm. Entries idle longer
/// than `cold_age_seconds` become Cold.
#[derive(Debug, Clone)]
pub struct TierThresholds {
    /// Access frequency (per minute) to qualify as Hot
    pub hot_frequency: f64,
    /// Access frequency (per minute) to qualify as Warm
    pub warm_frequency: f64,
    /// Idle time in seconds before demotion to Cold
    pub cold_age_seconds: u64,
}

impl Default for TierThresholds {
    fn default() -> Self {
        Self {
            hot_frequency: DEFAULT_HOT_FREQUENCY,
            warm_frequency: DEFAULT_WARM_FREQUENCY,
            cold_age_seconds: DEFAULT_COLD_AGE_SECONDS,
        }
    }
}

impl TierThresholds {
    /// Determine the appropriate tier for an entry based on its access patterns.
    pub fn determine_tier<V: Clone>(
        &self,
        entry: &crate::item::CacheEntry<V>,
        now: web_time::Instant,
    ) -> crate::item::CacheTier {
        if entry.access_frequency >= self.hot_frequency {
            crate::item::CacheTier::Hot
        } else if entry.access_frequency >= self.warm_frequency {
            crate::item::CacheTier::Warm
        } else if now.duration_since(entry.last_access).as_secs() >= self.cold_age_seconds {
            crate::item::CacheTier::Cold
        } else {
            entry.tier
        }
    }
}

/// Calculate the eviction score for an entry.
///
/// **Lower scores are evicted first.** The score combines four weighted
/// factors (recency, frequency, cost, size) multiplied by priority and
/// tier modifiers.
pub fn calculate_eviction_score<V: Clone>(
    policy: &EvictionPolicy,
    entry: &crate::item::CacheEntry<V>,
    now: web_time::Instant,
) -> f64 {
    debug_assert!(
        entry.access_frequency >= 0.0,
        "access frequency should be non-negative"
    );
    debug_assert!(entry.size_bytes > 0, "entry size should be positive");

    let age_seconds = now.duration_since(entry.last_access).as_secs() as f64;
    let recency_score =
        NORMALIZED_SCORE_MAX / (NORMALIZED_SCORE_MAX + age_seconds / RECENCY_REFERENCE_AGE_SECONDS);
    let frequency_score =
        (entry.access_frequency / FREQUENCY_REFERENCE_COUNT).min(NORMALIZED_SCORE_MAX);
    let compute_time_score =
        (entry.computation_cost_ms as f64 / COMPUTE_TIME_REFERENCE_MS).min(NORMALIZED_SCORE_MAX);
    let retention_factor = NORMALIZED_SCORE_MAX
        - (entry.size_bytes as f64 / EVICTION_SIZE_REFERENCE_BYTES).min(NORMALIZED_SCORE_MAX);

    let base_score = policy.recency_weight * recency_score
        + policy.frequency_weight * frequency_score
        + policy.compute_weight * compute_time_score
        + policy.footprint_weight * retention_factor;
    debug_assert!(
        base_score.is_finite(),
        "base eviction score should be finite"
    );

    base_score * priority_multiplier(entry.priority) * tier_multiplier(entry.tier)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new cache priorities must fail compilation until their eviction multiplier is defined"
    )
)]
const fn priority_multiplier(priority: crate::item::CachePriority) -> f64 {
    match priority {
        crate::item::CachePriority::Low => LOW_PRIORITY_MULTIPLIER,
        crate::item::CachePriority::Normal => NORMAL_PRIORITY_MULTIPLIER,
        crate::item::CachePriority::High => HIGH_PRIORITY_MULTIPLIER,
        crate::item::CachePriority::Critical => CRITICAL_PRIORITY_MULTIPLIER,
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new cache tiers must fail compilation until their eviction multiplier is defined"
    )
)]
const fn tier_multiplier(tier: crate::item::CacheTier) -> f64 {
    match tier {
        crate::item::CacheTier::Hot => HOT_TIER_MULTIPLIER,
        crate::item::CacheTier::Warm => WARM_TIER_MULTIPLIER,
        crate::item::CacheTier::Cold => COLD_TIER_MULTIPLIER,
    }
}
