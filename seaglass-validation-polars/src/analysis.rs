//! Polars extraction for validation-owned statistical facts.

use polars::prelude::{ChunkAgg, ChunkQuantile, ChunkVar};

const SAMPLE_VARIANCE_DDOF: u8 = 1;
const ZERO_DEVIATION: f64 = 0.0;
const QUANTILES: [(f64, &str); 5] = [
    (0.25, "p25"),
    (0.50, "p50"),
    (0.75, "p75"),
    (0.95, "p95"),
    (0.99, "p99"),
];

/// Polars statistical fact extractor.
pub struct StatisticalAnalyzer;

impl StatisticalAnalyzer {
    pub fn analyze_column(
        dataframe: &polars::prelude::DataFrame,
        column_name: &str,
    ) -> Result<
        seaglass_validation_core::advanced::StatisticalMetrics,
        seaglass_validation_core::advanced::AdvancedValidationError,
    > {
        let column = dataframe.column(column_name).map_err(|_| {
            seaglass_validation_core::advanced::AdvancedValidationError::DataAccess(format!(
                "Column {column_name} not found"
            ))
        })?;
        let unique_count = column.n_unique().map_err(|_| {
            seaglass_validation_core::advanced::AdvancedValidationError::StatisticalAnalysis(
                format!("Unique-count extraction failed for column {column_name}"),
            )
        })?;
        let mut metrics = seaglass_validation_core::advanced::StatisticalMetrics {
            count: Self::count_u64(column.len(), "Column count")?,
            null_count: Self::count_u64(column.null_count(), "Null count")?,
            unique_count: Self::count_u64(unique_count, "Unique count")?,
            mean: None,
            median: None,
            std_dev: None,
            min: None,
            max: None,
            percentiles: std::collections::HashMap::new(),
            outliers: Vec::new(),
            value_distribution: std::collections::HashMap::new(),
        };

        let Ok(numeric_column) = column.cast(&polars::prelude::DataType::Float64) else {
            return Ok(metrics);
        };
        let numeric = numeric_column.f64().map_err(|_| {
            seaglass_validation_core::advanced::AdvancedValidationError::StatisticalAnalysis(
                format!("Numeric conversion failed for column {column_name}"),
            )
        })?;

        metrics.mean = numeric.mean();
        metrics.median = numeric.median();
        metrics.std_dev = numeric.std(SAMPLE_VARIANCE_DDOF);
        metrics.min = numeric.min();
        metrics.max = numeric.max();
        for (quantile, label) in QUANTILES {
            let value = numeric
                .quantile(quantile, polars::prelude::QuantileMethod::Linear)
                .map_err(|_| {
                    seaglass_validation_core::advanced::AdvancedValidationError::StatisticalAnalysis(
                        format!("Quantile extraction failed for column {column_name}"),
                    )
                })?;
            if let Some(value) = value {
                metrics.percentiles.insert(label.to_string(), value);
            }
        }

        Ok(metrics)
    }

    pub(crate) fn detect_outliers(
        values: &polars::prelude::Series,
        bounds: &seaglass_validation_core::advanced::StatisticalBounds,
    ) -> Result<Vec<u64>, seaglass_validation_core::advanced::AdvancedValidationError> {
        if let Some(threshold) = bounds.z_score_threshold {
            return Self::detect_outliers_zscore(values, threshold);
        }
        if let Some(multiplier) = bounds.iqr_multiplier {
            return Self::detect_outliers_iqr(values, multiplier);
        }
        Ok(Vec::new())
    }

    fn numeric_values(
        values: &polars::prelude::Series,
    ) -> Result<
        polars::prelude::Float64Chunked,
        seaglass_validation_core::advanced::AdvancedValidationError,
    > {
        let numeric = values
            .cast(&polars::prelude::DataType::Float64)
            .map_err(|_| {
                seaglass_validation_core::advanced::AdvancedValidationError::StatisticalAnalysis(
                    "Column is not numeric".to_string(),
                )
            })?;
        numeric.f64().cloned().map_err(|_| {
            seaglass_validation_core::advanced::AdvancedValidationError::StatisticalAnalysis(
                "Numeric column conversion failed".to_string(),
            )
        })
    }

    fn count_u64(
        value: usize,
        label: &str,
    ) -> Result<u64, seaglass_validation_core::advanced::AdvancedValidationError> {
        u64::try_from(value).map_err(|error| {
            seaglass_validation_core::advanced::AdvancedValidationError::StatisticalAnalysis(
                format!("{label} overflow: {error}"),
            )
        })
    }

    pub fn detect_outliers_zscore(
        values: &polars::prelude::Series,
        threshold: f64,
    ) -> Result<Vec<u64>, seaglass_validation_core::advanced::AdvancedValidationError> {
        if !threshold.is_finite() || threshold < ZERO_DEVIATION {
            return Err(
                seaglass_validation_core::advanced::AdvancedValidationError::StatisticalAnalysis(
                    "Z-score threshold must be finite and non-negative".to_string(),
                ),
            );
        }
        let numeric = Self::numeric_values(values)?;
        let Some(mean) = numeric.mean() else {
            return Ok(Vec::new());
        };
        let Some(std_dev) = numeric.std(SAMPLE_VARIANCE_DDOF) else {
            return Ok(Vec::new());
        };
        if std_dev == ZERO_DEVIATION {
            return Ok(Vec::new());
        }

        numeric
            .iter()
            .enumerate()
            .filter_map(|(index, value)| {
                value.filter(|value| ((*value - mean).abs() / std_dev) > threshold)?;
                Some(index)
            })
            .map(|index| Self::count_u64(index, "Outlier row index"))
            .collect()
    }

    pub fn detect_outliers_iqr(
        values: &polars::prelude::Series,
        multiplier: f64,
    ) -> Result<Vec<u64>, seaglass_validation_core::advanced::AdvancedValidationError> {
        if !multiplier.is_finite() || multiplier < ZERO_DEVIATION {
            return Err(
                seaglass_validation_core::advanced::AdvancedValidationError::StatisticalAnalysis(
                    "IQR multiplier must be finite and non-negative".to_string(),
                ),
            );
        }
        let numeric = Self::numeric_values(values)?;
        let q1 = numeric
            .quantile(QUANTILES[0].0, polars::prelude::QuantileMethod::Linear)
            .map_err(|_| {
                seaglass_validation_core::advanced::AdvancedValidationError::StatisticalAnalysis(
                    "Lower-quartile extraction failed".to_string(),
                )
            })?;
        let q3 = numeric
            .quantile(QUANTILES[2].0, polars::prelude::QuantileMethod::Linear)
            .map_err(|_| {
                seaglass_validation_core::advanced::AdvancedValidationError::StatisticalAnalysis(
                    "Upper-quartile extraction failed".to_string(),
                )
            })?;
        let (Some(q1), Some(q3)) = (q1, q3) else {
            return Ok(Vec::new());
        };
        let iqr = q3 - q1;
        let lower_bound = q1 - multiplier * iqr;
        let upper_bound = q3 + multiplier * iqr;

        numeric
            .iter()
            .enumerate()
            .filter_map(|(index, value)| {
                value.filter(|value| *value < lower_bound || *value > upper_bound)?;
                Some(index)
            })
            .map(|index| Self::count_u64(index, "Outlier row index"))
            .collect()
    }
}
