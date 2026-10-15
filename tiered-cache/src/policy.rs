//! Deterministic cache policy decisions.
//!
//! This module owns pure cache policy cores. Store modules gather time,
//! pressure, and size facts, then apply returned decisions to mutable state.

/// Explicit facts required to adapt a cache byte limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdaptiveSizeFacts {
    /// Current maximum cache size in bytes.
    pub current_max_bytes: u64,
    /// Minimum allowed cache size in bytes.
    pub min_cache_size_bytes: u64,
    /// Divisor used when low pressure grows the cache limit.
    pub growth_divisor: u64,
    /// Divisor used when high pressure shrinks the cache limit.
    pub shrink_divisor: u64,
    /// Divisor used when critical pressure shrinks the cache limit.
    pub critical_shrink_divisor: u64,
    /// Completed memory pressure fact from the shell callback.
    pub pressure: crate::MemoryPressure,
}

/// Invalid adaptive-size facts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CachePolicyError {
    /// Minimum size must be positive.
    MinimumSizeIsZero,
    /// Current maximum cannot start below the configured minimum.
    CurrentMaximumBelowMinimum {
        /// Current maximum cache size in bytes.
        current_max_bytes: u64,
        /// Minimum allowed cache size in bytes.
        min_cache_size_bytes: u64,
    },
    /// Growth divisor cannot be zero.
    GrowthDivisorIsZero,
    /// Shrink divisor cannot be zero.
    ShrinkDivisorIsZero,
    /// Critical shrink divisor cannot be zero.
    CriticalShrinkDivisorIsZero,
}

/// Return the adapted cache byte limit for explicit pressure and sizing facts.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new memory pressure states must fail compilation until a cache sizing policy is defined"
    )
)]
pub fn adapt_cache_size_limit(facts: AdaptiveSizeFacts) -> Result<u64, CachePolicyError> {
    validate_adaptive_size_facts(facts)?;
    debug_assert!(facts.growth_divisor > 0);
    debug_assert!(facts.shrink_divisor > 0);

    let growth_delta_bytes = checked_cache_fraction(CacheFractionRequest {
        current_max_bytes: facts.current_max_bytes,
        divisor: facts.growth_divisor,
        zero_error: CachePolicyError::GrowthDivisorIsZero,
    })?;
    let shrink_delta_bytes = checked_cache_fraction(CacheFractionRequest {
        current_max_bytes: facts.current_max_bytes,
        divisor: facts.shrink_divisor,
        zero_error: CachePolicyError::ShrinkDivisorIsZero,
    })?;
    let critical_size_bytes = checked_cache_fraction(CacheFractionRequest {
        current_max_bytes: facts.current_max_bytes,
        divisor: facts.critical_shrink_divisor,
        zero_error: CachePolicyError::CriticalShrinkDivisorIsZero,
    })?;

    let adapted = match facts.pressure {
        crate::MemoryPressure::Low => facts.current_max_bytes.saturating_add(growth_delta_bytes),
        crate::MemoryPressure::Medium => facts.current_max_bytes,
        crate::MemoryPressure::High => facts
            .current_max_bytes
            .saturating_sub(shrink_delta_bytes)
            .max(facts.min_cache_size_bytes),
        crate::MemoryPressure::Critical => critical_size_bytes.max(facts.min_cache_size_bytes),
    };

    Ok(adapted)
}

const fn validate_adaptive_size_facts(facts: AdaptiveSizeFacts) -> Result<(), CachePolicyError> {
    if facts.min_cache_size_bytes == 0 {
        return Err(CachePolicyError::MinimumSizeIsZero);
    }
    if facts.current_max_bytes < facts.min_cache_size_bytes {
        return Err(CachePolicyError::CurrentMaximumBelowMinimum {
            current_max_bytes: facts.current_max_bytes,
            min_cache_size_bytes: facts.min_cache_size_bytes,
        });
    }
    if facts.growth_divisor == 0 {
        return Err(CachePolicyError::GrowthDivisorIsZero);
    }
    if facts.shrink_divisor == 0 {
        return Err(CachePolicyError::ShrinkDivisorIsZero);
    }
    if facts.critical_shrink_divisor == 0 {
        return Err(CachePolicyError::CriticalShrinkDivisorIsZero);
    }

    debug_assert!(facts.min_cache_size_bytes > 0);
    debug_assert!(facts.current_max_bytes >= facts.min_cache_size_bytes);
    Ok(())
}

struct CacheFractionRequest {
    current_max_bytes: u64,
    divisor: u64,
    zero_error: CachePolicyError,
}

fn checked_cache_fraction(request: CacheFractionRequest) -> Result<u64, CachePolicyError> {
    request
        .current_max_bytes
        .checked_div(request.divisor)
        .ok_or(request.zero_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CRITICAL_DIVISOR: u64 = 2;
    const CURRENT_MAX_BYTES: u64 = 1_000;
    const EXPECTED_CRITICAL_BYTES: u64 = 500;
    const EXPECTED_GROWN_BYTES: u64 = 1_100;
    const EXPECTED_HIGH_PRESSURE_BYTES: u64 = 900;
    const GROWTH_DIVISOR: u64 = 10;
    const MIN_CACHE_SIZE_BYTES: u64 = 100;
    const SHRINK_DIVISOR: u64 = 10;
    const ZERO_DIVISOR: u64 = 0;

    fn facts_for(pressure: crate::MemoryPressure) -> AdaptiveSizeFacts {
        AdaptiveSizeFacts {
            current_max_bytes: CURRENT_MAX_BYTES,
            min_cache_size_bytes: MIN_CACHE_SIZE_BYTES,
            growth_divisor: GROWTH_DIVISOR,
            shrink_divisor: SHRINK_DIVISOR,
            critical_shrink_divisor: CRITICAL_DIVISOR,
            pressure,
        }
    }

    #[test]
    fn adaptive_size_policy_grows_or_shrinks_from_explicit_pressure() {
        let low = adapt_cache_size_limit(facts_for(crate::MemoryPressure::Low))
            .expect("low pressure facts should be accepted");
        let high = adapt_cache_size_limit(facts_for(crate::MemoryPressure::High))
            .expect("high pressure facts should be accepted");
        let critical = adapt_cache_size_limit(facts_for(crate::MemoryPressure::Critical))
            .expect("critical pressure facts should be accepted");

        assert_eq!(low, EXPECTED_GROWN_BYTES);
        assert_eq!(high, EXPECTED_HIGH_PRESSURE_BYTES);
        assert_eq!(critical, EXPECTED_CRITICAL_BYTES);
    }

    #[test]
    fn adaptive_size_policy_rejects_zero_growth_divisor() {
        let mut facts = facts_for(crate::MemoryPressure::Low);
        facts.growth_divisor = ZERO_DIVISOR;

        let error = adapt_cache_size_limit(facts)
            .expect_err("zero growth divisor must be rejected before division");

        assert_eq!(error, CachePolicyError::GrowthDivisorIsZero);
    }
}
