//! Pure deterministic SVG chart viewport, axes, XML escaping, and dispatch.

/// Default chart SVG viewport width in pixels.
pub const DEFAULT_CHART_WIDTH_PX: u32 = 560;
/// Default chart SVG viewport height in pixels.
pub const DEFAULT_CHART_HEIGHT_PX: u32 = 280;
/// Default chart SVG inner plot padding in pixels.
pub const DEFAULT_CHART_PADDING_PX: u32 = 40;

const MIN_VIEWPORT_WIDTH_PX: u32 = 160;
const MIN_VIEWPORT_HEIGHT_PX: u32 = 120;
const MIN_PADDING_PX: u32 = 16;
const PAD_DIVISOR: u32 = 3;
const PAD_SIDES: u32 = 2;
const MARKUP_BUFFER_CAPACITY: usize = 2048;
const ZERO_F64: f64 = 0.0;
const HALF_F64: f64 = 0.5;
const TITLE_OFFSET_Y_PX: u32 = 20;
const AXIS_LABEL_OFFSET_PX: u32 = 12;
const NEG_ZERO_EPSILON: f64 = 0.005;
const MAX_SAFE_COUNT_U32: u32 = 1_000_000_000;

/// Pixel dimensions for deterministic SVG chart rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChartViewport {
    pub width_px: u32,
    pub height_px: u32,
    pub padding_px: u32,
}

impl Default for ChartViewport {
    fn default() -> Self {
        Self {
            width_px: DEFAULT_CHART_WIDTH_PX,
            height_px: DEFAULT_CHART_HEIGHT_PX,
            padding_px: DEFAULT_CHART_PADDING_PX,
        }
    }
}

impl ChartViewport {
    pub(super) fn plot_bounds(self) -> PlotBounds {
        let width_px = self.width_px.max(MIN_VIEWPORT_WIDTH_PX);
        let height_px = self.height_px.max(MIN_VIEWPORT_HEIGHT_PX);
        let max_pad = width_px.min(height_px) / PAD_DIVISOR;
        let pad_px = self
            .padding_px
            .clamp(MIN_PADDING_PX, max_pad.max(MIN_PADDING_PX));
        let inner_w = width_px
            .saturating_sub(pad_px.saturating_mul(PAD_SIDES))
            .max(1);
        let inner_h = height_px
            .saturating_sub(pad_px.saturating_mul(PAD_SIDES))
            .max(1);
        PlotBounds {
            width_px,
            height_px,
            left: f64::from(pad_px),
            top: f64::from(pad_px),
            plot_w: f64::from(inner_w),
            plot_h: f64::from(inner_h),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct PlotBounds {
    pub width_px: u32,
    pub height_px: u32,
    pub left: f64,
    pub top: f64,
    pub plot_w: f64,
    pub plot_h: f64,
}

impl PlotBounds {
    pub(super) const fn bottom(self) -> f64 {
        self.top + self.plot_h
    }

    pub(super) const fn right(self) -> f64 {
        self.left + self.plot_w
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct AxisScale {
    pub domain_min: f64,
    pub domain_max: f64,
    pub range_origin: f64,
    pub range_span: f64,
}

/// Preallocated markup writer avoiding `&mut String` params and discarded `fmt::Result`s.
pub(super) struct MarkupBuf {
    inner: String,
}

impl MarkupBuf {
    pub(super) fn with_capacity(cap: usize) -> Self {
        Self {
            inner: String::with_capacity(cap),
        }
    }

    pub(super) fn push_str(&mut self, text: &str) {
        self.inner.push_str(text);
    }

    pub(super) fn push_char(&mut self, ch: char) {
        self.inner.push(ch);
    }

    pub(super) fn write_fmt_args(&mut self, args: std::fmt::Arguments<'_>) {
        if std::fmt::Write::write_fmt(&mut self.inner, args).is_err() {
            debug_assert!(false, "writing to in-memory String cannot fail");
        }
    }

    pub(super) fn into_string(self) -> String {
        self.inner
    }
}

/// Render any of the 6 supported chart types into deterministic, XML-escaped SVG markup.
pub fn render_chart_svg(
    spec: &super::model::ChartSpec,
    series: &super::model::ChartSeriesData,
    brush: Option<&super::model::ChartBrushState>,
) -> String {
    render_chart_svg_with_viewport(spec, series, brush, ChartViewport::default())
}

/// Render any of the 6 supported chart types using explicit viewport dimensions.
pub fn render_chart_svg_with_viewport(
    spec: &super::model::ChartSpec,
    series: &super::model::ChartSeriesData,
    brush: Option<&super::model::ChartBrushState>,
    viewport: ChartViewport,
) -> String {
    let bounds = viewport.plot_bounds();
    debug_assert!(bounds.plot_w > ZERO_F64);
    debug_assert!(bounds.plot_h > ZERO_F64);
    let mut buf = MarkupBuf::with_capacity(MARKUP_BUFFER_CAPACITY);
    write_document_header(&mut buf, spec, bounds);
    write_axes(&mut buf, bounds);
    match spec.kind {
        super::model::ChartKind::Histogram | super::model::ChartKind::Bar => {
            super::svgseries::render_bars_body(&mut buf, &series.bins, brush, bounds);
        }
        super::model::ChartKind::Line => {
            super::svgseries::render_line_body(&mut buf, &series.points, brush, bounds);
        }
        super::model::ChartKind::Scatter => {
            super::svgseries::render_scatter_body(&mut buf, &series.points, brush, bounds);
        }
        super::model::ChartKind::BoxPlot => {
            super::svgmatrix::render_boxplot_body(&mut buf, &series.box_groups, bounds);
        }
        super::model::ChartKind::Heatmap => {
            super::svgmatrix::render_heatmap_body(&mut buf, &series.heatmap_cells, bounds);
        }
    }
    buf.push_str("</svg>");
    buf.into_string()
}

/// Escape text and attribute content for safe deterministic SVG XML embedding.
pub fn escape_xml_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ if ch.is_control() => {}
            _ => out.push(ch),
        }
    }
    out
}

pub(super) fn format_coord(value: f64) -> String {
    let safe = if value.is_finite() {
        if value.abs() < NEG_ZERO_EPSILON {
            ZERO_F64
        } else {
            value
        }
    } else {
        ZERO_F64
    };
    format!("{safe:.2}")
}

pub(super) fn usize_to_f64(count: usize) -> f64 {
    match u32::try_from(count) {
        Ok(val) => f64::from(val.min(MAX_SAFE_COUNT_U32)),
        Err(_) => f64::from(MAX_SAFE_COUNT_U32),
    }
}

pub(super) fn u64_to_f64(count: u64) -> f64 {
    match u32::try_from(count) {
        Ok(val) => f64::from(val.min(MAX_SAFE_COUNT_U32)),
        Err(_) => f64::from(MAX_SAFE_COUNT_U32),
    }
}

pub(super) const fn map_linear(val: f64, scale: AxisScale) -> f64 {
    let range = scale.domain_max - scale.domain_min;
    if range > ZERO_F64 {
        scale.range_origin + ((val - scale.domain_min) / range) * scale.range_span
    } else {
        scale.range_origin + scale.range_span * HALF_F64
    }
}

pub(super) const fn map_linear_inverted(val: f64, scale: AxisScale) -> f64 {
    let range = scale.domain_max - scale.domain_min;
    if range > ZERO_F64 {
        scale.range_origin + scale.range_span
            - ((val - scale.domain_min) / range) * scale.range_span
    } else {
        scale.range_origin + scale.range_span * HALF_F64
    }
}

pub(super) fn write_empty_notice(buf: &mut MarkupBuf, bounds: PlotBounds) {
    let cx = bounds.left + bounds.plot_w * HALF_F64;
    let cy = bounds.top + bounds.plot_h * HALF_F64;
    buf.write_fmt_args(format_args!(
        "<text x=\"{cx:.2}\" y=\"{cy:.2}\" text-anchor=\"middle\" fill=\"#94a3b8\" font-size=\"{AXIS_LABEL_OFFSET_PX}\" font-family=\"monospace\">No chart data</text>"
    ));
}

fn write_document_header(buf: &mut MarkupBuf, spec: &super::model::ChartSpec, bounds: PlotBounds) {
    debug_assert!(bounds.width_px >= MIN_VIEWPORT_WIDTH_PX);
    debug_assert!(bounds.height_px >= MIN_VIEWPORT_HEIGHT_PX);
    let title = if spec.title.trim().is_empty() {
        spec.kind.label()
    } else {
        spec.title.as_str()
    };
    let escaped_title = escape_xml_text(title);
    let kind_attr = spec.kind.vega_lite_mark();
    buf.write_fmt_args(format_args!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} {}\" width=\"{}\" height=\"{}\" data-chart-kind=\"{}\" role=\"img\" aria-label=\"{}\">",
        bounds.width_px,
        bounds.height_px,
        bounds.width_px,
        bounds.height_px,
        kind_attr,
        escaped_title,
    ));
    buf.write_fmt_args(format_args!(
        "<rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"var(--sg-surface, #11161d)\"/>",
        bounds.width_px, bounds.height_px,
    ));
    buf.write_fmt_args(format_args!(
        "<text x=\"{}\" y=\"{}\" fill=\"var(--sg-text, #e6edf3)\" font-size=\"12\" font-family=\"monospace\">{}</text>",
        format_coord(bounds.left),
        TITLE_OFFSET_Y_PX,
        escaped_title,
    ));
}

fn write_axes(buf: &mut MarkupBuf, bounds: PlotBounds) {
    let left = format_coord(bounds.left);
    let top = format_coord(bounds.top);
    let right = format_coord(bounds.right());
    let bottom = format_coord(bounds.bottom());
    buf.write_fmt_args(format_args!(
        "<line x1=\"{left}\" y1=\"{top}\" x2=\"{left}\" y2=\"{bottom}\" stroke=\"#4b5563\" stroke-width=\"1\"/>"
    ));
    buf.write_fmt_args(format_args!(
        "<line x1=\"{left}\" y1=\"{bottom}\" x2=\"{right}\" y2=\"{bottom}\" stroke=\"#4b5563\" stroke-width=\"1\"/>"
    ));
}
