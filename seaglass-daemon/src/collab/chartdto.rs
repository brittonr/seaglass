//! Wire DTOs for `POST /charts/aggregate` aligned 1:1 with `seaglass_kernel::chart`.

/// Default histogram / heatmap bin count.
pub const DEFAULT_CHART_MAX_BINS: u32 = 24;
/// Hard cap on histogram / heatmap bins per axis.
pub const HARD_CHART_MAX_BINS: u32 = 256;
/// Default point cap for line / scatter downsampling.
pub const DEFAULT_CHART_MAX_POINTS: u32 = 500;
/// Hard cap on line / scatter points.
pub const HARD_CHART_MAX_POINTS: u32 = 10_000;

const fn default_none<T>() -> Option<T> {
    None
}

const fn default_empty_vec<T>() -> Vec<T> {
    Vec::new()
}

const fn default_max_bins() -> u32 {
    DEFAULT_CHART_MAX_BINS
}

const fn default_max_points() -> u32 {
    DEFAULT_CHART_MAX_POINTS
}

/// Six supported reactive chart types matching `seaglass_kernel::chart::ChartKind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChartKind {
    Histogram,
    Bar,
    Line,
    Scatter,
    BoxPlot,
    Heatmap,
}

impl ChartKind {
    /// Canonical lowercase snake_case label.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "closed 6-type chart kind contract"
        )
    )]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Histogram => "histogram",
            Self::Bar => "bar",
            Self::Line => "line",
            Self::Scatter => "scatter",
            Self::BoxPlot => "box_plot",
            Self::Heatmap => "heatmap",
        }
    }

    /// Vega-Lite v5 mark name for this chart type.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "closed 6-type chart kind contract"
        )
    )]
    pub const fn vega_lite_mark(self) -> &'static str {
        match self {
            Self::Histogram | Self::Bar => "bar",
            Self::Line => "line",
            Self::Scatter => "point",
            Self::BoxPlot => "boxplot",
            Self::Heatmap => "rect",
        }
    }
}

/// Declarative chart specification matching `seaglass_kernel::chart::ChartSpec`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ChartSpec {
    pub id: String,
    pub title: String,
    pub kind: ChartKind,
    pub x_column: String,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub y_column: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub group_column: Option<String>,
    #[serde(default = "default_max_bins")]
    pub max_bins: u32,
    #[serde(default = "default_max_points")]
    pub max_points: u32,
}

/// Interactive chart brush selection matching `seaglass_kernel::chart::ChartBrushSelection`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ChartBrushSelection {
    pub column: String,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub min_value: Option<f64>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub max_value: Option<f64>,
    #[serde(default = "default_empty_vec")]
    pub categories: Vec<String>,
}

/// Histogram bucket entry.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HistogramBin {
    pub bin_start: f64,
    pub bin_end: f64,
    pub count: u64,
}

/// Rolled-up bar chart category entry.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BarEntry {
    pub category: String,
    pub value: f64,
    pub count: u64,
}

/// `(x, y)` coordinate point for line or scatter charts.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ChartPoint {
    pub x: f64,
    pub y: f64,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// Box-plot five-number quantile summary.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BoxPlotQuantiles {
    pub group: String,
    pub count: u64,
    pub min: f64,
    pub q1: f64,
    pub median: f64,
    pub q3: f64,
    pub max: f64,
}

/// 2D heatmap grid cell.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HeatmapCell {
    pub x_bin: u32,
    pub y_bin: u32,
    pub x_start: f64,
    pub x_end: f64,
    pub y_start: f64,
    pub y_end: f64,
    pub count: u64,
}

/// Tagged chart series payload matching `seaglass_kernel::chart::ChartDataSeries`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "series_kind", rename_all = "snake_case")]
pub enum ChartDataSeries {
    Histogram {
        #[serde(default = "default_empty_vec")]
        bins: Vec<HistogramBin>,
    },
    Bar {
        #[serde(default = "default_empty_vec")]
        entries: Vec<BarEntry>,
    },
    Line {
        #[serde(default = "default_empty_vec")]
        points: Vec<ChartPoint>,
    },
    Scatter {
        #[serde(default = "default_empty_vec")]
        points: Vec<ChartPoint>,
    },
    BoxPlot {
        #[serde(default = "default_empty_vec")]
        groups: Vec<BoxPlotQuantiles>,
    },
    Heatmap {
        #[serde(default = "default_empty_vec")]
        cells: Vec<HeatmapCell>,
        x_bins: u32,
        y_bins: u32,
    },
}

/// Deterministic aggregation output for one chart specification.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ChartAggregationResult {
    pub spec: ChartSpec,
    pub total_rows: u64,
    pub valid_rows: u64,
    pub downsampled: bool,
    pub series: ChartDataSeries,
}

/// Promoted SQL and Nickel `Filter` node derived from a chart brush.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BrushFilterPromotion {
    pub column: String,
    pub predicate_sql: String,
    pub nickel_snippet: String,
}

/// HTTP request payload for `POST /charts/aggregate`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChartAggregateRequest {
    pub spec: ChartSpec,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub input_csv: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub input_rows: Option<Vec<std::collections::BTreeMap<String, serde_json::Value>>>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub arrow_ipc_base64: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub brush: Option<ChartBrushSelection>,
}

/// HTTP response payload for `POST /charts/aggregate`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ChartAggregateResponse {
    pub result: ChartAggregationResult,
    pub vega_lite: serde_json::Value,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub brush_promotion: Option<BrushFilterPromotion>,
}
