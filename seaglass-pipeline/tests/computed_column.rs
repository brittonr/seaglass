#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Integration tests for ComputedColumn transformation.
//!
//! Tests that ComputedColumn expressions produce correct values when applied
//! to real DataFrames via the lazy execution engine.

use polars::prelude::*;
use seaglass_pipeline::transformation_bridge;
use seaglass_types::parsed::TransformationType;
use seaglass_types::pipeline::transformation::Transformation;
use seaglass_types::pipeline::OutputMode;
use std::collections::HashMap;
use std::sync::Once;

const DEFAULT_TRANSFORM_INDEX: u32 = 0;
const PRICE_COLUMN: &str = "price";
const QUANTITY_COLUMN: &str = "quantity";
const TOTAL_COLUMN: &str = "total";
const PRICE_WITH_TAX_COLUMN: &str = "price_with_tax";
const FIRST_NAME_COLUMN: &str = "first_name";
const LAST_NAME_COLUMN: &str = "last_name";
const FULL_NAME_COLUMN: &str = "full_name";
const AGE_COLUMN: &str = "age";
const AGE_GROUP_COLUMN: &str = "age_group";
const PREFERRED_COLUMN: &str = "preferred";
const DISPLAY_NAME_COLUMN: &str = "display_name";
const A_COLUMN: &str = "a";
const B_COLUMN: &str = "b";
const PRODUCT_COLUMN: &str = "product";
const IS_ADULT_COLUMN: &str = "is_adult";
const NAME_COLUMN: &str = "name";
const BAD_RESULT_COLUMN: &str = "bad_result";
const DELTA_COLUMN: &str = "delta";
const ALICE_NAME: &str = "Alice";
const BOB_NAME: &str = "Bob";
const ALICE_AGE: i32 = 30;
const BOB_AGE: i32 = 25;
const MAGNITUDE_COLUMN: &str = "magnitude";
const FIRST_PRICE: f64 = 10.0;
const SECOND_PRICE: f64 = 20.0;
const THIRD_PRICE: f64 = 30.0;
const FIRST_QUANTITY: i32 = 2;
const SECOND_QUANTITY: i32 = 5;
const THIRD_QUANTITY: i32 = 3;
const FIRST_MULTIPLIER: f64 = 2.0;
const SECOND_MULTIPLIER: f64 = 5.0;
const THIRD_MULTIPLIER: f64 = 3.0;
const FIRST_TOTAL: f64 = 20.0;
const SECOND_TOTAL: f64 = 100.0;
const THIRD_TOTAL: f64 = 90.0;
const LARGE_PRICE: f64 = 100.0;
const LARGER_PRICE: f64 = 200.0;
const SMALL_PRICE: f64 = 50.0;
const FIRST_TAXED_PRICE: f64 = 108.0;
const SECOND_TAXED_PRICE: f64 = 216.0;
const THIRD_TAXED_PRICE: f64 = 54.0;
const FLOAT_TOLERANCE: f64 = 0.001;
const MINOR_AGE: i32 = 15;
const ADULT_AGE: i32 = 25;
const SENIOR_AGE: i32 = 70;
const UNDERAGE_AGE: i32 = 17;
const FIRST_DELTA: f64 = -10.0;
const SECOND_DELTA: f64 = 5.0;
const THIRD_DELTA: f64 = -3.5;
const FIRST_ABS_VALUE: f64 = 10.0;
const SECOND_ABS_VALUE: f64 = 5.0;
const THIRD_ABS_VALUE: f64 = 3.5;
const NULL_PRODUCT_EXPECTED: Option<f64> = None;
const FIRST_PRODUCT_EXPECTED: Option<f64> = Some(20.0);
const THIRD_PRODUCT_EXPECTED: Option<f64> = Some(90.0);
const EXPECTED_REPLACED_COLUMN_COUNT: usize = 1;
const EXPECTED_ADDED_COLUMN_COUNT: usize = 3;
const FIRST_DOUBLED_PRICE: f64 = 20.0;
const SECOND_DOUBLED_PRICE: f64 = 40.0;
const ADULT_CHECK_EXPRESSION: &str = "age >= 18";
const MULTIPLY_EXPRESSION: &str = "price * quantity";
const TAX_EXPRESSION: &str = "price * 1.08";
const CONCAT_EXPRESSION: &str = "CONCAT(first_name, ' ', last_name)";
const CASE_EXPRESSION: &str =
    "CASE WHEN age < 18 THEN 'minor' WHEN age >= 65 THEN 'senior' ELSE 'adult' END";
const COALESCE_EXPRESSION: &str = "COALESCE(preferred, first_name)";
const PRODUCT_EXPRESSION: &str = "a * b";
const DOUBLE_PRICE_EXPRESSION: &str = "price * 2";
const BAD_TYPE_EXPRESSION: &str = "name * 2";
const ABS_EXPRESSION: &str = "ABS(delta)";
const FIRST_NAME_VALUE: &str = "John";
const SECOND_NAME_VALUE: &str = "Jane";
const THIRD_NAME_VALUE: &str = "Bob";
const FIRST_LAST_NAME_VALUE: &str = "Doe";
const SECOND_LAST_NAME_VALUE: &str = "Smith";
const THIRD_LAST_NAME_VALUE: &str = "Jones";
const FULL_NAME_ONE: &str = "John Doe";
const FULL_NAME_TWO: &str = "Jane Smith";
const FULL_NAME_THREE: &str = "Bob Jones";
const NICKNAME_VALUE: &str = "Nick";
const BOB_DISPLAY_VALUE: &str = "Bob";
const FIRST_NAME_FALLBACK: &str = "Nicholas";
const SECOND_NAME_FALLBACK: &str = "Jane";
const THIRD_NAME_FALLBACK: &str = "Robert";
const DISPLAY_NAME_ONE: &str = "Nick";
const DISPLAY_NAME_TWO: &str = "Jane";
const DISPLAY_NAME_THREE: &str = "Bob";
const MINOR_LABEL: &str = "minor";
const ADULT_LABEL: &str = "adult";
const SENIOR_LABEL: &str = "senior";
const ERROR_COLUMN_NAME_FRAGMENT: &str = "name";

fn ok_or_return<T, E>(result: Result<T, E>, context: &str) -> Option<T> {
    assert!(result.is_ok(), "{context}");
    result.ok()
}

fn some_or_return<T>(value: Option<T>, context: &str) -> Option<T> {
    assert!(value.is_some(), "{context}");
    value
}

fn init() {
    static INIT: Once = Once::new();
    INIT.call_once(transformation_bridge::init_transformations);
}

struct ComputedColumnRequest<'a> {
    expression: &'a str,
    output_column: &'a str,
}

struct ColumnReadRequest<'a> {
    column_name: &'a str,
    context: &'a str,
}

fn computed_column(request: ComputedColumnRequest<'_>) -> Transformation {
    debug_assert!(!request.expression.is_empty());
    debug_assert!(!request.output_column.is_empty());

    let mut params = HashMap::with_capacity(2);
    params.insert("expression".to_string(), request.expression.to_string());
    params.insert(
        "output_column".to_string(),
        request.output_column.to_string(),
    );

    Transformation {
        type_name: TransformationType::ComputedColumn,
        column: request.output_column.to_string(),
        description: format!("Computed: {}", request.expression),
        enabled: true,
        params: Some(params),
        where_clause: None,
        validate: None,
        output_mode: OutputMode::CustomColumn(request.output_column.to_string()),
        index: DEFAULT_TRANSFORM_INDEX,
    }
}

fn computed_output_column(transformation: &Transformation) -> Option<&str> {
    assert!(
        matches!(&transformation.output_mode, OutputMode::CustomColumn(_)),
        "ComputedColumn should always use CustomColumn"
    );
    let OutputMode::CustomColumn(column_name) = &transformation.output_mode else {
        return None;
    };
    Some(column_name.as_str())
}

fn apply_computed_column(
    dataframe: &DataFrame,
    transformation: &Transformation,
) -> Option<DataFrame> {
    init();
    let expression = ok_or_return(
        transformation_bridge::execute_transformation_expr(transformation),
        "computed-column expression should parse",
    )?;
    let output_column = computed_output_column(transformation)?;
    ok_or_return(
        dataframe
            .clone()
            .lazy()
            .with_columns([expression.alias(output_column)])
            .collect(),
        "computed-column lazy frame should collect",
    )
}

fn float_values(dataframe: &DataFrame, request: ColumnReadRequest<'_>) -> Option<Vec<f64>> {
    debug_assert!(!request.column_name.is_empty());
    debug_assert!(!request.context.is_empty());

    let column = ok_or_return(dataframe.column(request.column_name), request.context)?;
    let float_column = ok_or_return(column.f64(), request.context)?;
    Some(float_column.into_no_null_iter().collect())
}

fn string_values(dataframe: &DataFrame, request: ColumnReadRequest<'_>) -> Option<Vec<String>> {
    debug_assert!(!request.column_name.is_empty());
    debug_assert!(!request.context.is_empty());

    let column = ok_or_return(dataframe.column(request.column_name), request.context)?;
    let string_column = ok_or_return(column.str(), request.context)?;
    Some(
        string_column
            .iter()
            .flatten()
            .map(str::to_string)
            .collect(),
    )
}

fn bool_values(dataframe: &DataFrame, request: ColumnReadRequest<'_>) -> Option<Vec<bool>> {
    debug_assert!(!request.column_name.is_empty());
    debug_assert!(!request.context.is_empty());

    let column = ok_or_return(dataframe.column(request.column_name), request.context)?;
    let bool_column = ok_or_return(column.bool(), request.context)?;
    Some(bool_column.iter().flatten().collect())
}

#[test]
fn test_arithmetic_multiply() {
    let Some(dataframe) = ok_or_return(
        df!(
            PRICE_COLUMN => &[FIRST_PRICE, SECOND_PRICE, THIRD_PRICE],
            QUANTITY_COLUMN => &[FIRST_QUANTITY, SECOND_QUANTITY, THIRD_QUANTITY],
        ),
        "multiply dataframe should build",
    ) else {
        return;
    };

    let transformation = computed_column(ComputedColumnRequest {
        expression: MULTIPLY_EXPRESSION,
        output_column: TOTAL_COLUMN,
    });
    let Some(result) = apply_computed_column(&dataframe, &transformation) else {
        return;
    };

    assert_eq!(result.width(), EXPECTED_ADDED_COLUMN_COUNT);
    let Some(values) = float_values(
        &result,
        ColumnReadRequest {
            column_name: TOTAL_COLUMN,
            context: "total column should read",
        },
    ) else {
        return;
    };
    assert_eq!(values, vec![FIRST_TOTAL, SECOND_TOTAL, THIRD_TOTAL]);
}

#[test]
fn test_arithmetic_with_literal() {
    let Some(dataframe) = ok_or_return(
        df!(PRICE_COLUMN => &[LARGE_PRICE, LARGER_PRICE, SMALL_PRICE]),
        "tax dataframe should build",
    ) else {
        return;
    };

    let transformation = computed_column(ComputedColumnRequest {
        expression: TAX_EXPRESSION,
        output_column: PRICE_WITH_TAX_COLUMN,
    });
    let Some(result) = apply_computed_column(&dataframe, &transformation) else {
        return;
    };

    let Some(values) = float_values(
        &result,
        ColumnReadRequest {
            column_name: PRICE_WITH_TAX_COLUMN,
            context: "price_with_tax column should read",
        },
    ) else {
        return;
    };
    assert!((values[0] - FIRST_TAXED_PRICE).abs() < FLOAT_TOLERANCE);
    assert!((values[1] - SECOND_TAXED_PRICE).abs() < FLOAT_TOLERANCE);
    assert!((values[2] - THIRD_TAXED_PRICE).abs() < FLOAT_TOLERANCE);
}

#[test]
fn test_string_concat() {
    let Some(dataframe) = ok_or_return(
        df!(
            FIRST_NAME_COLUMN => &[FIRST_NAME_VALUE, SECOND_NAME_VALUE, THIRD_NAME_VALUE],
            LAST_NAME_COLUMN => &[FIRST_LAST_NAME_VALUE, SECOND_LAST_NAME_VALUE, THIRD_LAST_NAME_VALUE],
        ),
        "concat dataframe should build",
    ) else {
        return;
    };

    let transformation = computed_column(ComputedColumnRequest {
        expression: CONCAT_EXPRESSION,
        output_column: FULL_NAME_COLUMN,
    });
    let Some(result) = apply_computed_column(&dataframe, &transformation) else {
        return;
    };

    assert_eq!(result.width(), EXPECTED_ADDED_COLUMN_COUNT);
    let Some(values) = string_values(
        &result,
        ColumnReadRequest {
            column_name: FULL_NAME_COLUMN,
            context: "full_name column should read",
        },
    ) else {
        return;
    };
    assert_eq!(
        values,
        vec![
            FULL_NAME_ONE.to_string(),
            FULL_NAME_TWO.to_string(),
            FULL_NAME_THREE.to_string(),
        ]
    );
}

#[test]
fn test_case_expression() {
    debug_assert!(CASE_EXPRESSION.contains("CASE"));

    let Some(dataframe) = ok_or_return(
        df!(AGE_COLUMN => &[MINOR_AGE, ADULT_AGE, SENIOR_AGE]),
        "case-expression dataframe should build",
    ) else {
        return;
    };

    let transformation = computed_column(ComputedColumnRequest {
        expression: CASE_EXPRESSION,
        output_column: AGE_GROUP_COLUMN,
    });
    let Some(result) = apply_computed_column(&dataframe, &transformation) else {
        return;
    };

    let Some(values) = string_values(
        &result,
        ColumnReadRequest {
            column_name: AGE_GROUP_COLUMN,
            context: "age_group column should read",
        },
    ) else {
        return;
    };
    assert_eq!(
        values,
        vec![
            MINOR_LABEL.to_string(),
            ADULT_LABEL.to_string(),
            SENIOR_LABEL.to_string(),
        ]
    );
}

#[test]
fn test_null_handling_coalesce() {
    debug_assert!(!COALESCE_EXPRESSION.is_empty());

    let Some(dataframe) = ok_or_return(
        df!(
            PREFERRED_COLUMN => &[Some(NICKNAME_VALUE), None, Some(BOB_DISPLAY_VALUE)],
            FIRST_NAME_COLUMN => &[FIRST_NAME_FALLBACK, SECOND_NAME_FALLBACK, THIRD_NAME_FALLBACK],
        ),
        "coalesce dataframe should build",
    ) else {
        return;
    };

    let transformation = computed_column(ComputedColumnRequest {
        expression: COALESCE_EXPRESSION,
        output_column: DISPLAY_NAME_COLUMN,
    });
    let Some(result) = apply_computed_column(&dataframe, &transformation) else {
        return;
    };

    let Some(values) = string_values(
        &result,
        ColumnReadRequest {
            column_name: DISPLAY_NAME_COLUMN,
            context: "display_name column should read",
        },
    ) else {
        return;
    };
    assert_eq!(
        values,
        vec![
            DISPLAY_NAME_ONE.to_string(),
            DISPLAY_NAME_TWO.to_string(),
            DISPLAY_NAME_THREE.to_string(),
        ]
    );
}

#[test]
fn test_null_propagation() {
    let Some(dataframe) = ok_or_return(
        df!(
            A_COLUMN => &[Some(FIRST_PRICE), None, Some(THIRD_PRICE)],
            B_COLUMN => &[FIRST_MULTIPLIER, SECOND_MULTIPLIER, THIRD_MULTIPLIER],
        ),
        "null-propagation dataframe should build",
    ) else {
        return;
    };

    let transformation = computed_column(ComputedColumnRequest {
        expression: PRODUCT_EXPRESSION,
        output_column: PRODUCT_COLUMN,
    });
    let Some(result) = apply_computed_column(&dataframe, &transformation) else {
        return;
    };

    let Some(column) = ok_or_return(result.column(PRODUCT_COLUMN), "product column should read")
    else {
        return;
    };
    let Some(float_column) = ok_or_return(column.f64(), "product values should be f64") else {
        return;
    };
    assert_eq!(float_column.get(0), FIRST_PRODUCT_EXPECTED);
    assert_eq!(float_column.get(1), NULL_PRODUCT_EXPECTED);
    assert_eq!(float_column.get(2), THIRD_PRODUCT_EXPECTED);
}

#[test]
fn test_boolean_comparison() {
    debug_assert!(ADULT_CHECK_EXPRESSION.contains(">="));

    let Some(dataframe) = ok_or_return(
        df!(AGE_COLUMN => &[MINOR_AGE, ADULT_AGE, UNDERAGE_AGE]),
        "boolean-comparison dataframe should build",
    ) else {
        return;
    };

    let transformation = computed_column(ComputedColumnRequest {
        expression: ADULT_CHECK_EXPRESSION,
        output_column: IS_ADULT_COLUMN,
    });
    let Some(result) = apply_computed_column(&dataframe, &transformation) else {
        return;
    };

    let Some(values) = bool_values(
        &result,
        ColumnReadRequest {
            column_name: IS_ADULT_COLUMN,
            context: "is_adult column should read",
        },
    ) else {
        return;
    };
    assert_eq!(values, vec![false, true, false]);
}

#[test]
fn test_output_column_replaces_existing() {
    let Some(dataframe) = ok_or_return(
        df!(PRICE_COLUMN => &[FIRST_PRICE, SECOND_PRICE]),
        "replace-price dataframe should build",
    ) else {
        return;
    };

    let transformation = computed_column(ComputedColumnRequest {
        expression: DOUBLE_PRICE_EXPRESSION,
        output_column: PRICE_COLUMN,
    });
    let Some(result) = apply_computed_column(&dataframe, &transformation) else {
        return;
    };

    assert_eq!(result.width(), EXPECTED_REPLACED_COLUMN_COUNT);
    let Some(values) = float_values(
        &result,
        ColumnReadRequest {
            column_name: PRICE_COLUMN,
            context: "replaced price column should read",
        },
    ) else {
        return;
    };
    assert_eq!(values, vec![FIRST_DOUBLED_PRICE, SECOND_DOUBLED_PRICE]);
}

#[test]
fn test_type_error_arithmetic_on_string() {
    let Some(dataframe) = ok_or_return(
        df!(
            NAME_COLUMN => &[ALICE_NAME, BOB_NAME],
            AGE_COLUMN => &[ALICE_AGE, BOB_AGE],
        ),
        "type-error dataframe should build",
    ) else {
        return;
    };

    init();
    let transformation = computed_column(ComputedColumnRequest {
        expression: BAD_TYPE_EXPRESSION,
        output_column: BAD_RESULT_COLUMN,
    });
    let expression = transformation_bridge::execute_transformation_expr(&transformation);
    assert!(expression.is_ok(), "parsing should succeed");

    let lazy_frame = dataframe.lazy();
    let Some(polars_schema) = ok_or_return(
        lazy_frame.clone().collect_schema(),
        "lazy schema should collect",
    ) else {
        return;
    };
    let schema = seaglass_sql::type_checker::schema_from_polars(&polars_schema);
    let Some(params) = some_or_return(
        transformation.params.as_ref(),
        "computed-column params should exist",
    ) else {
        return;
    };
    let Some(expression_text) = some_or_return(
        params.get("expression"),
        "computed-column expression param should exist",
    ) else {
        return;
    };
    let type_result = seaglass_sql::type_checker::check_expression_str(expression_text, &schema);
    assert!(
        type_result.is_err(),
        "type checker should catch string * int"
    );
    let Some(error) = type_result.err() else {
        return;
    };
    assert!(
        error.message.contains(ERROR_COLUMN_NAME_FRAGMENT),
        "error should name the column: {error}"
    );
    assert!(error.suggestion.is_some(), "should suggest a cast: {error}");
}

#[test]
fn test_abs_function() {
    debug_assert!(ABS_EXPRESSION.contains("ABS"));

    let Some(dataframe) = ok_or_return(
        df!(DELTA_COLUMN => &[FIRST_DELTA, SECOND_DELTA, THIRD_DELTA]),
        "abs dataframe should build",
    ) else {
        return;
    };

    let transformation = computed_column(ComputedColumnRequest {
        expression: ABS_EXPRESSION,
        output_column: MAGNITUDE_COLUMN,
    });
    let Some(result) = apply_computed_column(&dataframe, &transformation) else {
        return;
    };

    let Some(values) = float_values(
        &result,
        ColumnReadRequest {
            column_name: MAGNITUDE_COLUMN,
            context: "magnitude column should read",
        },
    ) else {
        return;
    };
    assert_eq!(
        values,
        vec![FIRST_ABS_VALUE, SECOND_ABS_VALUE, THIRD_ABS_VALUE]
    );
}

#[test]
fn computed_column_publishes_its_output_column_parameter() {
    use seaglass_pipeline::executor::{execute_pipeline_with_options, ExecutionOptions};
    use seaglass_types::pipeline::{InputSource, Node, Pipeline};

    init();
    let Some(input) = ok_or_return(
        df! {
            A_COLUMN => [1i64, 2],
            B_COLUMN => ["x", "y"],
        },
        "computed-column input should build",
    ) else {
        return;
    };

    let mut params = HashMap::with_capacity(2);
    params.insert("expression".to_string(), "a * 10".to_string());
    params.insert("output_column".to_string(), BAD_RESULT_COLUMN.to_string());
    let transformation = Transformation {
        type_name: TransformationType::ComputedColumn,
        column: "*".to_string(),
        description: "computed".to_string(),
        enabled: true,
        params: Some(params),
        where_clause: None,
        validate: None,
        output_mode: OutputMode::Replace,
        index: DEFAULT_TRANSFORM_INDEX,
    };

    let mut node = Node::new(("node_1").try_into().expect("valid fixture ID"), "Computed");
    node.input_source = InputSource::Original;
    node.transformations.push(transformation);
    let mut pipeline = Pipeline::new();
    pipeline.pipeline.push(node);

    let Some(result) = ok_or_return(
        execute_pipeline_with_options(
            &mut pipeline,
            Some(input),
            ExecutionOptions {
                fully_lazy_execution: true,
                ..ExecutionOptions::default()
            },
        ),
        "computed-column pipeline should execute",
    ) else {
        return;
    };
    let output = result.output.as_ref();
    let names = output
        .get_column_names()
        .iter()
        .map(|name| name.as_str().to_string())
        .collect::<Vec<_>>();

    assert_eq!(
        names,
        [A_COLUMN, B_COLUMN, BAD_RESULT_COLUMN],
        "ComputedColumn must publish params.output_column instead of the sentinel column"
    );
    let Some(values) = ok_or_return(
        output
            .column(BAD_RESULT_COLUMN)
            .and_then(|column| column.i64().cloned()),
        "computed column should be integer",
    ) else {
        return;
    };
    assert_eq!(
        values.into_no_null_iter().collect::<Vec<_>>(),
        [10, 20],
        "computed values should use the expression result"
    );
}
