//! BoxPlot and 2D Heatmap deterministic SVG mark renderers.

const MAX_MATRIX_MARKS: usize = 512;
const ZERO_F64: f64 = 0.0;
const ONE_F64: f64 = 1.0;
const HALF_F64: f64 = 0.5;
const BOX_WIDTH_RATIO: f64 = 0.5;
const MIN_HEATMAP_ALPHA: f64 = 0.15;
const HEATMAP_ALPHA_SPAN: f64 = 0.85;

pub(super) fn render_boxplot_body(
    buf: &mut super::render::MarkupBuf,
    groups: &[super::model::BoxPlotGroup],
    bounds: super::render::PlotBounds,
) {
    debug_assert!(bounds.plot_w > ZERO_F64);
    debug_assert!(bounds.plot_h > ZERO_F64);
    let visible = groups.len().min(MAX_MATRIX_MARKS);
    if visible == 0 {
        super::render::write_empty_notice(buf, bounds);
        return;
    }
    let Some(range) = boxplot_extents(groups, visible) else {
        super::render::write_empty_notice(buf, bounds);
        return;
    };
    let y_scale = super::render::AxisScale {
        domain_min: range.min,
        domain_max: range.max,
        range_origin: bounds.top,
        range_span: bounds.plot_h,
    };
    let slot_w = bounds.plot_w / super::render::usize_to_f64(visible);
    let box_w = (slot_w * BOX_WIDTH_RATIO).max(ONE_F64);
    let half_box = box_w * HALF_F64;

    for (idx, group) in groups.iter().take(visible).enumerate() {
        let cx = bounds.left + (super::render::usize_to_f64(idx) + HALF_F64) * slot_w;
        let y_min = super::render::map_linear_inverted(group.min, y_scale);
        let y_q1 = super::render::map_linear_inverted(group.q1, y_scale);
        let y_med = super::render::map_linear_inverted(group.median, y_scale);
        let y_q3 = super::render::map_linear_inverted(group.q3, y_scale);
        let y_max = super::render::map_linear_inverted(group.max, y_scale);
        let box_top = y_q3.min(y_q1);
        let box_h = (y_q1 - y_q3).abs().max(ONE_F64);
        let box_left = cx - half_box;
        let box_right = cx + half_box;
        buf.write_fmt_args(format_args!(
            "<line x1=\"{cx:.2}\" y1=\"{y_min:.2}\" x2=\"{cx:.2}\" y2=\"{y_max:.2}\" stroke=\"#94a3b8\" stroke-width=\"1.5\"/>"
        ));
        buf.write_fmt_args(format_args!(
            "<rect x=\"{box_left:.2}\" y=\"{box_top:.2}\" width=\"{box_w:.2}\" height=\"{box_h:.2}\" fill=\"#0ea5e9\" fill-opacity=\"0.35\" stroke=\"#38bdf8\" stroke-width=\"1.5\" data-boxplot-group=\"{idx}\"/>"
        ));
        buf.write_fmt_args(format_args!(
            "<line x1=\"{box_left:.2}\" y1=\"{y_med:.2}\" x2=\"{box_right:.2}\" y2=\"{y_med:.2}\" stroke=\"#f8fafc\" stroke-width=\"2\"/>"
        ));
    }
}

pub(super) fn render_heatmap_body(
    buf: &mut super::render::MarkupBuf,
    cells: &[super::model::HeatmapCell],
    bounds: super::render::PlotBounds,
) {
    debug_assert!(bounds.plot_w > ZERO_F64);
    debug_assert!(bounds.plot_h > ZERO_F64);
    let visible = cells.len().min(MAX_MATRIX_MARKS);
    if visible == 0 {
        super::render::write_empty_notice(buf, bounds);
        return;
    }
    let (x_labels, y_labels) = collect_heatmap_axes(cells, visible);
    if x_labels.is_empty() || y_labels.is_empty() {
        super::render::write_empty_notice(buf, bounds);
        return;
    }
    let range = heatmap_value_extents(cells, visible);
    let cell_w = bounds.plot_w / super::render::usize_to_f64(x_labels.len());
    let cell_h = bounds.plot_h / super::render::usize_to_f64(y_labels.len());

    for (idx, cell) in cells.iter().take(visible).enumerate() {
        let Some(xi) = x_labels.iter().position(|label| label == &cell.x_label) else {
            continue;
        };
        let Some(yi) = y_labels.iter().position(|label| label == &cell.y_label) else {
            continue;
        };
        let x = bounds.left + super::render::usize_to_f64(xi) * cell_w;
        let y = bounds.top + super::render::usize_to_f64(yi) * cell_h;
        let norm = normalize_intensity(cell.value, range);
        let alpha = MIN_HEATMAP_ALPHA + norm * HEATMAP_ALPHA_SPAN;
        buf.write_fmt_args(format_args!(
            "<rect x=\"{x:.2}\" y=\"{y:.2}\" width=\"{cell_w:.2}\" height=\"{cell_h:.2}\" fill=\"#38bdf8\" fill-opacity=\"{alpha:.2}\" stroke=\"#1e293b\" stroke-width=\"0.5\" data-heatmap-cell=\"{idx}\"/>"
        ));
    }
}

fn boxplot_extents(
    groups: &[super::model::BoxPlotGroup],
    visible: usize,
) -> Option<super::model::NumericRange> {
    let mut min_v = f64::INFINITY;
    let mut max_v = f64::NEG_INFINITY;
    let mut has_finite = false;
    for group in groups.iter().take(visible) {
        if !group.min.is_finite() || !group.max.is_finite() {
            continue;
        }
        has_finite = true;
        min_v = min_v.min(group.min);
        max_v = max_v.max(group.max);
    }
    if has_finite {
        Some(super::model::NumericRange {
            min: min_v,
            max: max_v,
        })
    } else {
        None
    }
}

fn collect_heatmap_axes(
    cells: &[super::model::HeatmapCell],
    visible: usize,
) -> (Vec<String>, Vec<String>) {
    let mut x_set = std::collections::BTreeSet::new();
    let mut y_set = std::collections::BTreeSet::new();
    for cell in cells.iter().take(visible) {
        x_set.insert(cell.x_label.clone());
        y_set.insert(cell.y_label.clone());
    }
    (x_set.into_iter().collect(), y_set.into_iter().collect())
}

fn heatmap_value_extents(
    cells: &[super::model::HeatmapCell],
    visible: usize,
) -> super::model::NumericRange {
    let mut min_v = f64::INFINITY;
    let mut max_v = f64::NEG_INFINITY;
    for cell in cells.iter().take(visible) {
        if cell.value.is_finite() {
            min_v = min_v.min(cell.value);
            max_v = max_v.max(cell.value);
        }
    }
    if !min_v.is_finite() || !max_v.is_finite() {
        super::model::NumericRange {
            min: ZERO_F64,
            max: ONE_F64,
        }
    } else {
        super::model::NumericRange {
            min: min_v,
            max: max_v,
        }
    }
}

const fn normalize_intensity(value: f64, range: super::model::NumericRange) -> f64 {
    if !value.is_finite() {
        return ZERO_F64;
    }
    let span = range.max - range.min;
    if span > ZERO_F64 {
        let ratio = (value - range.min) / span;
        if ratio < ZERO_F64 {
            ZERO_F64
        } else if ratio > ONE_F64 {
            ONE_F64
        } else {
            ratio
        }
    } else {
        ONE_F64
    }
}
