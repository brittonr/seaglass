//! Functional core: cross-pipeline validation types and executor.

/// Types of cross-pipeline validations
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub enum CrossPipelineValidationType {
    /// Exact value match between pipelines
    ExactMatch,
    /// Fuzzy match with tolerance
    FuzzyMatch,
    /// Range checking
    RangeCheck,
    /// Row count comparison
    RowCount,
    /// Aggregation comparison (sum, avg, etc.)
    Aggregation,
}

/// Parameters for a cross-pipeline comparison.
pub struct PipelineComparison<'a> {
    pub source_df: &'a polars::prelude::DataFrame,
    pub target_df: &'a polars::prelude::DataFrame,
    pub source_column: &'a str,
    pub target_column: &'a str,
    pub validation_type: &'a CrossPipelineValidationType,
    pub tolerance: Option<f64>,
}

/// Cross-pipeline validator
pub struct CrossPipelineValidator;

impl CrossPipelineValidator {
    /// Compare values between two pipelines using a parameter object.
    pub fn compare_pipelines(
        params: &PipelineComparison<'_>,
    ) -> Result<
        super::results::CrossPipelineComparisonResult,
        super::validation_types::AdvancedValidationError,
    > {
        let PipelineComparison {
            source_df,
            target_df,
            source_column,
            target_column,
            validation_type,
            tolerance,
        } = params;
        match validation_type {
            CrossPipelineValidationType::ExactMatch => {
                Self::exact_match_comparison(source_df, target_df, source_column, target_column)
            }
            CrossPipelineValidationType::FuzzyMatch => {
                let tol = tolerance.unwrap_or(0.01);
                Self::fuzzy_match_comparison(
                    source_df,
                    target_df,
                    source_column,
                    target_column,
                    tol,
                )
            }
            CrossPipelineValidationType::RowCount => {
                Self::row_count_comparison(source_df, target_df)
            }
            CrossPipelineValidationType::RangeCheck => {
                // Range checking compares whether source values fall within
                // target-defined ranges. Not yet implemented.
                Ok(super::results::CrossPipelineComparisonResult {
                    matches: false,
                    mismatch_count: 0,
                    total_compared: 0,
                    details: Some("RangeCheck comparison not yet implemented".to_string()),
                })
            }
            CrossPipelineValidationType::Aggregation => {
                // Aggregation comparison (sum, avg, etc.) between pipelines.
                // Not yet implemented.
                Ok(super::results::CrossPipelineComparisonResult {
                    matches: false,
                    mismatch_count: 0,
                    total_compared: 0,
                    details: Some("Aggregation comparison not yet implemented".to_string()),
                })
            }
        }
    }

    fn exact_match_comparison(
        source_df: &polars::prelude::DataFrame,
        target_df: &polars::prelude::DataFrame,
        source_column: &str,
        target_column: &str,
    ) -> Result<
        super::results::CrossPipelineComparisonResult,
        super::validation_types::AdvancedValidationError,
    > {
        let source_series = source_df.column(source_column).map_err(|e| {
            super::validation_types::AdvancedValidationError::DataAccess(format!(
                "Source column error: {e}"
            ))
        })?;
        let target_series = target_df.column(target_column).map_err(|e| {
            super::validation_types::AdvancedValidationError::DataAccess(format!(
                "Target column error: {e}"
            ))
        })?;

        // Simple comparison - in practice, this would be more sophisticated
        let is_matching = source_series.equals(target_series);

        Ok(super::results::CrossPipelineComparisonResult {
            matches: is_matching,
            mismatch_count: if is_matching { 0 } else { 1 },
            total_compared: source_series.len().min(target_series.len()),
            details: None,
        })
    }

    fn fuzzy_match_comparison(
        source_df: &polars::prelude::DataFrame,
        target_df: &polars::prelude::DataFrame,
        source_column: &str,
        target_column: &str,
        _tolerance: f64,
    ) -> Result<
        super::results::CrossPipelineComparisonResult,
        super::validation_types::AdvancedValidationError,
    > {
        // Simplified implementation - would need more sophisticated fuzzy matching
        Self::exact_match_comparison(source_df, target_df, source_column, target_column)
    }

    fn row_count_comparison(
        source_df: &polars::prelude::DataFrame,
        target_df: &polars::prelude::DataFrame,
    ) -> Result<
        super::results::CrossPipelineComparisonResult,
        super::validation_types::AdvancedValidationError,
    > {
        let source_count = source_df.height();
        let target_count = target_df.height();
        let is_matching = source_count == target_count;

        Ok(super::results::CrossPipelineComparisonResult {
            matches: is_matching,
            mismatch_count: if is_matching { 0 } else { 1 },
            total_compared: 1,
            details: Some(format!(
                "Source rows: {source_count}, Target rows: {target_count}"
            )),
        })
    }
}
