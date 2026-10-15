#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use polars::prelude::*;
use seaglass_validation::advanced::cross_pipeline::PipelineComparison;
use seaglass_validation::advanced::{
    CrossPipelineComparisonResult, CrossPipelineValidationType, CrossPipelineValidator,
};

const LEFT_COLUMN: &str = "left";
const RIGHT_COLUMN: &str = "right";
const MISSING_COLUMN: &str = "missing";
const ROW_COUNT_COMPARISON_TOTAL: usize = 1;
const MATCH_COMPARISON_TOTAL: usize = 3;

fn dataframe_or_fallback(result: PolarsResult<DataFrame>) -> DataFrame {
    assert!(result.is_ok());
    if let Ok(dataframe) = result {
        dataframe
    } else {
        DataFrame::empty()
    }
}

fn comparison_or_fallback(
    result: Result<CrossPipelineComparisonResult, impl std::fmt::Debug>,
) -> CrossPipelineComparisonResult {
    assert!(result.is_ok());
    if let Ok(comparison) = result {
        comparison
    } else {
        CrossPipelineComparisonResult {
            matches: false,
            mismatch_count: 0,
            total_compared: 0,
            details: None,
        }
    }
}

fn numeric_df(column_name: &str, values: [i32; 3]) -> DataFrame {
    dataframe_or_fallback(df!(column_name => values))
}

#[test]
fn compare_pipelines_supports_exact_match() {
    let source = numeric_df(LEFT_COLUMN, [1, 2, 3]);
    let target = numeric_df(RIGHT_COLUMN, [1, 2, 3]);
    let comparison = PipelineComparison {
        source_df: &source,
        target_df: &target,
        source_column: LEFT_COLUMN,
        target_column: RIGHT_COLUMN,
        validation_type: &CrossPipelineValidationType::ExactMatch,
        tolerance: None,
    };

    let result =
        comparison_or_fallback(CrossPipelineValidator::compare_pipelines_with(&comparison));

    assert!(result.matches);
    assert_eq!(result.mismatch_count, 0);
    assert_eq!(result.total_compared, MATCH_COMPARISON_TOTAL);
}

#[test]
fn compare_pipelines_supports_row_count() {
    let source = numeric_df(LEFT_COLUMN, [1, 2, 3]);
    let target = numeric_df(RIGHT_COLUMN, [7, 8, 9]);
    let comparison = PipelineComparison {
        source_df: &source,
        target_df: &target,
        source_column: LEFT_COLUMN,
        target_column: RIGHT_COLUMN,
        validation_type: &CrossPipelineValidationType::RowCount,
        tolerance: None,
    };

    let result =
        comparison_or_fallback(CrossPipelineValidator::compare_pipelines_with(&comparison));

    assert!(result.matches);
    assert_eq!(result.mismatch_count, 0);
    assert_eq!(result.total_compared, ROW_COUNT_COMPARISON_TOTAL);
}

#[test]
fn compare_pipelines_reports_missing_source_column() {
    let source = numeric_df(LEFT_COLUMN, [1, 2, 3]);
    let target = numeric_df(RIGHT_COLUMN, [1, 2, 3]);
    let comparison = PipelineComparison {
        source_df: &source,
        target_df: &target,
        source_column: MISSING_COLUMN,
        target_column: RIGHT_COLUMN,
        validation_type: &CrossPipelineValidationType::ExactMatch,
        tolerance: None,
    };

    let result = CrossPipelineValidator::compare_pipelines_with(&comparison);
    assert!(result.is_err());

    let error_text = if let Err(error) = result {
        error.to_string()
    } else {
        String::new()
    };
    assert!(error_text.contains("Source column"));
}
