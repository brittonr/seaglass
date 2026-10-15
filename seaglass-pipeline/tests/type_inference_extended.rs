#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use polars::prelude::*;
use seaglass_pipeline::type_inference::{InferredType, TypeInferenceEngine};
use seaglass_types::pipeline::transformation::Transformation;

const COLUMN_NAME: &str = "name";
const COLUMN_VALUE: &str = "val";
const COLUMN_FLAG: &str = "flag";
const COLUMN_PRICE: &str = "price";
const COLUMN_TIMESTAMP: &str = "ts";
const COLUMN_GENERIC: &str = "col";
const COLUMN_NONEXISTENT: &str = "nonexistent";
const VALUE_A: &str = "a";
const VALUE_B: &str = "b";
const TRANSFORMATION_LOWERCASE: &str = "LowerCase";
const TRANSFORMATION_TRIM: &str = "Trim";
const TRANSFORMATION_TO_INT: &str = "ToInt";
const TRANSFORMATION_TO_FLOAT: &str = "ToFloat";
const TRANSFORMATION_TO_STRING: &str = "ToString";
const TRANSFORMATION_TO_DATE: &str = "ToDate";
const TRANSFORMATION_PARSE_DATE: &str = "ParseDate";
const TRANSFORMATION_UNKNOWN: &str = "SomeCustomThing";
const TRANSFORMATION_REGEX_REPLACE: &str = "RegexReplace";
const TRANSFORMATION_ROUND: &str = "Round";
const TRANSFORMATION_ABS: &str = "Abs";
const TRANSFORMATION_NOT: &str = "Not";
const TRANSFORMATION_EXTRACT_YEAR: &str = "ExtractYear";
const TRANSFORMATION_FILL_NULL: &str = "FillNull";
const DESCRIPTION_LOWERCASE: &str = "lowercase";
const DESCRIPTION_TRIM: &str = "trim";
const DESCRIPTION_CONVERT: &str = "convert";
const DESCRIPTION_PARSE: &str = "parse";
const DESCRIPTION_CUSTOM: &str = "custom";
const DESCRIPTION_REGEX: &str = "regex";
const DESCRIPTION_ROUND: &str = "round";
const DESCRIPTION_ABS: &str = "abs";
const DESCRIPTION_NEGATE: &str = "negate";
const DESCRIPTION_YEAR: &str = "year";
const DESCRIPTION_FILL: &str = "fill";
const TRANSFORMATION_INDEX_ZERO: u32 = 0;
const DATAFRAME_BUILD_CONTEXT_FLOAT: &str = "float dataframe should build";
const DATAFRAME_BUILD_CONTEXT_BOOL: &str = "bool dataframe should build";
const DATAFRAME_BUILD_CONTEXT_MULTI: &str = "multi-column dataframe should build";
const ANALYZE_CONTEXT_FLOAT: &str = "float column analysis should succeed";
const ANALYZE_CONTEXT_BOOL: &str = "bool column analysis should succeed";
const ANALYZE_CONTEXT_MULTI: &str = "multi-column analysis should succeed";
const CONVERSION_TO_INT_CONTEXT: &str = "should produce ToInt";
const CONVERSION_TO_FLOAT_CONTEXT: &str = "should produce ToFloat";
const CONVERSION_TO_STRING_CONTEXT: &str = "should produce ToString";
const CONVERSION_TO_DATE_CONTEXT: &str = "should produce ToDate";
const CONVERSION_TO_ANY_CONTEXT: &str = "Any should not produce a conversion";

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

fn some_or_return<T>(value: Option<T>, context: &str) -> Option<T> {
    match value {
        Some(present) => Some(present),
        None => {
            assert!(false, "{context}");
            None
        }
    }
}

fn transformation_for_conversion_or_return(
    column: &str,
    inferred_type: &InferredType,
    context: &str,
) -> Option<Transformation> {
    some_or_return(
        TypeInferenceEngine::create_conversion_transformation(
            column,
            inferred_type,
            TRANSFORMATION_INDEX_ZERO,
        ),
        context,
    )
}

#[test]
fn inferred_type_to_polars() {
    assert_eq!(
        InferredType::String.to_polars_type(),
        Some(DataType::String)
    );
    assert_eq!(
        InferredType::Integer.to_polars_type(),
        Some(DataType::Int64)
    );
    assert_eq!(
        InferredType::Float.to_polars_type(),
        Some(DataType::Float64)
    );
    assert_eq!(
        InferredType::Boolean.to_polars_type(),
        Some(DataType::Boolean)
    );
    assert_eq!(InferredType::Any.to_polars_type(), None);
}

#[test]
fn inferred_type_conversions() {
    assert!(InferredType::Integer.can_convert_to(&InferredType::Float));
    assert!(InferredType::Integer.can_convert_to(&InferredType::String));
    assert!(InferredType::Float.can_convert_to(&InferredType::String));
    assert!(InferredType::Boolean.can_convert_to(&InferredType::String));
    assert!(!InferredType::Boolean.can_convert_to(&InferredType::Integer));
    assert!(InferredType::String.can_convert_to(&InferredType::String));
}

#[test]
fn infer_lowercase_returns_string() {
    let transformation =
        Transformation::new(TRANSFORMATION_LOWERCASE, COLUMN_NAME, DESCRIPTION_LOWERCASE);
    assert_eq!(
        TypeInferenceEngine::infer_transformation_type(&transformation),
        InferredType::String
    );
}

#[test]
fn infer_trim_returns_string() {
    let transformation = Transformation::new(TRANSFORMATION_TRIM, COLUMN_NAME, DESCRIPTION_TRIM);
    assert_eq!(
        TypeInferenceEngine::infer_transformation_type(&transformation),
        InferredType::String
    );
}

#[test]
fn infer_type_conversions_are_any() {
    for name in [
        TRANSFORMATION_TO_INT,
        TRANSFORMATION_TO_FLOAT,
        TRANSFORMATION_TO_STRING,
        TRANSFORMATION_TO_DATE,
    ] {
        let transformation = Transformation::new(name, COLUMN_VALUE, DESCRIPTION_CONVERT);
        assert_eq!(
            TypeInferenceEngine::infer_transformation_type(&transformation),
            InferredType::Any,
            "{name} should return Any (accepts any input type)"
        );
    }
}

#[test]
fn output_type_to_int() {
    let transformation =
        Transformation::new(TRANSFORMATION_TO_INT, COLUMN_VALUE, DESCRIPTION_CONVERT);
    assert_eq!(
        TypeInferenceEngine::get_transformation_output_type(&transformation),
        InferredType::Integer
    );
}

#[test]
fn output_type_to_float() {
    let transformation =
        Transformation::new(TRANSFORMATION_TO_FLOAT, COLUMN_VALUE, DESCRIPTION_CONVERT);
    assert_eq!(
        TypeInferenceEngine::get_transformation_output_type(&transformation),
        InferredType::Float
    );
}

#[test]
fn output_type_parse_date_is_date() {
    let transformation = Transformation::new(
        TRANSFORMATION_PARSE_DATE,
        COLUMN_TIMESTAMP,
        DESCRIPTION_PARSE,
    );
    let output = TypeInferenceEngine::get_transformation_output_type(&transformation);
    assert_eq!(output, InferredType::Date);
}

#[test]
fn infer_unknown_transform() {
    let transformation =
        Transformation::new(TRANSFORMATION_UNKNOWN, COLUMN_GENERIC, DESCRIPTION_CUSTOM);
    assert_eq!(
        TypeInferenceEngine::infer_transformation_type(&transformation),
        InferredType::Any
    );
}

#[test]
fn infer_regex_replace_returns_string() {
    let transformation = Transformation::new(
        TRANSFORMATION_REGEX_REPLACE,
        COLUMN_GENERIC,
        DESCRIPTION_REGEX,
    );
    assert_eq!(
        TypeInferenceEngine::infer_transformation_type(&transformation),
        InferredType::String
    );
}

#[test]
fn infer_round_returns_float() {
    let transformation = Transformation::new(TRANSFORMATION_ROUND, COLUMN_VALUE, DESCRIPTION_ROUND);
    assert_eq!(
        TypeInferenceEngine::infer_transformation_type(&transformation),
        InferredType::Float
    );
}

#[test]
fn infer_abs_returns_float() {
    let transformation = Transformation::new(TRANSFORMATION_ABS, COLUMN_VALUE, DESCRIPTION_ABS);
    assert_eq!(
        TypeInferenceEngine::infer_transformation_type(&transformation),
        InferredType::Float
    );
}

#[test]
fn infer_unregistered_not_returns_any() {
    let transformation = Transformation::new(TRANSFORMATION_NOT, COLUMN_FLAG, DESCRIPTION_NEGATE);
    assert_eq!(
        TypeInferenceEngine::infer_transformation_type(&transformation),
        InferredType::Any
    );
}

#[test]
fn infer_extract_year_returns_date() {
    let transformation = Transformation::new(
        TRANSFORMATION_EXTRACT_YEAR,
        COLUMN_TIMESTAMP,
        DESCRIPTION_YEAR,
    );
    assert_eq!(
        TypeInferenceEngine::infer_transformation_type(&transformation),
        InferredType::Date
    );
}

#[test]
fn infer_fill_null_returns_any() {
    let transformation =
        Transformation::new(TRANSFORMATION_FILL_NULL, COLUMN_VALUE, DESCRIPTION_FILL);
    assert_eq!(
        TypeInferenceEngine::infer_transformation_type(&transformation),
        InferredType::Any
    );
}

#[test]
fn analyze_float_column() {
    let Some(data_frame) = data_frame_or_return(
        df! { COLUMN_PRICE => &[1.5f64, 2.3, 4.0] },
        DATAFRAME_BUILD_CONTEXT_FLOAT,
    ) else {
        return;
    };
    let mut engine = TypeInferenceEngine::new();
    if !analyze_or_return(&mut engine, &data_frame, ANALYZE_CONTEXT_FLOAT) {
        return;
    }
    assert!(!engine.needs_conversion(COLUMN_PRICE, &InferredType::Float));
}

#[test]
fn analyze_bool_column() {
    let Some(data_frame) = data_frame_or_return(
        df! { COLUMN_FLAG => &[true, false, true] },
        DATAFRAME_BUILD_CONTEXT_BOOL,
    ) else {
        return;
    };
    let mut engine = TypeInferenceEngine::new();
    if !analyze_or_return(&mut engine, &data_frame, ANALYZE_CONTEXT_BOOL) {
        return;
    }
    assert!(!engine.needs_conversion(COLUMN_FLAG, &InferredType::Boolean));
}

#[test]
fn analyze_multiple_columns() {
    let Some(data_frame) = data_frame_or_return(
        df! {
            COLUMN_NAME => &[VALUE_A, VALUE_B],
            COLUMN_VALUE => &[1i32, 2],
        },
        DATAFRAME_BUILD_CONTEXT_MULTI,
    ) else {
        return;
    };
    let mut engine = TypeInferenceEngine::new();
    if !analyze_or_return(&mut engine, &data_frame, ANALYZE_CONTEXT_MULTI) {
        return;
    }
    assert!(engine.get_required_conversions(COLUMN_NAME).is_empty());
    assert!(engine.get_required_conversions(COLUMN_VALUE).is_empty());
}

#[test]
fn needs_conversion_unknown_column() {
    let engine = TypeInferenceEngine::new();
    assert!(!engine.needs_conversion(COLUMN_NONEXISTENT, &InferredType::String));
}

#[test]
fn create_conversion_to_int() {
    let Some(transformation) = transformation_for_conversion_or_return(
        COLUMN_GENERIC,
        &InferredType::Integer,
        CONVERSION_TO_INT_CONTEXT,
    ) else {
        return;
    };
    assert_eq!(transformation.type_name.as_str(), TRANSFORMATION_TO_INT);
    assert_eq!(transformation.column, COLUMN_GENERIC);
}

#[test]
fn create_conversion_to_float() {
    let Some(transformation) = transformation_for_conversion_or_return(
        COLUMN_GENERIC,
        &InferredType::Float,
        CONVERSION_TO_FLOAT_CONTEXT,
    ) else {
        return;
    };
    assert_eq!(transformation.type_name.as_str(), TRANSFORMATION_TO_FLOAT);
    assert_eq!(transformation.column, COLUMN_GENERIC);
}

#[test]
fn create_conversion_to_string() {
    let Some(transformation) = transformation_for_conversion_or_return(
        COLUMN_GENERIC,
        &InferredType::String,
        CONVERSION_TO_STRING_CONTEXT,
    ) else {
        return;
    };
    assert_eq!(transformation.type_name.as_str(), TRANSFORMATION_TO_STRING);
}

#[test]
fn create_conversion_to_date() {
    let Some(transformation) = transformation_for_conversion_or_return(
        COLUMN_GENERIC,
        &InferredType::Date,
        CONVERSION_TO_DATE_CONTEXT,
    ) else {
        return;
    };
    assert_eq!(transformation.type_name.as_str(), TRANSFORMATION_TO_DATE);
}

#[test]
fn create_conversion_any_returns_none() {
    let transformation = TypeInferenceEngine::create_conversion_transformation(
        COLUMN_GENERIC,
        &InferredType::Any,
        TRANSFORMATION_INDEX_ZERO,
    );
    assert!(transformation.is_none(), "{CONVERSION_TO_ANY_CONTEXT}");
}
