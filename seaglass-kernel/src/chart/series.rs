//! Deterministic LTTB downsampling, line/scatter aggregation, and box-plot quantiles.

use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::math::{
    count_u32, count_u64, floor_u32_bounded, quantile_sorted, sorted_finite_values, u32_to_usize,
    usize_to_f64,
};
use super::types::{
    validate_chart_spec, BoxPlotQuantiles, ChartAggregationResult, ChartDataSeries, ChartKind,
    ChartPoint, ChartSpec,
};

struct BucketCursor {
    next_bucket: u32,
    interior_buckets: u32,
    bucket_span: f64,
    last_valid_idx: u32,
}

/// Largest-Triangle-Three-Buckets (LTTB) deterministic point downsampling.
pub fn downsample_lttb(points: &[ChartPoint], max_points: u32) -> Vec<ChartPoint> {
    let target = u32_to_usize(max_points);
    if target == 0 || points.is_empty() {
        return Vec::new();
    }
    if points.len() <= target {
        return points.to_vec();
    }
    if target == 1 {
        return alloc::vec![points[0].clone()];
    }
    if target == 2 {
        return alloc::vec![
            points[0].clone(),
            points[points.len().saturating_sub(1)].clone(),
        ];
    }
    let mut sampled = Vec::with_capacity(target);
    sampled.push(points[0].clone());
    let interior_buckets = max_points.saturating_sub(2);
    let bucket_span = usize_to_f64(points.len().saturating_sub(2)) / f64::from(interior_buckets);
    let last_valid_idx = count_u32(points.len().saturating_sub(1));
    let mut prev_idx: usize = 0;

    for bucket in 0..interior_buckets {
        let range_start = u32_to_usize(floor_u32_bounded(
            f64::from(bucket) * bucket_span,
            last_valid_idx,
        ))
        .saturating_add(1)
        .min(points.len().saturating_sub(2));
        let range_end = u32_to_usize(floor_u32_bounded(
            f64::from(bucket.saturating_add(1)) * bucket_span,
            last_valid_idx,
        ))
        .saturating_add(1)
        .max(range_start.saturating_add(1))
        .min(points.len().saturating_sub(1));

        let (avg_x, avg_y) = next_bucket_average(
            points,
            BucketCursor {
                next_bucket: bucket.saturating_add(1),
                interior_buckets,
                bucket_span,
                last_valid_idx,
            },
        );
        let best_idx = select_max_triangle(
            points,
            &points[prev_idx],
            range_start..range_end,
            (avg_x, avg_y),
        );
        sampled.push(points[best_idx].clone());
        prev_idx = best_idx;
    }

    sampled.push(points[points.len().saturating_sub(1)].clone());
    debug_assert_eq!(sampled.len(), target);
    debug_assert!(sampled.len() <= points.len());
    sampled
}

fn next_bucket_average(points: &[ChartPoint], cursor: BucketCursor) -> (f64, f64) {
    if cursor.next_bucket >= cursor.interior_buckets {
        let last = &points[points.len().saturating_sub(1)];
        return (last.x, last.y);
    }
    let start = u32_to_usize(floor_u32_bounded(
        f64::from(cursor.next_bucket) * cursor.bucket_span,
        cursor.last_valid_idx,
    ))
    .saturating_add(1)
    .min(points.len().saturating_sub(1));
    let end = u32_to_usize(floor_u32_bounded(
        f64::from(cursor.next_bucket.saturating_add(1)) * cursor.bucket_span,
        cursor.last_valid_idx,
    ))
    .saturating_add(1)
    .max(start.saturating_add(1))
    .min(points.len());
    let slice = &points[start..end];
    if slice.is_empty() {
        let last = &points[points.len().saturating_sub(1)];
        return (last.x, last.y);
    }
    let mut sum_x = 0.0;
    let mut sum_y = 0.0;
    for pt in slice {
        sum_x += pt.x;
        sum_y += pt.y;
    }
    let denom = usize_to_f64(slice.len());
    debug_assert!(denom > 0.0);
    (sum_x / denom, sum_y / denom)
}

fn select_max_triangle(
    points: &[ChartPoint],
    prev: &ChartPoint,
    range: core::ops::Range<usize>,
    avg: (f64, f64),
) -> usize {
    debug_assert!(range.start < range.end);
    let mut best_idx = range.start;
    let mut best_area = -1.0_f64;
    for idx in range {
        let candidate = &points[idx];
        let area = libm::fabs(
            (prev.x - avg.0) * (candidate.y - prev.y) - (prev.x - candidate.x) * (avg.1 - prev.y),
        );
        if area > best_area {
            best_area = area;
            best_idx = idx;
        }
    }
    debug_assert!(best_idx < points.len());
    best_idx
}

/// Aggregate finite points for a line chart, sorting by `x` and applying LTTB downsampling.
pub fn aggregate_line(
    spec: &ChartSpec,
    points: &[ChartPoint],
) -> Result<ChartAggregationResult, String> {
    validate_chart_spec(spec)?;
    if spec.kind != ChartKind::Line {
        return Err("aggregate_line requires ChartKind::Line".to_string());
    }
    let total_rows = count_u64(points.len());
    let mut finite: Vec<ChartPoint> = points
        .iter()
        .filter(|pt| pt.x.is_finite() && pt.y.is_finite())
        .cloned()
        .collect();
    finite.sort_by(|left, right| left.x.total_cmp(&right.x));
    let valid_rows = count_u64(finite.len());
    let is_downsampled = finite.len() > u32_to_usize(spec.max_points);
    let output = downsample_lttb(&finite, spec.max_points);
    debug_assert!(output.len() <= u32_to_usize(spec.max_points));
    debug_assert!(valid_rows <= total_rows);
    Ok(ChartAggregationResult {
        spec: spec.clone(),
        total_rows,
        valid_rows,
        downsampled: is_downsampled,
        series: ChartDataSeries::Line { points: output },
    })
}

/// Aggregate finite points for a scatter chart with deterministic LTTB bounding.
pub fn aggregate_scatter(
    spec: &ChartSpec,
    points: &[ChartPoint],
) -> Result<ChartAggregationResult, String> {
    validate_chart_spec(spec)?;
    if spec.kind != ChartKind::Scatter {
        return Err("aggregate_scatter requires ChartKind::Scatter".to_string());
    }
    let total_rows = count_u64(points.len());
    let mut finite: Vec<ChartPoint> = points
        .iter()
        .filter(|pt| pt.x.is_finite() && pt.y.is_finite())
        .cloned()
        .collect();
    finite.sort_by(|left, right| {
        left.x
            .total_cmp(&right.x)
            .then_with(|| left.y.total_cmp(&right.y))
    });
    let valid_rows = count_u64(finite.len());
    let is_downsampled = finite.len() > u32_to_usize(spec.max_points);
    let output = downsample_lttb(&finite, spec.max_points);
    debug_assert!(output.len() <= u32_to_usize(spec.max_points));
    debug_assert!(valid_rows <= total_rows);
    Ok(ChartAggregationResult {
        spec: spec.clone(),
        total_rows,
        valid_rows,
        downsampled: is_downsampled,
        series: ChartDataSeries::Scatter { points: output },
    })
}

/// Aggregate `(group, value)` pairs into deterministic box-plot five-number summaries.
pub fn aggregate_boxplot(
    spec: &ChartSpec,
    rows: &[(&str, f64)],
) -> Result<ChartAggregationResult, String> {
    validate_chart_spec(spec)?;
    if spec.kind != ChartKind::BoxPlot {
        return Err("aggregate_boxplot requires ChartKind::BoxPlot".to_string());
    }
    let total_rows = count_u64(rows.len());
    let mut grouped: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    let mut valid_rows: u64 = 0;
    for &(group, val) in rows {
        if !val.is_finite() {
            continue;
        }
        valid_rows = valid_rows.saturating_add(1);
        let key = if group.trim().is_empty() {
            "all".to_string()
        } else {
            group.trim().to_string()
        };
        grouped.entry(key).or_default().push(val);
    }
    let max_groups = u32_to_usize(spec.max_bins);
    let is_downsampled = grouped.len() > max_groups;
    let mut groups = Vec::with_capacity(grouped.len().min(max_groups));
    for (group, values) in grouped.into_iter().take(max_groups) {
        let sorted = sorted_finite_values(&values);
        if sorted.is_empty() {
            continue;
        }
        groups.push(BoxPlotQuantiles {
            group,
            count: count_u64(sorted.len()),
            min: sorted[0],
            q1: quantile_sorted(&sorted, 0.25),
            median: quantile_sorted(&sorted, 0.50),
            q3: quantile_sorted(&sorted, 0.75),
            max: sorted[sorted.len().saturating_sub(1)],
        });
    }
    debug_assert!(groups.len() <= max_groups);
    debug_assert!(valid_rows <= total_rows);
    Ok(ChartAggregationResult {
        spec: spec.clone(),
        total_rows,
        valid_rows,
        downsampled: is_downsampled,
        series: ChartDataSeries::BoxPlot { groups },
    })
}
