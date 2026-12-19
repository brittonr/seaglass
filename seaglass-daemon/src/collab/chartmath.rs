//! Numeric binning, quantile, LTTB downsampling, and Polars `AnyValue` extraction helpers.

#[derive(Debug, Clone, Copy)]
pub(crate) struct AxisRange {
    pub(crate) min: f64,
    pub(crate) max: f64,
}

pub(crate) fn axis_width(range: AxisRange, bins: u32) -> f64 {
    let span = range.max - range.min;
    if span <= 0.0 {
        1.0
    } else {
        span / f64::from(bins)
    }
}

pub(crate) fn min_max_pair(pts: &[(f64, f64)], is_x: bool) -> AxisRange {
    debug_assert_ne!(pts.len(), 0);
    let first = if is_x { pts[0].0 } else { pts[0].1 };
    let mut min = first;
    let mut max = first;
    for &(x, y) in &pts[1..] {
        let v = if is_x { x } else { y };
        if v < min {
            min = v;
        }
        if v > max {
            max = v;
        }
    }
    AxisRange { min, max }
}

pub(crate) fn floor_u32_bounded(value: f64, upper_bound: u32) -> u32 {
    if !value.is_finite() || value <= 0.0 || upper_bound == 0 {
        return 0;
    }
    if value >= f64::from(upper_bound) {
        return upper_bound;
    }
    let floored = value.floor();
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
    low
}

pub(crate) fn bin_index_u32(value: f64, range: AxisRange, bins: u32) -> u32 {
    let max_idx = bins.saturating_sub(1);
    let span = range.max - range.min;
    if span <= 0.0 || !span.is_finite() || max_idx == 0 {
        return 0;
    }
    floor_u32_bounded(((value - range.min) / span) * f64::from(bins), max_idx)
}

pub(crate) fn quantile_sorted(sorted: &[f64], prob: f64) -> f64 {
    debug_assert_ne!(sorted.len(), 0);
    let last = crate::workbench::codec::count_u32(sorted.len().saturating_sub(1));
    if last == 0 {
        return sorted[0];
    }
    let pos = prob * f64::from(last);
    let lo = floor_u32_bounded(pos, last);
    let hi = lo.saturating_add(1).min(last);
    let frac = pos - f64::from(lo);
    let lo_v = sorted[crate::workbench::codec::u32_to_usize(lo)];
    let hi_v = sorted[crate::workbench::codec::u32_to_usize(hi)];
    lo_v + frac * (hi_v - lo_v)
}

pub(crate) fn downsample_lttb(
    points: &[super::chartdto::ChartPoint],
    max_points: u32,
) -> Vec<super::chartdto::ChartPoint> {
    let target = crate::workbench::codec::u32_to_usize(max_points);
    if target == 0 || points.is_empty() {
        return Vec::new();
    }
    if points.len() <= target {
        return points.to_vec();
    }
    if target <= 2 {
        return if target == 1 {
            vec![points[0].clone()]
        } else {
            vec![
                points[0].clone(),
                points[points.len().saturating_sub(1)].clone(),
            ]
        };
    }
    let mut out = Vec::with_capacity(target);
    out.push(points[0].clone());
    let interior = max_points.saturating_sub(2);
    let span = f64::from(crate::workbench::codec::count_u32(
        points.len().saturating_sub(2),
    )) / f64::from(interior);
    let last_idx = crate::workbench::codec::count_u32(points.len().saturating_sub(1));
    let mut prev: usize = 0;
    for b in 0..interior {
        let start =
            crate::workbench::codec::u32_to_usize(floor_u32_bounded(f64::from(b) * span, last_idx))
                .saturating_add(1)
                .min(points.len().saturating_sub(2));
        let end = crate::workbench::codec::u32_to_usize(floor_u32_bounded(
            f64::from(b.saturating_add(1)) * span,
            last_idx,
        ))
        .saturating_add(1)
        .max(start.saturating_add(1))
        .min(points.len().saturating_sub(1));
        let next_pt = &points[end.min(points.len().saturating_sub(1))];
        let best_idx = pick_bucket_peak(points, prev, start..end, next_pt);
        out.push(points[best_idx].clone());
        prev = best_idx;
    }
    out.push(points[points.len().saturating_sub(1)].clone());
    debug_assert_eq!(out.len(), target);
    out
}

fn pick_bucket_peak(
    points: &[super::chartdto::ChartPoint],
    prev: usize,
    range: std::ops::Range<usize>,
    next_pt: &super::chartdto::ChartPoint,
) -> usize {
    let mut best_idx = range.start;
    let mut best_area = -1.0_f64;
    for (offset, cand) in points[range.clone()].iter().enumerate() {
        let area = ((points[prev].x - next_pt.x) * (cand.y - points[prev].y)
            - (points[prev].x - cand.x) * (next_pt.y - points[prev].y))
            .abs();
        if area > best_area {
            best_area = area;
            best_idx = range.start.saturating_add(offset);
        }
    }
    best_idx
}

pub(crate) fn any_value_to_f64(value: &polars::prelude::AnyValue<'_>) -> Option<f64> {
    match value {
        polars::prelude::AnyValue::Int8(v) => Some(f64::from(*v)),
        polars::prelude::AnyValue::Int16(v) => Some(f64::from(*v)),
        polars::prelude::AnyValue::Int32(v) => Some(f64::from(*v)),
        polars::prelude::AnyValue::Int64(v) => i32::try_from(*v)
            .ok()
            .map(f64::from)
            .or_else(|| v.to_string().parse::<f64>().ok()),
        polars::prelude::AnyValue::UInt8(v) => Some(f64::from(*v)),
        polars::prelude::AnyValue::UInt16(v) => Some(f64::from(*v)),
        polars::prelude::AnyValue::UInt32(v) => Some(f64::from(*v)),
        polars::prelude::AnyValue::UInt64(v) => u32::try_from(*v)
            .ok()
            .map(f64::from)
            .or_else(|| v.to_string().parse::<f64>().ok()),
        polars::prelude::AnyValue::Float32(v) => Some(f64::from(*v)),
        polars::prelude::AnyValue::Float64(v) => Some(*v),
        polars::prelude::AnyValue::String(s) => s.trim().parse::<f64>().ok(),
        polars::prelude::AnyValue::StringOwned(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

pub(crate) fn any_value_to_label(value: &polars::prelude::AnyValue<'_>) -> String {
    match value {
        polars::prelude::AnyValue::Null => String::new(),
        polars::prelude::AnyValue::String(s) => (*s).to_string(),
        polars::prelude::AnyValue::StringOwned(s) => s.to_string(),
        other => other.to_string(),
    }
}
