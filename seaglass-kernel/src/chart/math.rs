//! Safe deterministic numeric conversion, quantile, and binning helpers.

use alloc::vec::Vec;

/// Closed finite `[min, max]` interval for deterministic binning.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct AxisRange {
    pub(crate) min: f64,
    pub(crate) max: f64,
}

/// Convert `usize` to `u32` saturating at `u32::MAX`.
pub(crate) fn count_u32(value: usize) -> u32 {
    match u32::try_from(value) {
        Ok(converted) => converted,
        Err(_) => u32::MAX,
    }
}

/// Convert `usize` to `u64` saturating at `u64::MAX`.
pub(crate) fn count_u64(value: usize) -> u64 {
    match u64::try_from(value) {
        Ok(converted) => converted,
        Err(_) => u64::MAX,
    }
}

/// Convert `u32` to `usize` saturating at `usize::MAX`.
pub(crate) fn u32_to_usize(value: u32) -> usize {
    match usize::try_from(value) {
        Ok(converted) => converted,
        Err(_) => usize::MAX,
    }
}

/// Convert `usize` to `f64` safely via saturating `u32` conversion.
pub(crate) fn usize_to_f64(value: usize) -> f64 {
    f64::from(count_u32(value))
}

/// Compute `floor(value)` clamped into `0..=upper_bound` without unchecked casts.
pub(crate) fn floor_u32_bounded(value: f64, upper_bound: u32) -> u32 {
    if !value.is_finite() || value <= 0.0 || upper_bound == 0 {
        return 0;
    }
    let upper_f64 = f64::from(upper_bound);
    if value >= upper_f64 {
        return upper_bound;
    }
    let floored = libm::floor(value);
    let mut low: u32 = 0;
    let mut high: u32 = upper_bound;
    while low < high {
        let mid = low.saturating_add(high.saturating_sub(low).saturating_add(1) / 2);
        if f64::from(mid) <= floored {
            low = mid;
        } else {
            high = mid.saturating_sub(1);
        }
    }
    debug_assert!(low <= upper_bound);
    debug_assert!(f64::from(low) <= floored + 1.0);
    low
}

/// Map a finite value in `range` to a deterministic bin index in `0..bin_count`.
pub(crate) fn bin_index_u32(value: f64, range: AxisRange, bin_count: u32) -> u32 {
    debug_assert!(bin_count >= 1);
    debug_assert!(range.min <= range.max);
    let max_idx = bin_count.saturating_sub(1);
    let span = range.max - range.min;
    if span <= 0.0 || !span.is_finite() || max_idx == 0 {
        return 0;
    }
    let normalized = ((value - range.min) / span) * f64::from(bin_count);
    let idx = floor_u32_bounded(normalized, max_idx);
    debug_assert!(idx <= max_idx);
    idx
}

/// Collect and deterministically sort all finite values from a slice.
pub(crate) fn sorted_finite_values(values: &[f64]) -> Vec<f64> {
    let mut finite: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    finite.sort_by(f64::total_cmp);
    debug_assert!(finite.len() <= values.len());
    debug_assert!(finite.iter().all(|v| v.is_finite()));
    finite
}

/// Compute linear-interpolated quantile `p` (`0.0..=1.0`) over a non-empty sorted finite slice.
pub(crate) fn quantile_sorted(sorted: &[f64], probability: f64) -> f64 {
    debug_assert_ne!(sorted.len(), 0);
    debug_assert!((0.0..=1.0).contains(&probability));
    let last_idx = sorted.len().saturating_sub(1);
    if last_idx == 0 {
        return sorted[0];
    }
    let last_u32 = count_u32(last_idx);
    let pos = probability * f64::from(last_u32);
    let lo_u32 = floor_u32_bounded(pos, last_u32);
    let hi_u32 = lo_u32.saturating_add(1).min(last_u32);
    let frac = pos - f64::from(lo_u32);
    let lo_val = sorted[u32_to_usize(lo_u32)];
    let hi_val = sorted[u32_to_usize(hi_u32)];
    lo_val + frac * (hi_val - lo_val)
}

/// Compute `AxisRange { min, max }` over a non-empty finite slice.
pub(crate) fn min_max_finite(values: &[f64]) -> AxisRange {
    debug_assert_ne!(values.len(), 0);
    let mut min_v = values[0];
    let mut max_v = values[0];
    for &v in &values[1..] {
        if v < min_v {
            min_v = v;
        }
        if v > max_v {
            max_v = v;
        }
    }
    debug_assert!(min_v <= max_v);
    AxisRange {
        min: min_v,
        max: max_v,
    }
}
