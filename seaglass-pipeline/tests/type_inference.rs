#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use polars::prelude::*;
use seaglass_pipeline::type_inference::{InferredType, TypeInferenceEngine};
use seaglass_types::pipeline::transformation::Transformation;

const COLUMN_VALUE: &str = "val";
const COLUMN_NAME: &str = "name";
const COLUMN_PRICE: &str = "price";
const UNKNOWN_COLUMN: &str = "nonexistent";
const NAME_ALICE: &str = "Alice";
const NAME_BOB: &str = "Bob";
const TRANSFORMATION_UPPERCASE: &str = "UpperCase";
const TRANSFORMATION_ROUND: &str = "Round";
const DESCRIPTION_UPPERCASE: &str = "uppercase";
const DESCRIPTION_ROUND: &str = "round";
const ANALYZE_INTEGER_CONTEXT: &str = "integer column analysis should succeed";
const ANALYZE_STRING_CONTEXT: &str = "string column analysis should succeed";

fn data_frame_or_return(result: PolarsResult<DataFrame>, context: &str) -> Option<DataFrame> {
    match result {
        Ok(data_frame) => Some(data_frame),
        Err(error) => {
            assert!(false, "{context}: {error:?}");
            None
        }
    }
}

fn analyze_or_return(
    engine: &mut TypeInferenceEngine,
    data_frame: &DataFrame,
    context: &str,
) -> bool {
    let result = engine.analyze_input(data_frame);
    assert!(result.is_ok(), "{context}: {:?}", result.as_ref().err());
    result.is_ok()
}

#[test]
fn infer_uppercase_returns_string() {
    let transformation =
        Transformation::new(TRANSFORMATION_UPPERCASE, COLUMN_NAME, DESCRIPTION_UPPERCASE);
    let inferred = TypeInferenceEngine::infer_transformation_type(&transformation);
    assert_eq!(inferred, InferredType::String);
}

#[test]
fn infer_round_returns_numeric() {
    let transformation = Transformation::new(TRANSFORMATION_ROUND, COLUMN_PRICE, DESCRIPTION_ROUND);
    let inferred = TypeInferenceEngine::infer_transformation_type(&transformation);
    assert_eq!(inferred, InferredType::Float);
}

#[test]
fn analyze_input_integer_column() {
    let Some(data_frame) = data_frame_or_return(
        df! { COLUMN_VALUE => &[1i32, 2, 3] },
        "integer dataframe should build",
    ) else {
        return;
    };
    let mut engine = TypeInferenceEngine::new();
    if !analyze_or_return(&mut engine, &data_frame, ANALYZE_INTEGER_CONTEXT) {
        return;
    }

    let conversions = engine.get_required_conversions(COLUMN_VALUE);
    assert!(conversions.is_empty());
}

#[test]
fn analyze_input_string_column() {
    let Some(data_frame) = data_frame_or_return(
        df! { COLUMN_NAME => &[NAME_ALICE, NAME_BOB] },
        "string dataframe should build",
    ) else {
        return;
    };
    let mut engine = TypeInferenceEngine::new();
    if !analyze_or_return(&mut engine, &data_frame, ANALYZE_STRING_CONTEXT) {
        return;
    }

    let conversions = engine.get_required_conversions(COLUMN_NAME);
    assert!(conversions.is_empty());
}

#[test]
fn inferred_type_can_convert() {
    assert!(InferredType::Integer.can_convert_to(&InferredType::Float));
    assert!(InferredType::Integer.can_convert_to(&InferredType::String));
    assert!(InferredType::String.can_convert_to(&InferredType::Integer));
    assert!(!InferredType::Boolean.can_convert_to(&InferredType::Integer));
}

#[test]
fn inferred_type_to_polars() {
    assert_eq!(
        InferredType::Integer.to_polars_type(),
        Some(DataType::Int64)
    );
    assert_eq!(
        InferredType::Float.to_polars_type(),
        Some(DataType::Float64)
    );
    assert_eq!(
        InferredType::String.to_polars_type(),
        Some(DataType::String)
    );
}

#[test]
fn needs_conversion_unknown_column() {
    let engine = TypeInferenceEngine::new();
    assert!(!engine.needs_conversion(UNKNOWN_COLUMN, &InferredType::String));
}
