use polars::prelude::{DataFrame, DataType, IntoColumn, NamedFrom, Series};
use seaglass_validation_core::advanced::{
    CrossPipelineValidationType, StatisticalBounds, ValidationExpression, ValidationValue,
};
use seaglass_validation_core::validation::{ValidationAggregate, ValidationTable};
use seaglass_validation_polars::{
    ExpressionEvaluator, PipelineComparison, PolarsCrossPipelineValidator, PolarsValidationTable,
};
use std::collections::HashMap;

const SCORE_ROW_COUNT: usize = 4;
const PAIR_ROW_COUNT: usize = 2;
const SCORE_SUM: f64 = 10.0;
const EXPECTED_NULL_RATE: f64 = 0.25;

fn score_frame() -> Option<DataFrame> {
    DataFrame::new(
        SCORE_ROW_COUNT,
        vec![Series::new(
            "score".into(),
            &[Some(1.0_f64), None, Some(4.0_f64), Some(5.0_f64)],
        )
        .into_column()],
    )
    .ok()
}

fn aggregate_expression(name: &str, column: &str) -> ValidationExpression {
    ValidationExpression::Function {
        name: name.to_string(),
        args: vec![ValidationExpression::Column(column.to_string())],
    }
}

#[test]
fn expression_adapter_matches_table_port_results() {
    let Some(dataframe) = score_frame() else {
        assert!(false, "test dataframe must build");
        return;
    };
    let table = PolarsValidationTable::new(&dataframe);
    let context = HashMap::new();

    let adapter_sum =
        ExpressionEvaluator::evaluate(&aggregate_expression("sum", "score"), &dataframe, &context);
    let port_sum = table.aggregate("score", ValidationAggregate::Sum);
    let null_rate = ExpressionEvaluator::evaluate(
        &aggregate_expression("null_rate", "score"),
        &dataframe,
        &context,
    );

    assert!(adapter_sum.is_ok());
    assert!(port_sum.is_ok());
    if let (Ok(adapter_sum), Ok(port_sum)) = (adapter_sum, port_sum) {
        assert_eq!(adapter_sum, port_sum);
        assert_eq!(adapter_sum, ValidationValue::Float(SCORE_SUM));
    }
    assert!(matches!(
        null_rate,
        Ok(ValidationValue::Float(value)) if value == EXPECTED_NULL_RATE
    ));
}

#[test]
fn adapter_rejects_missing_and_unsupported_columns() {
    let Some(dataframe) = score_frame() else {
        assert!(false, "test dataframe must build");
        return;
    };
    let labels = DataFrame::new(
        PAIR_ROW_COUNT,
        vec![Series::new("label".into(), &["a", "b"]).into_column()],
    );
    let missing =
        PolarsValidationTable::new(&dataframe).aggregate("missing", ValidationAggregate::Sum);
    let unsupported = labels.ok().map(|dataframe| {
        PolarsValidationTable::new(&dataframe).aggregate("label", ValidationAggregate::Min)
    });

    assert!(missing.is_err());
    assert!(unsupported.is_some_and(|result| result.is_err()));
}

#[test]
fn temporal_columns_remain_non_numeric_adapter_facts() {
    let date_series = Series::new("event_date".into(), &[1_i32, 2_i32]).cast(&DataType::Date);
    let Ok(date_series) = date_series else {
        assert!(false, "date series must build");
        return;
    };
    let dataframe = DataFrame::new(PAIR_ROW_COUNT, vec![date_series.into_column()]);
    let Ok(dataframe) = dataframe else {
        assert!(false, "date dataframe must build");
        return;
    };
    let profiles = PolarsValidationTable::new(&dataframe).column_profiles();

    assert!(profiles.is_ok());
    if let Ok(profiles) = profiles {
        assert_eq!(profiles.len(), 1);
        assert!(!profiles[0].is_numeric);
    }
}

#[test]
fn invalid_outlier_bounds_return_structured_validation_error() {
    let Some(dataframe) = score_frame() else {
        assert!(false, "test dataframe must build");
        return;
    };
    let result = PolarsValidationTable::new(&dataframe).outlier_indices(
        "score",
        &StatisticalBounds {
            z_score_threshold: Some(f64::NAN),
            iqr_multiplier: None,
            percentile_bounds: None,
        },
    );

    assert!(result.is_err());
    if let Err(error) = result {
        assert!(error.to_string().contains("finite"));
        assert!(!error.to_string().contains("Polars"));
    }
}

#[test]
fn cross_pipeline_adapter_matches_equal_columns() {
    let left = DataFrame::new(
        PAIR_ROW_COUNT,
        vec![Series::new("left".into(), &[1_i64, 2_i64]).into_column()],
    );
    let right = DataFrame::new(
        PAIR_ROW_COUNT,
        vec![Series::new("right".into(), &[1_i64, 2_i64]).into_column()],
    );
    let (Ok(left), Ok(right)) = (left, right) else {
        assert!(false, "comparison dataframes must build");
        return;
    };

    let result = PolarsCrossPipelineValidator::compare_pipelines_with(&PipelineComparison {
        source_df: &left,
        target_df: &right,
        source_column: "left",
        target_column: "right",
        validation_type: &CrossPipelineValidationType::ExactMatch,
        tolerance: None,
    });

    assert!(result.is_ok());
    if let Ok(result) = result {
        assert!(result.matches);
    }
}

#[test]
fn cross_pipeline_adapter_hides_backend_error_details() {
    let Some(dataframe) = score_frame() else {
        assert!(false, "test dataframe must build");
        return;
    };
    let result = PolarsCrossPipelineValidator::compare_pipelines_with(&PipelineComparison {
        source_df: &dataframe,
        target_df: &dataframe,
        source_column: "missing",
        target_column: "score",
        validation_type: &CrossPipelineValidationType::ExactMatch,
        tolerance: None,
    });

    assert!(result.is_err());
    if let Err(error) = result {
        assert_eq!(
            error.to_string(),
            "Data access error: Source column missing not found"
        );
    }
}
