#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use polars::prelude::*;
use seaglass_pipeline::executor::ExecutorError;
use seaglass_pipeline::executor::transformations::column_ops::build_column_transformation;
use seaglass_types::pipeline::transformation::Transformation;
use std::collections::HashMap;
use std::sync::Once;

static INIT: Once = Once::new();

const COLUMN_NAME: &str = "name";
const COLUMN_STRING: &str = "s";
const COLUMN_VALUE: &str = "v";
const TRANSFORMATION_UPPERCASE: &str = "UpperCase";
const TRANSFORMATION_LOWERCASE: &str = "LowerCase";
const TRANSFORMATION_TRIM: &str = "Trim";
const TRANSFORMATION_REGEX_REPLACE: &str = "RegexReplace";
const TRANSFORMATION_TO_DATE: &str = "ToDate";
const EMPTY_DESCRIPTION: &str = "";
const VALID_DATE_TEXT: &str = "2024-01-15";
const INVALID_DATE_TEXT: &str = "not-a-date";
const STABLE_TEMPORAL_ERROR: &str =
    "Column 'v' contains a value that cannot be converted by ToDate";
const PARAM_PATTERN: &str = "pattern";
const PARAM_REPLACEMENT: &str = "replacement";
const DIGIT_PATTERN: &str = r"\d+";
const REPLACEMENT_NUM: &str = "NUM";
const ROW_COUNT_TWO: usize = 2;
const TRANSFORMATION_INDEX_ZERO: u32 = 0;
const ORIGINAL_LOWERCASE_NAMES: [&str; ROW_COUNT_TWO] = ["alice", "bob"];
const ORIGINAL_UPPERCASE_NAMES: [&str; ROW_COUNT_TWO] = ["ALICE", "BOB"];
const TRIMMED_SOURCE_VALUES: [&str; ROW_COUNT_TWO] = ["  hello  ", " world "];
const EXPECTED_TRIMMED_VALUES: [&str; ROW_COUNT_TWO] = ["hello", "world"];
const REGEX_SOURCE_VALUES: [&str; ROW_COUNT_TWO] = ["abc123", "def456"];
const INTEGER_SOURCE_VALUES: [i32; ROW_COUNT_TWO] = [42, 99];
const EXPECTED_INTEGER_STRINGS: [&str; ROW_COUNT_TWO] = ["42", "99"];

fn ensure_registry() {
    INIT.call_once(|| {
        seaglass_transformations::init::init_builtin_transformations();
    });
}

fn ok_or_return<T, E: std::fmt::Debug>(result: Result<T, E>, context: &str) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(error) => {
            assert!(false, "{context}: {error:?}");
            None
        }
    }
}

struct TransformRequest {
    type_name: &'static str,
    column: &'static str,
    params: Option<HashMap<String, String>>,
}

struct ColumnReadRequest {
    column_name: &'static str,
    context: &'static str,
}

fn make_transform(request: TransformRequest) -> Transformation {
    debug_assert!(!request.type_name.is_empty());
    debug_assert!(!request.column.is_empty());

    let mut transformation =
        Transformation::new(request.type_name, request.column, EMPTY_DESCRIPTION);
    transformation.params = request.params;
    transformation.enabled = true;
    transformation.index = TRANSFORMATION_INDEX_ZERO;
    transformation
}

fn string_values(dataframe: &DataFrame, request: ColumnReadRequest) -> Option<Vec<&str>> {
    debug_assert!(!request.column_name.is_empty());
    debug_assert!(!request.context.is_empty());

    let column = ok_or_return(dataframe.column(request.column_name), request.context)?;
    let strings = ok_or_return(column.str(), request.context)?;
    Some(strings.iter().flatten().collect())
}

#[test]
fn uppercase_transform_on_string_column() {
    debug_assert!(!COLUMN_NAME.is_empty());

    ensure_registry();
    let Some(dataframe) = ok_or_return(
        df!(COLUMN_NAME => ORIGINAL_LOWERCASE_NAMES),
        "lowercase name dataframe should build",
    ) else {
        return;
    };
    let transformation = make_transform(TransformRequest {
        type_name: TRANSFORMATION_UPPERCASE,
        column: COLUMN_NAME,
        params: None,
    });

    let Some(result) = ok_or_return(
        build_column_transformation(dataframe, &transformation),
        "uppercase transformation should succeed",
    ) else {
        return;
    };
    let Some(values) = string_values(
        &result,
        ColumnReadRequest {
            column_name: COLUMN_NAME,
            context: "uppercase output should stay utf8",
        },
    ) else {
        return;
    };
    assert_eq!(values, ORIGINAL_UPPERCASE_NAMES);
}

#[test]
fn lowercase_transform_on_string_column() {
    debug_assert!(!COLUMN_NAME.is_empty());

    ensure_registry();
    let Some(dataframe) = ok_or_return(
        df!(COLUMN_NAME => ORIGINAL_UPPERCASE_NAMES),
        "uppercase name dataframe should build",
    ) else {
        return;
    };
    let transformation = make_transform(TransformRequest {
        type_name: TRANSFORMATION_LOWERCASE,
        column: COLUMN_NAME,
        params: None,
    });

    let Some(result) = ok_or_return(
        build_column_transformation(dataframe, &transformation),
        "lowercase transformation should succeed",
    ) else {
        return;
    };
    let Some(values) = string_values(
        &result,
        ColumnReadRequest {
            column_name: COLUMN_NAME,
            context: "lowercase output should stay utf8",
        },
    ) else {
        return;
    };
    assert_eq!(values, ORIGINAL_LOWERCASE_NAMES);
}

#[test]
fn trim_transform_removes_whitespace() {
    debug_assert!(!COLUMN_STRING.is_empty());

    ensure_registry();
    let Some(dataframe) = ok_or_return(
        df!(COLUMN_STRING => TRIMMED_SOURCE_VALUES),
        "trim dataframe should build",
    ) else {
        return;
    };
    let transformation = make_transform(TransformRequest {
        type_name: TRANSFORMATION_TRIM,
        column: COLUMN_STRING,
        params: None,
    });

    let Some(result) = ok_or_return(
        build_column_transformation(dataframe, &transformation),
        "trim transformation should succeed",
    ) else {
        return;
    };
    let Some(values) = string_values(
        &result,
        ColumnReadRequest {
            column_name: COLUMN_STRING,
            context: "trim output should stay utf8",
        },
    ) else {
        return;
    };
    assert_eq!(values, EXPECTED_TRIMMED_VALUES);
}

#[test]
fn uppercase_auto_casts_int_to_string() {
    debug_assert!(!COLUMN_VALUE.is_empty());

    ensure_registry();
    let Some(dataframe) = ok_or_return(
        df!(COLUMN_VALUE => INTEGER_SOURCE_VALUES),
        "integer dataframe should build",
    ) else {
        return;
    };
    let transformation = make_transform(TransformRequest {
        type_name: TRANSFORMATION_UPPERCASE,
        column: COLUMN_VALUE,
        params: None,
    });

    let Some(result) = ok_or_return(
        build_column_transformation(dataframe, &transformation),
        "uppercase should auto-cast integers to strings",
    ) else {
        return;
    };
    let Some(values) = string_values(
        &result,
        ColumnReadRequest {
            column_name: COLUMN_VALUE,
            context: "auto-cast output should be utf8",
        },
    ) else {
        return;
    };
    assert_eq!(values, EXPECTED_INTEGER_STRINGS);
}

#[test]
fn regex_replace_transform() {
    ensure_registry();
    let Some(dataframe) = ok_or_return(
        df!(COLUMN_STRING => REGEX_SOURCE_VALUES),
        "regex source dataframe should build",
    ) else {
        return;
    };
    let mut params = HashMap::with_capacity(2);
    params.insert(PARAM_PATTERN.to_string(), DIGIT_PATTERN.to_string());
    params.insert(PARAM_REPLACEMENT.to_string(), REPLACEMENT_NUM.to_string());
    let transformation = make_transform(TransformRequest {
        type_name: TRANSFORMATION_REGEX_REPLACE,
        column: COLUMN_STRING,
        params: Some(params),
    });

    let Some(result) = ok_or_return(
        build_column_transformation(dataframe, &transformation),
        "regex replace transformation should succeed",
    ) else {
        return;
    };
    assert_eq!(result.height(), ROW_COUNT_TWO);
    assert!(result.column(COLUMN_STRING).is_ok());
}

#[test]
fn to_date_parses_valid_string_input() {
    ensure_registry();
    let Some(dataframe) = ok_or_return(
        df!(COLUMN_VALUE => [VALID_DATE_TEXT]),
        "date source dataframe should build",
    ) else {
        return;
    };
    let transformation = make_transform(TransformRequest {
        type_name: TRANSFORMATION_TO_DATE,
        column: COLUMN_VALUE,
        params: None,
    });

    let Some(result) = ok_or_return(
        build_column_transformation(dataframe, &transformation),
        "ToDate should parse a valid string",
    ) else {
        return;
    };
    let Some(column) = ok_or_return(
        result.column(COLUMN_VALUE),
        "ToDate output column should exist",
    ) else {
        return;
    };
    assert_eq!(column.dtype(), &DataType::Date);
}

#[test]
fn to_date_invalid_input_uses_stable_executor_error() {
    ensure_registry();
    let Some(dataframe) = ok_or_return(
        df!(COLUMN_VALUE => [INVALID_DATE_TEXT]),
        "invalid date source dataframe should build",
    ) else {
        return;
    };
    let transformation = make_transform(TransformRequest {
        type_name: TRANSFORMATION_TO_DATE,
        column: COLUMN_VALUE,
        params: None,
    });

    let error = build_column_transformation(dataframe, &transformation)
        .expect_err("ToDate must reject invalid strings");
    assert!(matches!(
        &error,
        ExecutorError::TransformationFailed(message) if message == STABLE_TEMPORAL_ERROR
    ));
    assert!(!error.to_string().contains("conversion from"));
}
