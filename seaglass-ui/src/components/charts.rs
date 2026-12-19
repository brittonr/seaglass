//! Reactive 6-type chart renderer, brush cross-filtering, Vega-Lite export, and presence badges.

pub mod model;
pub mod render;
pub mod store;
pub mod svgmatrix;
pub mod svgseries;
pub mod vegalite;
pub mod view;

#[cfg(test)]
mod tests;

pub use model::{
    BoxPlotGroup, ChartBin, ChartBrushState, ChartKind, ChartPoint, ChartSeriesData, ChartSpec,
    HeatmapCell, NumericRange, PromotedFilterPredicate, DEFAULT_CHART_MAX_BINS,
    DEFAULT_CHART_MAX_POINTS,
};
pub use render::{
    escape_xml_text, render_chart_svg, render_chart_svg_with_viewport, ChartViewport,
    DEFAULT_CHART_HEIGHT_PX, DEFAULT_CHART_PADDING_PX, DEFAULT_CHART_WIDTH_PX,
};
pub use store::{
    sanitize_presence_badges, ChartStudioState, PresenceBadge, ShareTicketBadge,
    ShareTicketScopeView, MAX_PRESENCE_BADGES, MAX_PRESENCE_LABEL_CHARS,
};
pub use vegalite::{build_vega_lite_json, promote_brush_to_filter_predicate};
pub use view::{ReactiveChartPanel, ReactiveChartPanelProps};
