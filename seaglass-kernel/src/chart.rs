//! Pure alloc-only 6-type reactive chart contract, deterministic aggregators,
//! Vega-Lite export, and brush-to-filter promotion.

pub mod bins;
pub mod brush;
pub mod math;
pub mod series;
pub mod types;
pub mod vegalite;

#[cfg(test)]
mod tests;

pub use bins::{aggregate_bar, aggregate_heatmap, aggregate_histogram};
pub use brush::{matches_brush_category, matches_brush_numeric, promote_brush_to_filter};
pub use series::{aggregate_boxplot, aggregate_line, aggregate_scatter, downsample_lttb};
pub use types::{
    validate_chart_spec, BarEntry, BoxPlotQuantiles, BrushFilterPromotion, ChartAggregationResult,
    ChartBrushSelection, ChartDataSeries, ChartKind, ChartPoint, ChartSpec, HeatmapCell,
    HistogramBin, DEFAULT_CHART_MAX_BINS, DEFAULT_CHART_MAX_POINTS, HARD_CHART_MAX_BINS,
    HARD_CHART_MAX_POINTS,
};
pub use vegalite::{VegaLiteEncoding, VegaLiteFieldDef, VegaLiteMark, VegaLiteSpec};
