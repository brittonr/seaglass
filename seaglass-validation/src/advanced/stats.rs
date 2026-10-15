//! Functional core: statistical metrics computation for data quality.

use polars::prelude::{ChunkAgg, ChunkQuantile, ChunkVar};

/// Statistical metrics for data quality assessment
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Default)]
pub struct StatisticalMetrics {
    pub count: usize,
    pub null_count: usize,
    pub unique_count: usize,
    pub mean: Option<f64>,
    pub median: Option<f64>,
    pub std_dev: Option<f64>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub percentiles: std::collections::HashMap<String, f64>,
    pub outliers: Vec<String>,
    pub value_distribution: std::collections::HashMap<String, usize>,
}

/// Statistical bounds for outlier detection
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct StatisticalBounds {
    pub z_score_threshold: Option<f64>,
    pub iqr_multiplier: Option<f64>,
    pub percentile_bounds: Option<(f64, f64)>,
}

/// Statistical analyzer for data quality assessment
pub struct StatisticalAnalyzer;

impl StatisticalAnalyzer {
    /// Analyze a column and compute statistical metrics
    pub fn analyze_column(
        df: &polars::prelude::DataFrame,
        column_name: &str,
    ) -> Result<StatisticalMetrics, super::validation_types::AdvancedValidationError> {
        let series = df.column(column_name).map_err(|e| {
            super::validation_types::AdvancedValidationError::DataAccess(e.to_string())
        })?;

        let mut metrics = StatisticalMetrics {
            count: series.len(),
            null_count: series.null_count(),
            unique_count: series.n_unique().unwrap_or(0),
            ..Default::default()
        };

        // Compute numeric statistics if applicable
        if let Ok(numeric_series) = series.cast(&polars::prelude::DataType::Float64) {
            if let Ok(stats) = numeric_series.f64() {
                metrics.mean = stats.mean();
                metrics.median = stats.median();
                metrics.std_dev = stats.std(1);
                metrics.min = stats.min();
                metrics.max = stats.max();

                // Compute percentiles
                for p in &[0.25, 0.5, 0.75, 0.95, 0.99] {
                    if let Ok(Some(value)) =
                        stats.quantile(*p, polars::prelude::QuantileMethod::Linear)
                    {
                        metrics
                            .percentiles
                            .insert(format!("p{}", (*p * 100.0) as u32), value);
                    }
                }
            }
        }

        Ok(metrics)
    }

    /// Detect outliers using z-score method
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::usize_in_public_api,
            reason = "outlier positions are native Polars row indexes"
        )
    )]
    pub fn detect_outliers_zscore(
        values: &polars::prelude::Series,
        threshold: f64,
    ) -> Result<Vec<usize>, super::validation_types::AdvancedValidationError> {
        if let Ok(numeric) = values.cast(&polars::prelude::DataType::Float64) {
            if let Ok(stats) = numeric.f64() {
                let mean = stats.mean().unwrap_or(0.0);
                let std_dev = stats.std(1).unwrap_or(0.0);

                if std_dev == 0.0 {
                    return Ok(vec![]);
                }

                let outliers: Vec<usize> = stats
                    .iter()
                    .enumerate()
                    .filter_map(|(value_index, value)| {
                        if let Some(v) = value {
                            let z_score = (v - mean).abs() / std_dev;
                            if z_score > threshold {
                                Some(value_index)
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    })
                    .collect();

                Ok(outliers)
            } else {
                Err(
                    super::validation_types::AdvancedValidationError::StatisticalAnalysis(
                        "Failed to convert to numeric".to_string(),
                    ),
                )
            }
        } else {
            Err(
                super::validation_types::AdvancedValidationError::StatisticalAnalysis(
                    "Column is not numeric".to_string(),
                ),
            )
        }
    }

    /// Detect outliers using IQR method
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::usize_in_public_api,
            reason = "outlier positions are native Polars row indexes"
        )
    )]
    pub fn detect_outliers_iqr(
        values: &polars::prelude::Series,
        multiplier: f64,
    ) -> Result<Vec<usize>, super::validation_types::AdvancedValidationError> {
        if let Ok(numeric) = values.cast(&polars::prelude::DataType::Float64) {
            if let Ok(stats) = numeric.f64() {
                let q1 = stats
                    .quantile(0.25, polars::prelude::QuantileMethod::Linear)
                    .map_err(|e| {
                        super::validation_types::AdvancedValidationError::StatisticalAnalysis(
                            e.to_string(),
                        )
                    })?;
                let q3 = stats
                    .quantile(0.75, polars::prelude::QuantileMethod::Linear)
                    .map_err(|e| {
                        super::validation_types::AdvancedValidationError::StatisticalAnalysis(
                            e.to_string(),
                        )
                    })?;

                if let (Some(q1_val), Some(q3_val)) = (q1, q3) {
                    let iqr = q3_val - q1_val;
                    let lower_bound = q1_val - multiplier * iqr;
                    let upper_bound = q3_val + multiplier * iqr;

                    let outliers: Vec<usize> = stats
                        .iter()
                        .enumerate()
                        .filter_map(|(value_index, value)| {
                            if let Some(v) = value {
                                if v < lower_bound || v > upper_bound {
                                    Some(value_index)
                                } else {
                                    None
                                }
                            } else {
                                None
                            }
                        })
                        .collect();

                    Ok(outliers)
                } else {
                    Ok(vec![])
                }
            } else {
                Err(
                    super::validation_types::AdvancedValidationError::StatisticalAnalysis(
                        "Failed to convert to numeric".to_string(),
                    ),
                )
            }
        } else {
            Err(
                super::validation_types::AdvancedValidationError::StatisticalAnalysis(
                    "Column is not numeric".to_string(),
                ),
            )
        }
    }
}
