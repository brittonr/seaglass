//! Backend-neutral statistical facts for data-quality policy.

/// Statistical metrics supplied by a validation table adapter.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Default)]
pub struct StatisticalMetrics {
    pub count: u64,
    pub null_count: u64,
    pub unique_count: u64,
    pub mean: Option<f64>,
    pub median: Option<f64>,
    pub std_dev: Option<f64>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub percentiles: std::collections::HashMap<String, f64>,
    pub outliers: Vec<String>,
    pub value_distribution: std::collections::HashMap<String, u64>,
}

/// Statistical bounds for outlier detection.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct StatisticalBounds {
    pub z_score_threshold: Option<f64>,
    pub iqr_multiplier: Option<f64>,
    pub percentile_bounds: Option<(f64, f64)>,
}
