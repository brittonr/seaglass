//! Polars fact extraction for cross-pipeline validation.

const DEFAULT_FUZZY_TOLERANCE: f64 = 0.01;
const MINIMUM_TOLERANCE: f64 = 0.0;

pub struct PipelineComparison<'a> {
    pub source_df: &'a polars::prelude::DataFrame,
    pub target_df: &'a polars::prelude::DataFrame,
    pub source_column: &'a str,
    pub target_column: &'a str,
    pub validation_type: &'a seaglass_validation_core::advanced::CrossPipelineValidationType,
    pub tolerance: Option<f64>,
}

/// Concrete cross-pipeline validator for Polars dataframes.
pub struct PolarsCrossPipelineValidator;

impl PolarsCrossPipelineValidator {
    pub fn compare_pipelines_with(
        comparison: &PipelineComparison<'_>,
    ) -> Result<
        seaglass_validation_core::advanced::CrossPipelineComparisonResult,
        seaglass_validation_core::advanced::AdvancedValidationError,
    > {
        if comparison.validation_type
            == &seaglass_validation_core::advanced::CrossPipelineValidationType::FuzzyMatch
        {
            let tolerance = comparison.tolerance.unwrap_or(DEFAULT_FUZZY_TOLERANCE);
            if !tolerance.is_finite() || tolerance < MINIMUM_TOLERANCE {
                return Err(
                    seaglass_validation_core::advanced::AdvancedValidationError::CrossPipelineValidation(
                        "Fuzzy-match tolerance must be finite and non-negative".to_string(),
                    ),
                );
            }
        }

        let source_row_count = comparison.source_df.height();
        let target_row_count = comparison.target_df.height();
        let should_extract_column_facts = matches!(
            comparison.validation_type,
            seaglass_validation_core::advanced::CrossPipelineValidationType::ExactMatch
                | seaglass_validation_core::advanced::CrossPipelineValidationType::FuzzyMatch
        );
        let columns_equal = if should_extract_column_facts {
            let source = comparison
                .source_df
                .column(comparison.source_column)
                .map_err(|_| {
                    seaglass_validation_core::advanced::AdvancedValidationError::DataAccess(
                        format!("Source column {} not found", comparison.source_column),
                    )
                })?;
            let target = comparison
                .target_df
                .column(comparison.target_column)
                .map_err(|_| {
                    seaglass_validation_core::advanced::AdvancedValidationError::DataAccess(
                        format!("Target column {} not found", comparison.target_column),
                    )
                })?;
            Some(source.equals(target))
        } else {
            None
        };

        seaglass_validation_core::advanced::evaluate_cross_pipeline_facts(
            comparison.validation_type,
            seaglass_validation_core::advanced::CrossPipelineComparisonFacts {
                source_row_count,
                target_row_count,
                compared_row_count: source_row_count.min(target_row_count),
                columns_equal,
            },
        )
    }
}
