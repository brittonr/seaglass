//! Polars histogram, bar rollup, and 2D heatmap chart aggregators.

pub(crate) fn run_histogram(
    spec: &super::chartdto::ChartSpec,
    df: &polars::frame::DataFrame,
    rows: &[usize],
    total_rows: u64,
) -> Result<super::chartdto::ChartAggregationResult, String> {
    debug_assert!(spec.max_bins >= 1);
    let col = df
        .column(&spec.x_column)
        .map_err(|_| format!("column '{}' not found", spec.x_column))?;
    let mut vals: Vec<f64> = rows
        .iter()
        .filter_map(|&idx| {
            col.get(idx)
                .ok()
                .and_then(|v| super::chartmath::any_value_to_f64(&v))
        })
        .filter(|v| v.is_finite())
        .collect();
    vals.sort_by(f64::total_cmp);
    let valid_rows = crate::workbench::codec::count_u64(vals.len());
    if vals.is_empty() {
        return Ok(super::chartdto::ChartAggregationResult {
            spec: spec.clone(),
            total_rows,
            valid_rows: 0,
            downsampled: false,
            series: super::chartdto::ChartDataSeries::Histogram { bins: Vec::new() },
        });
    }
    let range = super::chartmath::AxisRange {
        min: vals[0],
        max: vals[vals.len().saturating_sub(1)],
    };
    let bin_count = if (range.max - range.min) <= 0.0 {
        1
    } else {
        spec.max_bins
    };
    let mut counts = vec![0_u64; crate::workbench::codec::u32_to_usize(bin_count)];
    for &v in &vals {
        let b = crate::workbench::codec::u32_to_usize(super::chartmath::bin_index_u32(
            v, range, bin_count,
        ));
        counts[b] = counts[b].saturating_add(1);
    }
    let span = range.max - range.min;
    let width = super::chartmath::axis_width(range, bin_count);
    let bins: Vec<super::chartdto::HistogramBin> = (0..bin_count)
        .map(|i| super::chartdto::HistogramBin {
            bin_start: range.min + width * f64::from(i),
            bin_end: if i.saturating_add(1) == bin_count && span > 0.0 {
                range.max
            } else {
                range.min + width * f64::from(i.saturating_add(1))
            },
            count: counts[crate::workbench::codec::u32_to_usize(i)],
        })
        .collect();
    debug_assert_eq!(bins.iter().map(|b| b.count).sum::<u64>(), valid_rows);
    Ok(super::chartdto::ChartAggregationResult {
        spec: spec.clone(),
        total_rows,
        valid_rows,
        downsampled: false,
        series: super::chartdto::ChartDataSeries::Histogram { bins },
    })
}

pub(crate) fn run_bar(
    spec: &super::chartdto::ChartSpec,
    df: &polars::frame::DataFrame,
    rows: &[usize],
    total_rows: u64,
) -> Result<super::chartdto::ChartAggregationResult, String> {
    debug_assert!(spec.max_bins >= 1);
    let x_col = df
        .column(&spec.x_column)
        .map_err(|_| format!("column '{}' not found", spec.x_column))?;
    let y_col = match spec.y_column.as_deref() {
        Some(name) => Some(
            df.column(name)
                .map_err(|_| format!("column '{name}' not found"))?,
        ),
        None => None,
    };
    let mut totals: std::collections::BTreeMap<String, (f64, u64)> =
        std::collections::BTreeMap::new();
    let mut valid_rows: u64 = 0;
    for &idx in rows {
        let cat = x_col
            .get(idx)
            .ok()
            .map(|v| super::chartmath::any_value_to_label(&v))
            .unwrap_or_default();
        let val = match y_col {
            Some(col) => match col
                .get(idx)
                .ok()
                .and_then(|v| super::chartmath::any_value_to_f64(&v))
            {
                Some(v) if v.is_finite() => v,
                Some(_) | None => continue,
            },
            None => 1.0,
        };
        valid_rows = valid_rows.saturating_add(1);
        let key = if cat.trim().is_empty() {
            "(empty)".to_string()
        } else {
            cat.trim().to_string()
        };
        let entry = totals.entry(key).or_insert((0.0, 0));
        entry.0 += val;
        entry.1 = entry.1.saturating_add(1);
    }
    let cap = crate::workbench::codec::u32_to_usize(spec.max_bins);
    let is_downsampled = totals.len() > cap;
    let entries: Vec<super::chartdto::BarEntry> = totals
        .into_iter()
        .take(cap)
        .map(|(category, (value, count))| super::chartdto::BarEntry {
            category,
            value,
            count,
        })
        .collect();
    debug_assert!(entries.len() <= cap);
    Ok(super::chartdto::ChartAggregationResult {
        spec: spec.clone(),
        total_rows,
        valid_rows,
        downsampled: is_downsampled,
        series: super::chartdto::ChartDataSeries::Bar { entries },
    })
}

pub(crate) fn run_heatmap(
    spec: &super::chartdto::ChartSpec,
    df: &polars::frame::DataFrame,
    rows: &[usize],
    total_rows: u64,
) -> Result<super::chartdto::ChartAggregationResult, String> {
    debug_assert!(spec.max_bins >= 1);
    let x_col = df
        .column(&spec.x_column)
        .map_err(|_| format!("column '{}' not found", spec.x_column))?;
    let y_name = spec.y_column.as_deref().unwrap_or(&spec.x_column);
    let y_col = df
        .column(y_name)
        .map_err(|_| format!("column '{y_name}' not found"))?;
    let mut pts = Vec::with_capacity(rows.len());
    for &idx in rows {
        let x = x_col
            .get(idx)
            .ok()
            .and_then(|v| super::chartmath::any_value_to_f64(&v));
        let y = y_col
            .get(idx)
            .ok()
            .and_then(|v| super::chartmath::any_value_to_f64(&v));
        if let (Some(xv), Some(yv)) = (x, y) {
            if xv.is_finite() && yv.is_finite() {
                pts.push((xv, yv));
            }
        }
    }
    let valid_rows = crate::workbench::codec::count_u64(pts.len());
    let series = if pts.is_empty() {
        super::chartdto::ChartDataSeries::Heatmap {
            cells: Vec::new(),
            x_bins: 0,
            y_bins: 0,
        }
    } else {
        build_heatmap_series(&pts, spec.max_bins)
    };
    debug_assert!(valid_rows <= total_rows);
    Ok(super::chartdto::ChartAggregationResult {
        spec: spec.clone(),
        total_rows,
        valid_rows,
        downsampled: false,
        series,
    })
}

fn build_heatmap_series(pts: &[(f64, f64)], max_bins: u32) -> super::chartdto::ChartDataSeries {
    debug_assert_ne!(pts.len(), 0);
    let x_range = super::chartmath::min_max_pair(pts, true);
    let y_range = super::chartmath::min_max_pair(pts, false);
    let x_bins = if (x_range.max - x_range.min) <= 0.0 {
        1
    } else {
        max_bins
    };
    let y_bins = if (y_range.max - y_range.min) <= 0.0 {
        1
    } else {
        max_bins
    };
    let mut grid: std::collections::BTreeMap<(u32, u32), u64> = std::collections::BTreeMap::new();
    for &(xv, yv) in pts {
        let xb = super::chartmath::bin_index_u32(xv, x_range, x_bins);
        let yb = super::chartmath::bin_index_u32(yv, y_range, y_bins);
        let entry = grid.entry((xb, yb)).or_insert(0);
        *entry = entry.saturating_add(1);
    }
    let x_w = super::chartmath::axis_width(x_range, x_bins);
    let y_w = super::chartmath::axis_width(y_range, y_bins);
    let cells: Vec<super::chartdto::HeatmapCell> = grid
        .into_iter()
        .map(|((xb, yb), count)| super::chartdto::HeatmapCell {
            x_bin: xb,
            y_bin: yb,
            x_start: x_range.min + x_w * f64::from(xb),
            x_end: x_range.min + x_w * f64::from(xb.saturating_add(1)),
            y_start: y_range.min + y_w * f64::from(yb),
            y_end: y_range.min + y_w * f64::from(yb.saturating_add(1)),
            count,
        })
        .collect();
    debug_assert_ne!(cells.len(), 0);
    super::chartdto::ChartDataSeries::Heatmap {
        cells,
        x_bins,
        y_bins,
    }
}
