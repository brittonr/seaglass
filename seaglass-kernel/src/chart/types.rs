//! Core chart specification, brush selection, and aggregation result types.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// Default histogram / heatmap bin count when omitted from a `ChartSpec`.
pub const DEFAULT_CHART_MAX_BINS: u32 = 24;
/// Hard upper bound on histogram / heatmap bins per axis.
pub const HARD_CHART_MAX_BINS: u32 = 256;
/// Default point cap for line / scatter downsampling.
pub const DEFAULT_CHART_MAX_POINTS: u32 = 500;
/// Hard upper bound on line / scatter points returned by aggregation.
pub const HARD_CHART_MAX_POINTS: u32 = 10_000;
/// Maximum chart identifier or column name length.
const MAX_IDENTIFIER_LEN: usize = 128;
/// Maximum chart title length.
const MAX_TITLE_LEN: usize = 256;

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

/// Supported reactive chart visualization types.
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
    /// Canonical lowercase snake_case name of this chart kind.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "closed 6-variant chart kind contract"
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

    /// Vega-Lite v5 mark type corresponding to this chart kind.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "closed 6-variant chart kind contract"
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

/// Declarative specification for a reactive chart node.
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

/// Interactive chart brush selection over a numeric range and/or category set.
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

/// One bucket in a 1D numeric histogram.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HistogramBin {
    pub bin_start: f64,
    pub bin_end: f64,
    pub count: u64,
}

/// One rolled-up category entry in a bar chart.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BarEntry {
    pub category: String,
    pub value: f64,
    pub count: u64,
}

/// One `(x, y)` coordinate point for line or scatter charts.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ChartPoint {
    pub x: f64,
    pub y: f64,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// Five-number quantile summary for one box-plot group.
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

/// One populated cell in a 2D numeric heatmap grid.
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

/// Typed chart series payload returned by pure deterministic aggregators.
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

/// Deterministic aggregation output for a single `ChartSpec`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ChartAggregationResult {
    pub spec: ChartSpec,
    pub total_rows: u64,
    pub valid_rows: u64,
    pub downsampled: bool,
    pub series: ChartDataSeries,
}

/// Typed filter node promotion produced from a `ChartBrushSelection`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BrushFilterPromotion {
    pub column: String,
    pub predicate_sql: String,
    pub nickel_snippet: String,
}

/// Named identifier field descriptor for unambiguous validation calls.
pub(crate) struct IdentifierCheck<'a> {
    pub(crate) value: &'a str,
    pub(crate) field_name: &'a str,
}

/// Validate that a `ChartSpec` has safe identifiers, title, and bounded parameters.
pub fn validate_chart_spec(spec: &ChartSpec) -> Result<(), String> {
    validate_column_identifier(IdentifierCheck {
        value: &spec.id,
        field_name: "chart id",
    })?;
    validate_column_identifier(IdentifierCheck {
        value: &spec.x_column,
        field_name: "x_column",
    })?;
    if let Some(y_col) = spec.y_column.as_deref() {
        validate_column_identifier(IdentifierCheck {
            value: y_col,
            field_name: "y_column",
        })?;
    }
    if let Some(group_col) = spec.group_column.as_deref() {
        validate_column_identifier(IdentifierCheck {
            value: group_col,
            field_name: "group_column",
        })?;
    }
    let title = spec.title.trim();
    if title.is_empty() || title.len() > MAX_TITLE_LEN || title.chars().any(char::is_control) {
        return Err(format!(
            "chart title must be 1..={MAX_TITLE_LEN} printable characters"
        ));
    }
    if spec.max_bins == 0 || spec.max_bins > HARD_CHART_MAX_BINS {
        return Err(format!("max_bins must be in 1..={HARD_CHART_MAX_BINS}"));
    }
    if spec.max_points == 0 || spec.max_points > HARD_CHART_MAX_POINTS {
        return Err(format!("max_points must be in 1..={HARD_CHART_MAX_POINTS}"));
    }
    debug_assert_ne!(spec.x_column, "");
    debug_assert!(spec.max_bins <= HARD_CHART_MAX_BINS);
    Ok(())
}

/// Validate a column or chart identifier (`[A-Za-z0-9_.-]`, non-empty, bounded).
pub(crate) fn validate_column_identifier(check: IdentifierCheck<'_>) -> Result<(), String> {
    let bytes = check.value.as_bytes();
    if bytes.is_empty() || bytes.len() > MAX_IDENTIFIER_LEN {
        return Err(format!(
            "{} must be 1..={MAX_IDENTIFIER_LEN} characters",
            check.field_name
        ));
    }
    let is_first_valid = bytes[0].is_ascii_alphanumeric() || bytes[0] == b'_';
    let is_rest_valid = bytes
        .iter()
        .all(|b| b.is_ascii_alphanumeric() || matches!(*b, b'_' | b'-' | b'.'));
    if !is_first_valid || !is_rest_valid {
        return Err(format!(
            "{} '{}' contains invalid identifier characters",
            check.field_name, check.value
        ));
    }
    debug_assert_ne!(check.value, "");
    debug_assert!(check.value.len() <= MAX_IDENTIFIER_LEN);
    Ok(())
}
