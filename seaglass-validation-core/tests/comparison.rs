const SOURCE_ROWS: usize = 4;
const TARGET_ROWS: usize = 5;
const NO_COMPARED_ROWS: usize = 0;
const EXPECTED_MISMATCHES: usize = 1;

#[test]
fn row_count_facts_report_a_mismatch(
) -> Result<(), seaglass_validation_core::advanced::AdvancedValidationError> {
    let result = seaglass_validation_core::advanced::evaluate_cross_pipeline_facts(
        &seaglass_validation_core::advanced::CrossPipelineValidationType::RowCount,
        seaglass_validation_core::advanced::CrossPipelineComparisonFacts {
            source_row_count: SOURCE_ROWS,
            target_row_count: TARGET_ROWS,
            compared_row_count: NO_COMPARED_ROWS,
            columns_equal: None,
        },
    )?;

    assert!(!result.matches);
    assert_eq!(result.mismatch_count, EXPECTED_MISMATCHES);
    Ok(())
}

#[test]
fn exact_match_requires_column_equality_facts() {
    let result = seaglass_validation_core::advanced::evaluate_cross_pipeline_facts(
        &seaglass_validation_core::advanced::CrossPipelineValidationType::ExactMatch,
        seaglass_validation_core::advanced::CrossPipelineComparisonFacts {
            source_row_count: SOURCE_ROWS,
            target_row_count: SOURCE_ROWS,
            compared_row_count: SOURCE_ROWS,
            columns_equal: None,
        },
    );

    assert!(result.is_err());
}
