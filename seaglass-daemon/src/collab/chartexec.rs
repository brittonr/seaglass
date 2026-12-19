//! 6-type chart aggregation entrypoint plus line, scatter, and box-plot Polars aggregators.

/// Aggregate a decoded Polars `DataFrame` according to `spec` and optional cross-filter `brush`.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "closed 6-type chart aggregation dispatch"
    )
)]
pub fn aggregate_chart_dataframe(
    spec: &super::chartdto::ChartSpec,
    dataframe: &polars::frame::DataFrame,
    brush: Option<&super::chartdto::ChartBrushSelection>,
) -> Result<super::chartdto::ChartAggregationResult, String> {
    super::charts::validate_chart_spec(spec)?;
    debug_assert_ne!(spec.x_column, "");
    debug_assert!(spec.max_bins >= 1);
    let row_indices = select_matching_rows(dataframe, brush)?;
    let total_rows = crate::workbench::codec::count_u64(row_indices.len());
    match spec.kind {
        super::chartdto::ChartKind::Histogram => {
            super::chartbins::run_histogram(spec, dataframe, &row_indices, total_rows)
        }
        super::chartdto::ChartKind::Bar => {
            super::chartbins::run_bar(spec, dataframe, &row_indices, total_rows)
        }
        super::chartdto::ChartKind::Line | super::chartdto::ChartKind::Scatter => {
            run_xy_series(spec, dataframe, &row_indices, total_rows)
        }
        super::chartdto::ChartKind::BoxPlot => {
            run_boxplot(spec, dataframe, &row_indices, total_rows)
        }
        super::chartdto::ChartKind::Heatmap => {
            super::chartbins::run_heatmap(spec, dataframe, &row_indices, total_rows)
        }
    }
}

fn select_matching_rows(
    df: &polars::frame::DataFrame,
    brush: Option<&super::chartdto::ChartBrushSelection>,
) -> Result<Vec<usize>, String> {
    let height = df.height();
    let Some(active) = brush else {
        return Ok((0..height).collect());
    };
    let col = df
        .column(&active.column)
        .map_err(|_| format!("brush column '{}' not found in dataset", active.column))?;
    let mut kept = Vec::with_capacity(height);
    for row in 0..height {
        let cell = col.get(row).ok();
        let is_num_ok = match (active.min_value, active.max_value) {
            (None, None) => true,
            (min_v, max_v) => cell
                .as_ref()
                .and_then(super::chartmath::any_value_to_f64)
                .is_some_and(|val| {
                    val.is_finite()
                        && min_v.is_none_or(|lo| val >= lo)
                        && max_v.is_none_or(|hi| val <= hi)
                }),
        };
        let is_cat_ok = if active.categories.is_empty() {
            true
        } else {
            let text = cell
                .as_ref()
                .map(super::chartmath::any_value_to_label)
                .unwrap_or_default();
            active.categories.iter().any(|c| c.trim() == text.trim())
        };
        if is_num_ok && is_cat_ok {
            kept.push(row);
        }
    }
    debug_assert!(kept.len() <= height);
    Ok(kept)
}

fn run_xy_series(
    spec: &super::chartdto::ChartSpec,
    df: &polars::frame::DataFrame,
    rows: &[usize],
    total_rows: u64,
) -> Result<super::chartdto::ChartAggregationResult, String> {
    debug_assert!(spec.max_points >= 1);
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
                pts.push(super::chartdto::ChartPoint {
                    x: xv,
                    y: yv,
                    label: None,
                });
            }
        }
    }
    pts.sort_by(|a, b| a.x.total_cmp(&b.x).then_with(|| a.y.total_cmp(&b.y)));
    let valid_rows = crate::workbench::codec::count_u64(pts.len());
    let cap = crate::workbench::codec::u32_to_usize(spec.max_points);
    let is_downsampled = pts.len() > cap;
    let out = super::chartmath::downsample_lttb(&pts, spec.max_points);
    debug_assert!(out.len() <= cap);
    let series = if spec.kind == super::chartdto::ChartKind::Line {
        super::chartdto::ChartDataSeries::Line { points: out }
    } else {
        super::chartdto::ChartDataSeries::Scatter { points: out }
    };
    Ok(super::chartdto::ChartAggregationResult {
        spec: spec.clone(),
        total_rows,
        valid_rows,
        downsampled: is_downsampled,
        series,
    })
}

fn run_boxplot(
    spec: &super::chartdto::ChartSpec,
    df: &polars::frame::DataFrame,
    rows: &[usize],
    total_rows: u64,
) -> Result<super::chartdto::ChartAggregationResult, String> {
    debug_assert!(spec.max_bins >= 1);
    let group_name = spec.group_column.as_deref().unwrap_or(&spec.x_column);
    let val_name = spec.y_column.as_deref().unwrap_or(&spec.x_column);
    let g_col = df
        .column(group_name)
        .map_err(|_| format!("column '{group_name}' not found"))?;
    let v_col = df
        .column(val_name)
        .map_err(|_| format!("column '{val_name}' not found"))?;
    let mut grouped: std::collections::BTreeMap<String, Vec<f64>> =
        std::collections::BTreeMap::new();
    let mut valid_rows: u64 = 0;
    for &idx in rows {
        let Some(val) = v_col
            .get(idx)
            .ok()
            .and_then(|v| super::chartmath::any_value_to_f64(&v))
        else {
            continue;
        };
        if !val.is_finite() {
            continue;
        }
        valid_rows = valid_rows.saturating_add(1);
        let raw_g = g_col
            .get(idx)
            .ok()
            .map(|v| super::chartmath::any_value_to_label(&v))
            .unwrap_or_default();
        let key = if raw_g.trim().is_empty() {
            "all".to_string()
        } else {
            raw_g.trim().to_string()
        };
        grouped.entry(key).or_default().push(val);
    }
    let cap = crate::workbench::codec::u32_to_usize(spec.max_bins);
    let is_downsampled = grouped.len() > cap;
    let mut groups = Vec::with_capacity(grouped.len().min(cap));
    for (group, mut vals) in grouped.into_iter().take(cap) {
        vals.sort_by(f64::total_cmp);
        if vals.is_empty() {
            continue;
        }
        groups.push(super::chartdto::BoxPlotQuantiles {
            group,
            count: crate::workbench::codec::count_u64(vals.len()),
            min: vals[0],
            q1: super::chartmath::quantile_sorted(&vals, 0.25),
            median: super::chartmath::quantile_sorted(&vals, 0.50),
            q3: super::chartmath::quantile_sorted(&vals, 0.75),
            max: vals[vals.len().saturating_sub(1)],
        });
    }
    debug_assert!(groups.len() <= cap);
    Ok(super::chartdto::ChartAggregationResult {
        spec: spec.clone(),
        total_rows,
        valid_rows,
        downsampled: is_downsampled,
        series: super::chartdto::ChartDataSeries::BoxPlot { groups },
    })
}
