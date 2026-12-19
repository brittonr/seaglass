//! Pure chart specification, pre-aggregated series, and brush cross-filter DTOs.

/// Default bin ceiling for histogram and heatmap specs.
pub const DEFAULT_CHART_MAX_BINS: u32 = 24;
/// Default point ceiling for LTTB line/scatter specs.
pub const DEFAULT_CHART_MAX_POINTS: u32 = 500;

const MAX_BRUSH_CATEGORIES: usize = 64;

const fn default_none<T>() -> Option<T> {
    None
}

const fn default_empty_vec<T>() -> Vec<T> {
    Vec::new()
}

const fn default_empty_string() -> String {
    String::new()
}

const fn default_false() -> bool {
    false
}

const fn default_zero_u64() -> u64 {
    0
}

const fn default_max_bins() -> u32 {
    DEFAULT_CHART_MAX_BINS
}

const fn default_max_points() -> u32 {
    DEFAULT_CHART_MAX_POINTS
}

/// Explicit numeric bounds for brush range selection.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NumericRange {
    pub min: f64,
    pub max: f64,
}

/// Six declarative chart types supported by the reactive chart renderer.
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), octet::sealed_enum)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChartKind {
    #[default]
    Histogram,
    Bar,
    Line,
    Scatter,
    BoxPlot,
    Heatmap,
}

impl ChartKind {
    /// Ordered catalog of all 6 supported chart types.
    pub const ALL: [Self; 6] = [
        Self::Histogram,
        Self::Bar,
        Self::Line,
        Self::Scatter,
        Self::BoxPlot,
        Self::Heatmap,
    ];

    /// Human-readable UI label for chart type selectors.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Histogram => "Histogram",
            Self::Bar => "Bar",
            Self::Line => "Line",
            Self::Scatter => "Scatter",
            Self::BoxPlot => "Box Plot",
            Self::Heatmap => "Heatmap",
        }
    }

    /// Vega-Lite v5 mark name for deterministic JSON export.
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

/// Declarative chart specification driving deterministic rendering and Vega-Lite export.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ChartSpec {
    #[serde(default = "default_empty_string")]
    pub id: String,
    #[serde(default = "default_empty_string")]
    pub title: String,
    pub kind: ChartKind,
    #[serde(default = "default_empty_string")]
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

impl Default for ChartSpec {
    fn default() -> Self {
        Self {
            id: "chart-1".to_string(),
            title: "Reactive Chart".to_string(),
            kind: ChartKind::Histogram,
            x_column: "value".to_string(),
            y_column: None,
            group_column: None,
            max_bins: DEFAULT_CHART_MAX_BINS,
            max_points: DEFAULT_CHART_MAX_POINTS,
        }
    }
}

/// Single histogram or bar bin.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ChartBin {
    pub label: String,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub lower_bound: Option<f64>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub upper_bound: Option<f64>,
    #[serde(default = "default_zero_u64")]
    pub count: u64,
}

/// Single 2D Cartesian point for line or scatter charts.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ChartPoint {
    pub x: f64,
    pub y: f64,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
}

/// Five-number summary for one box-plot group.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BoxPlotGroup {
    pub group: String,
    pub min: f64,
    pub q1: f64,
    pub median: f64,
    pub q3: f64,
    pub max: f64,
    #[serde(default = "default_zero_u64")]
    pub count: u64,
}

/// Single 2D intensity cell for heatmap charts.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HeatmapCell {
    pub x_label: String,
    pub y_label: String,
    pub value: f64,
}

/// Pre-aggregated series payload consumed by the deterministic SVG renderer.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ChartSeriesData {
    #[serde(default = "default_empty_vec")]
    pub bins: Vec<ChartBin>,
    #[serde(default = "default_empty_vec")]
    pub points: Vec<ChartPoint>,
    #[serde(default = "default_empty_vec")]
    pub box_groups: Vec<BoxPlotGroup>,
    #[serde(default = "default_empty_vec")]
    pub heatmap_cells: Vec<HeatmapCell>,
    #[serde(default = "default_zero_u64")]
    pub total_rows: u64,
    #[serde(default = "default_false")]
    pub is_downsampled: bool,
}

/// Interactive brush selection state for chart <-> table cross-filtering.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ChartBrushState {
    #[serde(default = "default_empty_string")]
    pub column: String,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub min_value: Option<f64>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub max_value: Option<f64>,
    #[serde(default = "default_empty_vec")]
    pub categories: Vec<String>,
    #[serde(default = "default_false")]
    pub is_active: bool,
}

impl ChartBrushState {
    /// Construct an active numeric range brush normalized so `min_value <= max_value`.
    pub fn numeric_range(column: &str, range: NumericRange) -> Self {
        let (min_val, max_val) = if range.min <= range.max {
            (range.min, range.max)
        } else {
            (range.max, range.min)
        };
        Self {
            column: column.trim().to_string(),
            min_value: Some(min_val),
            max_value: Some(max_val),
            categories: Vec::new(),
            is_active: !column.trim().is_empty() && min_val.is_finite() && max_val.is_finite(),
        }
    }

    /// Construct an active categorical brush bounded to `MAX_BRUSH_CATEGORIES`.
    pub fn category_set(column: &str, categories: &[String]) -> Self {
        let mut unique = std::collections::BTreeSet::new();
        for item in categories.iter().take(MAX_BRUSH_CATEGORIES) {
            let trimmed = item.trim();
            if !trimmed.is_empty() {
                unique.insert(trimmed.to_string());
            }
        }
        let values: Vec<String> = unique.into_iter().collect();
        let is_active = !column.trim().is_empty() && !values.is_empty();
        Self {
            column: column.trim().to_string(),
            min_value: None,
            max_value: None,
            categories: values,
            is_active,
        }
    }

    /// Check whether a numeric value falls inside an active numeric brush range.
    pub fn matches_numeric(&self, value: f64) -> bool {
        if !self.is_active {
            return true;
        }
        if !value.is_finite() {
            return false;
        }
        let is_above_min = self.min_value.is_none_or(|min_v| value >= min_v);
        let is_below_max = self.max_value.is_none_or(|max_v| value <= max_v);
        is_above_min && is_below_max
    }

    /// Check whether a categorical label is included in an active category brush.
    pub fn matches_category(&self, label: &str) -> bool {
        if !self.is_active || self.categories.is_empty() {
            return true;
        }
        self.categories.iter().any(|entry| entry == label)
    }

    /// Promote this active brush into a typed SQL + Nickel `Filter` predicate.
    pub fn promote_to_filter(&self) -> Option<PromotedFilterPredicate> {
        super::vegalite::promote_brush_to_filter_predicate(self)
    }
}

/// Typed `Filter` predicate emitted by the `Promote Brush to Filter` action.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PromotedFilterPredicate {
    pub column: String,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub min_value: Option<f64>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub max_value: Option<f64>,
    #[serde(default = "default_empty_vec")]
    pub categories: Vec<String>,
    pub predicate_sql: String,
    pub nickel_snippet: String,
}
