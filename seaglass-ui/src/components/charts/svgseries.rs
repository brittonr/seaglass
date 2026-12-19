//! SVG mark renderers for Histogram, Bar, Line, Scatter, and interactive brush overlays.

const ZERO_F64: f64 = 0.0;
const ONE_F64: f64 = 1.0;
const HALF_F64: f64 = 0.5;
const BAR_GAP_RATIO: f64 = 0.15;
const POINT_RADIUS_PX: f64 = 3.5;
const MAX_SVG_MARKS: usize = 1024;

pub(super) fn render_bars_body(
    buf: &mut super::render::MarkupBuf,
    bins: &[super::model::ChartBin],
    brush: Option<&super::model::ChartBrushState>,
    bounds: super::render::PlotBounds,
) {
    debug_assert!(bounds.plot_w > ZERO_F64);
    debug_assert!(bounds.plot_h > ZERO_F64);
    let visible_len = bins.len().min(MAX_SVG_MARKS);
    if visible_len == 0 {
        super::render::write_empty_notice(buf, bounds);
        return;
    }
    let max_count = bins
        .iter()
        .take(visible_len)
        .map(|bin| bin.count)
        .max()
        .unwrap_or(0)
        .max(1);
    let max_y = super::render::u64_to_f64(max_count);
    let slot_w = bounds.plot_w / super::render::usize_to_f64(visible_len);
    let bar_w = (slot_w * (ONE_F64 - BAR_GAP_RATIO)).max(ONE_F64);
    let gap_half = (slot_w - bar_w) * HALF_F64;

    for (idx, bin) in bins.iter().take(visible_len).enumerate() {
        let ratio = if max_y > ZERO_F64 {
            super::render::u64_to_f64(bin.count) / max_y
        } else {
            ZERO_F64
        };
        let bar_h = (ratio * bounds.plot_h).max(ONE_F64);
        let x = bounds.left + super::render::usize_to_f64(idx) * slot_w + gap_half;
        let y = bounds.bottom() - bar_h;
        let is_selected = is_bin_selected(bin, brush);
        let fill = if is_selected { "#38bdf8" } else { "#475569" };
        buf.write_fmt_args(format_args!(
            "<rect x=\"{x:.2}\" y=\"{y:.2}\" width=\"{bar_w:.2}\" height=\"{bar_h:.2}\" fill=\"{fill}\" data-bin-index=\"{idx}\" data-selected=\"{is_selected}\"/>"
        ));
    }
}

pub(super) fn render_line_body(
    buf: &mut super::render::MarkupBuf,
    points: &[super::model::ChartPoint],
    brush: Option<&super::model::ChartBrushState>,
    bounds: super::render::PlotBounds,
) {
    debug_assert!(bounds.plot_w > ZERO_F64);
    debug_assert!(bounds.plot_h > ZERO_F64);
    let Some(extents) = point_extents(points) else {
        super::render::write_empty_notice(buf, bounds);
        return;
    };
    let x_scale = super::render::AxisScale {
        domain_min: extents.min_x,
        domain_max: extents.max_x,
        range_origin: bounds.left,
        range_span: bounds.plot_w,
    };
    let y_scale = super::render::AxisScale {
        domain_min: extents.min_y,
        domain_max: extents.max_y,
        range_origin: bounds.top,
        range_span: bounds.plot_h,
    };
    render_brush_overlay(buf, brush, x_scale, bounds);
    buf.push_str("<polyline fill=\"none\" stroke=\"#38bdf8\" stroke-width=\"2\" points=\"");
    for (idx, point) in points.iter().take(MAX_SVG_MARKS).enumerate() {
        if idx > 0 {
            buf.push_char(' ');
        }
        let sx = super::render::map_linear(point.x, x_scale);
        let sy = super::render::map_linear_inverted(point.y, y_scale);
        buf.write_fmt_args(format_args!("{sx:.2},{sy:.2}"));
    }
    buf.push_str("\"/>");
}

pub(super) fn render_scatter_body(
    buf: &mut super::render::MarkupBuf,
    points: &[super::model::ChartPoint],
    brush: Option<&super::model::ChartBrushState>,
    bounds: super::render::PlotBounds,
) {
    debug_assert!(bounds.plot_w > ZERO_F64);
    debug_assert!(bounds.plot_h > ZERO_F64);
    let Some(extents) = point_extents(points) else {
        super::render::write_empty_notice(buf, bounds);
        return;
    };
    let x_scale = super::render::AxisScale {
        domain_min: extents.min_x,
        domain_max: extents.max_x,
        range_origin: bounds.left,
        range_span: bounds.plot_w,
    };
    let y_scale = super::render::AxisScale {
        domain_min: extents.min_y,
        domain_max: extents.max_y,
        range_origin: bounds.top,
        range_span: bounds.plot_h,
    };
    render_brush_overlay(buf, brush, x_scale, bounds);
    for (idx, point) in points.iter().take(MAX_SVG_MARKS).enumerate() {
        let sx = super::render::map_linear(point.x, x_scale);
        let sy = super::render::map_linear_inverted(point.y, y_scale);
        let is_selected = brush.is_none_or(|state| state.matches_numeric(point.x));
        let fill = if is_selected { "#22d3ee" } else { "#64748b" };
        buf.write_fmt_args(format_args!(
            "<circle cx=\"{sx:.2}\" cy=\"{sy:.2}\" r=\"{POINT_RADIUS_PX:.1}\" fill=\"{fill}\" data-point-index=\"{idx}\" data-selected=\"{is_selected}\"/>"
        ));
    }
}

#[derive(Debug, Clone, Copy)]
struct PointExtents {
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
}

fn render_brush_overlay(
    buf: &mut super::render::MarkupBuf,
    brush: Option<&super::model::ChartBrushState>,
    x_scale: super::render::AxisScale,
    bounds: super::render::PlotBounds,
) {
    debug_assert!(bounds.plot_w > ZERO_F64);
    debug_assert!(bounds.plot_h > ZERO_F64);
    let Some(state) = brush else {
        return;
    };
    if !state.is_active {
        return;
    }
    let (Some(low), Some(high)) = (state.min_value, state.max_value) else {
        return;
    };
    let x1 = super::render::map_linear(low, x_scale).clamp(bounds.left, bounds.right());
    let x2 = super::render::map_linear(high, x_scale).clamp(bounds.left, bounds.right());
    let rect_x = x1.min(x2);
    let rect_w = (x2 - x1).abs().max(ONE_F64);
    buf.write_fmt_args(format_args!(
        "<rect class=\"chart-brush-overlay\" x=\"{rect_x:.2}\" y=\"{:.2}\" width=\"{rect_w:.2}\" height=\"{:.2}\" fill=\"#38bdf8\" fill-opacity=\"0.20\" stroke=\"#38bdf8\" stroke-dasharray=\"4 2\"/>",
        bounds.top, bounds.plot_h,
    ));
}

fn point_extents(points: &[super::model::ChartPoint]) -> Option<PointExtents> {
    debug_assert!(MAX_SVG_MARKS > 0);
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    let mut has_finite = false;
    for pt in points.iter().take(MAX_SVG_MARKS) {
        if !pt.x.is_finite() || !pt.y.is_finite() {
            continue;
        }
        has_finite = true;
        min_x = min_x.min(pt.x);
        max_x = max_x.max(pt.x);
        min_y = min_y.min(pt.y);
        max_y = max_y.max(pt.y);
    }
    debug_assert!(!has_finite || min_x <= max_x);
    if !has_finite {
        return None;
    }
    Some(PointExtents {
        min_x,
        max_x,
        min_y,
        max_y,
    })
}

fn is_bin_selected(
    bin: &super::model::ChartBin,
    brush: Option<&super::model::ChartBrushState>,
) -> bool {
    let Some(state) = brush else {
        return true;
    };
    if !state.is_active {
        return true;
    }
    if !state.categories.is_empty() {
        return state.matches_category(bin.label.as_str());
    }
    match (bin.lower_bound, bin.upper_bound) {
        (Some(low), Some(high)) => state.matches_numeric((low + high) * HALF_F64),
        _ => true,
    }
}
