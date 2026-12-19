//! Deterministic histogram, bar rollup, and 2D heatmap aggregators.

use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::math::{
    bin_index_u32, count_u64, min_max_finite, sorted_finite_values, u32_to_usize, AxisRange,
};
use super::types::{
    validate_chart_spec, BarEntry, ChartAggregationResult, ChartDataSeries, ChartKind, ChartSpec,
    HeatmapCell, HistogramBin,
};

/// Aggregate finite numeric values into a deterministic 1D histogram.
pub fn aggregate_histogram(
    spec: &ChartSpec,
    values: &[f64],
) -> Result<ChartAggregationResult, String> {
    validate_chart_spec(spec)?;
    if spec.kind != ChartKind::Histogram {
        return Err("aggregate_histogram requires ChartKind::Histogram".to_string());
    }
    let finite = sorted_finite_values(values);
    let total_rows = count_u64(values.len());
    let valid_rows = count_u64(finite.len());
    if finite.is_empty() {
        return Ok(ChartAggregationResult {
            spec: spec.clone(),
            total_rows,
            valid_rows: 0,
            downsampled: false,
            series: ChartDataSeries::Histogram { bins: Vec::new() },
        });
    }
    let range = AxisRange {
        min: finite[0],
        max: finite[finite.len().saturating_sub(1)],
    };
    let bin_count = if (range.max - range.min) <= 0.0 {
        1
    } else {
        spec.max_bins
    };
    let mut counts = alloc::vec![0_u64; u32_to_usize(bin_count)];
    for &val in &finite {
        let idx = bin_index_u32(val, range, bin_count);
        counts[u32_to_usize(idx)] = counts[u32_to_usize(idx)].saturating_add(1);
    }
    let bins = build_histogram_bins(range, bin_count, &counts);
    debug_assert_eq!(bins.iter().map(|b| b.count).sum::<u64>(), valid_rows);
    debug_assert!(bins.len() <= u32_to_usize(spec.max_bins));
    Ok(ChartAggregationResult {
        spec: spec.clone(),
        total_rows,
        valid_rows,
        downsampled: false,
        series: ChartDataSeries::Histogram { bins },
    })
}

fn build_histogram_bins(range: AxisRange, bin_count: u32, counts: &[u64]) -> Vec<HistogramBin> {
    debug_assert_eq!(counts.len(), u32_to_usize(bin_count));
    let span = range.max - range.min;
    let width = if span <= 0.0 {
        1.0
    } else {
        span / f64::from(bin_count)
    };
    let mut bins = Vec::with_capacity(counts.len());
    for idx in 0..bin_count {
        let bin_start = range.min + width * f64::from(idx);
        let bin_end = if idx.saturating_add(1) == bin_count && span > 0.0 {
            range.max
        } else {
            range.min + width * f64::from(idx.saturating_add(1))
        };
        bins.push(HistogramBin {
            bin_start,
            bin_end,
            count: counts[u32_to_usize(idx)],
        });
    }
    debug_assert_eq!(bins.len(), counts.len());
    bins
}

/// Aggregate `(category, value)` pairs into deterministic sorted bar entries.
pub fn aggregate_bar(
    spec: &ChartSpec,
    rows: &[(&str, f64)],
) -> Result<ChartAggregationResult, String> {
    validate_chart_spec(spec)?;
    if spec.kind != ChartKind::Bar {
        return Err("aggregate_bar requires ChartKind::Bar".to_string());
    }
    let total_rows = count_u64(rows.len());
    let mut totals: BTreeMap<String, (f64, u64)> = BTreeMap::new();
    let mut valid_rows: u64 = 0;
    for &(category, val) in rows {
        if !val.is_finite() {
            continue;
        }
        valid_rows = valid_rows.saturating_add(1);
        let key = if category.trim().is_empty() {
            "(empty)".to_string()
        } else {
            category.trim().to_string()
        };
        let entry = totals.entry(key).or_insert((0.0, 0));
        entry.0 += val;
        entry.1 = entry.1.saturating_add(1);
    }
    let max_entries = u32_to_usize(spec.max_bins);
    let is_downsampled = totals.len() > max_entries;
    let entries: Vec<BarEntry> = totals
        .into_iter()
        .take(max_entries)
        .map(|(category, (value, count))| BarEntry {
            category,
            value,
            count,
        })
        .collect();
    debug_assert!(entries.len() <= max_entries);
    debug_assert!(valid_rows <= total_rows);
    Ok(ChartAggregationResult {
        spec: spec.clone(),
        total_rows,
        valid_rows,
        downsampled: is_downsampled,
        series: ChartDataSeries::Bar { entries },
    })
}

/// Aggregate finite `(x, y)` points into a deterministic 2D binned heatmap grid.
pub fn aggregate_heatmap(
    spec: &ChartSpec,
    points: &[(f64, f64)],
) -> Result<ChartAggregationResult, String> {
    validate_chart_spec(spec)?;
    if spec.kind != ChartKind::Heatmap {
        return Err("aggregate_heatmap requires ChartKind::Heatmap".to_string());
    }
    let total_rows = count_u64(points.len());
    let finite: Vec<(f64, f64)> = points
        .iter()
        .copied()
        .filter(|(x, y)| x.is_finite() && y.is_finite())
        .collect();
    let valid_rows = count_u64(finite.len());
    if finite.is_empty() {
        return Ok(ChartAggregationResult {
            spec: spec.clone(),
            total_rows,
            valid_rows: 0,
            downsampled: false,
            series: ChartDataSeries::Heatmap {
                cells: Vec::new(),
                x_bins: 0,
                y_bins: 0,
            },
        });
    }
    let xs: Vec<f64> = finite.iter().map(|(x, _)| *x).collect();
    let ys: Vec<f64> = finite.iter().map(|(_, y)| *y).collect();
    let x_range = min_max_finite(&xs);
    let y_range = min_max_finite(&ys);
    let x_bins = if (x_range.max - x_range.min) <= 0.0 {
        1
    } else {
        spec.max_bins
    };
    let y_bins = if (y_range.max - y_range.min) <= 0.0 {
        1
    } else {
        spec.max_bins
    };
    let cells = build_heatmap_cells(
        &finite,
        HeatmapBounds {
            x_range,
            y_range,
            x_bins,
            y_bins,
        },
    );
    debug_assert_eq!(cells.iter().map(|c| c.count).sum::<u64>(), valid_rows);
    debug_assert!(x_bins <= spec.max_bins && y_bins <= spec.max_bins);
    Ok(ChartAggregationResult {
        spec: spec.clone(),
        total_rows,
        valid_rows,
        downsampled: false,
        series: ChartDataSeries::Heatmap {
            cells,
            x_bins,
            y_bins,
        },
    })
}

struct HeatmapBounds {
    x_range: AxisRange,
    y_range: AxisRange,
    x_bins: u32,
    y_bins: u32,
}

fn build_heatmap_cells(finite: &[(f64, f64)], bounds: HeatmapBounds) -> Vec<HeatmapCell> {
    debug_assert!(bounds.x_bins >= 1 && bounds.y_bins >= 1);
    let mut grid: BTreeMap<(u32, u32), u64> = BTreeMap::new();
    for &(x, y) in finite {
        let xb = bin_index_u32(x, bounds.x_range, bounds.x_bins);
        let yb = bin_index_u32(y, bounds.y_range, bounds.y_bins);
        let entry = grid.entry((xb, yb)).or_insert(0);
        *entry = entry.saturating_add(1);
    }
    let x_span = bounds.x_range.max - bounds.x_range.min;
    let y_span = bounds.y_range.max - bounds.y_range.min;
    let x_width = if x_span <= 0.0 {
        1.0
    } else {
        x_span / f64::from(bounds.x_bins)
    };
    let y_width = if y_span <= 0.0 {
        1.0
    } else {
        y_span / f64::from(bounds.y_bins)
    };
    let mut cells = Vec::with_capacity(grid.len());
    for ((x_bin, y_bin), count) in grid {
        let x_start = bounds.x_range.min + x_width * f64::from(x_bin);
        let x_end = if x_bin.saturating_add(1) == bounds.x_bins && x_span > 0.0 {
            bounds.x_range.max
        } else {
            bounds.x_range.min + x_width * f64::from(x_bin.saturating_add(1))
        };
        let y_start = bounds.y_range.min + y_width * f64::from(y_bin);
        let y_end = if y_bin.saturating_add(1) == bounds.y_bins && y_span > 0.0 {
            bounds.y_range.max
        } else {
            bounds.y_range.min + y_width * f64::from(y_bin.saturating_add(1))
        };
        cells.push(HeatmapCell {
            x_bin,
            y_bin,
            x_start,
            x_end,
            y_start,
            y_end,
            count,
        });
    }
    debug_assert_ne!(cells.len(), 0);
    cells
}
