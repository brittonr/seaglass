//! Backend-neutral cross-pipeline comparison policy.

const SINGLE_MISMATCH: usize = 1;
const NO_MISMATCHES: usize = 0;
const ROW_COUNT_COMPARISON_COUNT: usize = 1;

/// Types of cross-pipeline validations.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub enum CrossPipelineValidationType {
    ExactMatch,
    FuzzyMatch,
    RangeCheck,
    RowCount,
    Aggregation,
}

/// Completed backend facts for one cross-pipeline comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrossPipelineComparisonFacts {
    pub source_row_count: usize,
    pub target_row_count: usize,
    pub compared_row_count: usize,
    pub columns_equal: Option<bool>,
}

/// Evaluate completed comparison facts without backend access.
pub fn evaluate_cross_pipeline_facts(
    validation_type: &CrossPipelineValidationType,
    facts: CrossPipelineComparisonFacts,
) -> Result<
    super::results::CrossPipelineComparisonResult,
    super::validation_types::AdvancedValidationError,
> {
    match validation_type {
        CrossPipelineValidationType::ExactMatch | CrossPipelineValidationType::FuzzyMatch => {
            let is_column_match = facts.columns_equal.ok_or_else(|| {
                super::validation_types::AdvancedValidationError::CrossPipelineValidation(
                    "Column equality facts are unavailable".to_string(),
                )
            })?;
            Ok(super::results::CrossPipelineComparisonResult {
                matches: is_column_match,
                mismatch_count: if is_column_match {
                    NO_MISMATCHES
                } else {
                    SINGLE_MISMATCH
                },
                total_compared: facts.compared_row_count,
                details: None,
            })
        }
        CrossPipelineValidationType::RowCount => {
            let is_match = facts.source_row_count == facts.target_row_count;
            Ok(super::results::CrossPipelineComparisonResult {
                matches: is_match,
                mismatch_count: if is_match {
                    NO_MISMATCHES
                } else {
                    SINGLE_MISMATCH
                },
                total_compared: ROW_COUNT_COMPARISON_COUNT,
                details: Some(format!(
                    "Source rows: {}, Target rows: {}",
                    facts.source_row_count, facts.target_row_count
                )),
            })
        }
        CrossPipelineValidationType::RangeCheck => {
            Ok(super::results::CrossPipelineComparisonResult {
                matches: false,
                mismatch_count: NO_MISMATCHES,
                total_compared: NO_MISMATCHES,
                details: Some("RangeCheck comparison not yet implemented".to_string()),
            })
        }
        CrossPipelineValidationType::Aggregation => {
            Ok(super::results::CrossPipelineComparisonResult {
                matches: false,
                mismatch_count: NO_MISMATCHES,
                total_compared: NO_MISMATCHES,
                details: Some("Aggregation comparison not yet implemented".to_string()),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    const SOURCE_ROWS: usize = 3;
    const TARGET_ROWS: usize = 3;

    fn facts(columns_equal: Option<bool>) -> super::CrossPipelineComparisonFacts {
        super::CrossPipelineComparisonFacts {
            source_row_count: SOURCE_ROWS,
            target_row_count: TARGET_ROWS,
            compared_row_count: SOURCE_ROWS,
            columns_equal,
        }
    }

    #[test]
    fn exact_match_accepts_equal_column_facts() {
        let result = super::evaluate_cross_pipeline_facts(
            &super::CrossPipelineValidationType::ExactMatch,
            facts(Some(true)),
        );

        let Ok(result) = result else {
            panic!("complete equality facts must produce a result");
        };
        assert!(result.matches);
        assert_eq!(result.total_compared, SOURCE_ROWS);
    }

    #[test]
    fn exact_match_rejects_missing_column_facts() {
        let result = super::evaluate_cross_pipeline_facts(
            &super::CrossPipelineValidationType::ExactMatch,
            facts(None),
        );

        let Err(error) = result else {
            panic!("missing equality facts must fail closed");
        };
        assert!(error.to_string().contains("unavailable"));
    }
}
