#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use std::collections::HashMap;

use polars::prelude::*;
use seaglass_transform_polars::implementations::conditional_ops::{
    ConditionalCastTransformation, ConditionalReplaceTransformation,
};
use seaglass_transform_polars::implementations::data_ops::computed_column::ComputedColumnTransformation;
use seaglass_transform_polars::implementations::data_ops::FilterTransformation;
use seaglass_transform_polars::implementations::datetime_ops::parsing::ParseDateTransformation;
use seaglass_transform_polars::implementations::numeric_ops::arithmetic::AddTransformation as CompatibilityAddTransformation;
use seaglass_transform_polars::implementations::regex_ops::RegexExtractTransformation;
use seaglass_transform_polars::implementations::string_ops::advanced::RemoveNonAlphanumericTransformation;
use seaglass_transform_polars::implementations::string_ops::basic::{
    TrimTransformation, UpperCaseTransformation,
};
use seaglass_transform_polars::implementations::type_ops::ToIntTransformation;
use seaglass_transform_polars::numeric_owner::arithmetic::AddTransformation;
use seaglass_transform_polars::{TransformationArgs, TransformationDefinition};
use seaglass_types::errors::SchemaError;

const NAME_COLUMN: &str = "name";
const AMOUNT_COLUMN: &str = "amount";
const CODE_COLUMN: &str = "code";
const NUMBER_TEXT_COLUMN: &str = "number_text";
const OUTPUT_COLUMN: &str = "out";
const FIRST_NAME_INPUT: &str = "Alice";
const SECOND_NAME_INPUT: &str = "Bob";
const FIRST_NAME_OUTPUT: &str = "ALICE";
const SECOND_NAME_OUTPUT: &str = "BOB";
const FIRST_AMOUNT_INPUT: f64 = 1.0;
const SECOND_AMOUNT_INPUT: f64 = 2.0;
const ADD_VALUE_TEXT: &str = "2.5";
const FIRST_AMOUNT_OUTPUT: f64 = 3.5;
const SECOND_AMOUNT_OUTPUT: f64 = 4.5;
const FIRST_CODE_INPUT: &str = "item-42";
const SECOND_CODE_INPUT: &str = "item-77";
const FIRST_CODE_OUTPUT: &str = "42";
const SECOND_CODE_OUTPUT: &str = "77";
const REGEX_DIGITS: &str = r"\d+";
const INVALID_REGEX: &str = "(";
const FIRST_NUMBER_TEXT: &str = "12";
const SECOND_NUMBER_TEXT: &str = "34";
const FIRST_NUMBER_OUTPUT: i64 = 12;
const SECOND_NUMBER_OUTPUT: i64 = 34;
const BAD_CAST_NULL_COUNT: usize = 1;
const FIRST_BAD_CAST_ROW: usize = 0;
const STATUS_COLUMN: &str = "status";
const PRICE_COLUMN: &str = "price";
const QUANTITY_COLUMN: &str = "quantity";
const DATE_TEXT_COLUMN: &str = "date_text";
const MISSING_COLUMN: &str = "missing";
const BAD_NUMBER_TEXT: &str = "not_an_integer";
const STATUS_ACTIVE: &str = "active";
const STATUS_ARCHIVED: &str = "archived";
const FILTER_ACTIVE_STATUS: &str = "status = 'active'";
const COMPUTED_EXPRESSION: &str = "price * quantity";
const CONDITIONAL_AMOUNT: &str = "amount > 1.0";
const CONDITIONAL_LOW: &str = "low";
const CONDITIONAL_HIGH: &str = "high";
const FIRST_PRICE_INPUT: f64 = 10.0;
const SECOND_PRICE_INPUT: f64 = 15.0;
const FIRST_QUANTITY_INPUT: f64 = 2.0;
const SECOND_QUANTITY_INPUT: f64 = 3.0;
const FIRST_TOTAL_OUTPUT: f64 = 20.0;
const SECOND_TOTAL_OUTPUT: f64 = 45.0;
const FIRST_DATE_TEXT: &str = "2026-05-28";
const SECOND_DATE_TEXT: &str = "2026-05-29";
const DATE_FORMAT: &str = "%Y-%m-%d";
const PARAM_VALUE: &str = "value";
const PARAM_PATTERN: &str = "pattern";
const PARAM_CONDITION: &str = "condition";
const PARAM_IF_TRUE: &str = "if_true";
const PARAM_IF_FALSE: &str = "if_false";
const PARAM_TO_TYPE: &str = "to_type";
const INVALID_CAST_TYPE: &str = "Money";
const PARAM_EXPRESSION: &str = "expression";
const PARAM_OUTPUT_COLUMN: &str = "output_column";
const PARAM_FORMAT: &str = "format";
const PADDED_TEXT_INPUT: &str = " \t padded body \n";
const NBSP_TEXT_INPUT: &std::primitive::str = "\u{a0}nbsp body\u{a0}";
const PADDED_TEXT_OUTPUT: &str = "padded body";
const NBSP_TEXT_OUTPUT: &str = "nbsp body";
const UNICODE_TEXT_INPUT: &str = "caf\u{e9} \u{2014} \u{6771}\u{4eac}!";
const UNICODE_TEXT_OUTPUT: &str = "caf\u{e9}\u{6771}\u{4eac}";
const COMBINING_TEXT_INPUT: &str = "nai\u{308}ve?";
const COMBINING_TEXT_OUTPUT: &str = "nai\u{308}ve";

#[test]
fn data_row_family_filter_executes_through_package_boundary() -> Result<(), String> {
    let transformation = FilterTransformation;
    let expr = transformation
        .execute(&args_with_where(
            STATUS_COLUMN,
            HashMap::new(),
            FILTER_ACTIVE_STATUS,
        ))
        .map_err(|error| error.to_string())?;
    let output = filter_expr(status_dataframe()?, expr)?;

    assert_eq!(
        string_values(
            output
                .column(STATUS_COLUMN)
                .map_err(|error| error.to_string())?
        )?,
        vec![STATUS_ACTIVE]
    );
    Ok(())
}

#[test]
fn schema_family_computed_column_executes_through_package_boundary() -> Result<(), String> {
    let transformation = ComputedColumnTransformation;
    let expr = transformation
        .execute(&args(
            PRICE_COLUMN,
            HashMap::from([
                (
                    PARAM_EXPRESSION.to_string(),
                    COMPUTED_EXPRESSION.to_string(),
                ),
                (PARAM_OUTPUT_COLUMN.to_string(), OUTPUT_COLUMN.to_string()),
            ]),
        ))
        .map_err(|error| error.to_string())?;
    let output = select_expr(sales_dataframe()?, expr)?;

    assert_eq!(
        float_values(
            output
                .column(OUTPUT_COLUMN)
                .map_err(|error| error.to_string())?
        )?,
        vec![FIRST_TOTAL_OUTPUT, SECOND_TOTAL_OUTPUT]
    );
    Ok(())
}

#[test]
fn conditional_family_replace_executes_through_package_boundary() -> Result<(), String> {
    let transformation = ConditionalReplaceTransformation;
    let expr = transformation
        .execute(&args(
            AMOUNT_COLUMN,
            HashMap::from([
                (PARAM_CONDITION.to_string(), CONDITIONAL_AMOUNT.to_string()),
                (PARAM_IF_TRUE.to_string(), CONDITIONAL_HIGH.to_string()),
                (PARAM_IF_FALSE.to_string(), CONDITIONAL_LOW.to_string()),
            ]),
        ))
        .map_err(|error| error.to_string())?;
    let output = select_expr(amount_dataframe()?, expr)?;

    assert_eq!(
        string_values(
            output
                .column(OUTPUT_COLUMN)
                .map_err(|error| error.to_string())?
        )?,
        vec![CONDITIONAL_LOW, CONDITIONAL_HIGH]
    );
    Ok(())
}

#[test]
fn string_family_uppercase_executes_through_package_boundary() -> Result<(), String> {
    let transformation = UpperCaseTransformation;
    let expr = transformation
        .execute(&args(NAME_COLUMN, HashMap::new()))
        .map_err(|error| error.to_string())?;
    let output = select_expr(name_dataframe()?, expr)?;

    assert_eq!(
        string_values(
            output
                .column(OUTPUT_COLUMN)
                .map_err(|error| error.to_string())?
        )?,
        vec![FIRST_NAME_OUTPUT, SECOND_NAME_OUTPUT]
    );
    Ok(())
}

#[test]
fn trim_strips_unicode_whitespace_through_package_boundary() -> Result<(), String> {
    let dataframe = df! {
        NAME_COLUMN => &[PADDED_TEXT_INPUT, NBSP_TEXT_INPUT],
    }
    .map_err(|error| error.to_string())?;
    let expr = TrimTransformation
        .execute(&args(NAME_COLUMN, HashMap::new()))
        .map_err(|error| error.to_string())?;
    let output = select_expr(dataframe, expr)?;

    assert_eq!(
        string_values(
            output
                .column(OUTPUT_COLUMN)
                .map_err(|error| error.to_string())?
        )?,
        vec![PADDED_TEXT_OUTPUT, NBSP_TEXT_OUTPUT]
    );
    Ok(())
}

#[test]
fn remove_non_alphanumeric_keeps_unicode_letters_through_package_boundary() -> Result<(), String> {
    let dataframe = df! {
        NAME_COLUMN => &[UNICODE_TEXT_INPUT, COMBINING_TEXT_INPUT],
    }
    .map_err(|error| error.to_string())?;
    let expr = RemoveNonAlphanumericTransformation
        .execute(&args(NAME_COLUMN, HashMap::new()))
        .map_err(|error| error.to_string())?;
    let output = select_expr(dataframe, expr)?;

    assert_eq!(
        string_values(
            output
                .column(OUTPUT_COLUMN)
                .map_err(|error| error.to_string())?
        )?,
        vec![UNICODE_TEXT_OUTPUT, COMBINING_TEXT_OUTPUT]
    );
    Ok(())
}

#[test]
fn numeric_family_add_executes_through_package_boundary() -> Result<(), String> {
    let transformation = AddTransformation;
    let expr = transformation
        .execute(&args(
            AMOUNT_COLUMN,
            HashMap::from([(PARAM_VALUE.to_string(), ADD_VALUE_TEXT.to_string())]),
        ))
        .map_err(|error| error.to_string())?;
    let output = select_expr(amount_dataframe()?, expr)?;

    assert_eq!(
        float_values(
            output
                .column(OUTPUT_COLUMN)
                .map_err(|error| error.to_string())?
        )?,
        vec![FIRST_AMOUNT_OUTPUT, SECOND_AMOUNT_OUTPUT]
    );
    Ok(())
}

#[test]
fn numeric_family_add_rejects_unconvertible_text_instead_of_nulling() -> Result<(), String> {
    let transformation = AddTransformation;
    let expr = transformation
        .execute(&args(
            NUMBER_TEXT_COLUMN,
            HashMap::from([(PARAM_VALUE.to_string(), ADD_VALUE_TEXT.to_string())]),
        ))
        .map_err(|error| error.to_string())?;

    let error = select_expr(bad_number_text_dataframe()?, expr)
        .expect_err("unconvertible numeric input must fail instead of becoming null");

    assert!(
        error.contains("conversion from `str` to `f64` failed"),
        "error should name the failed conversion: {error}"
    );
    Ok(())
}

#[test]
fn numeric_family_add_compatibility_path_matches_owner_api() -> Result<(), String> {
    let owner_expr = AddTransformation
        .execute(&args(
            AMOUNT_COLUMN,
            HashMap::from([(PARAM_VALUE.to_string(), ADD_VALUE_TEXT.to_string())]),
        ))
        .map_err(|error| error.to_string())?;
    let compatibility_expr = CompatibilityAddTransformation
        .execute(&args(
            AMOUNT_COLUMN,
            HashMap::from([(PARAM_VALUE.to_string(), ADD_VALUE_TEXT.to_string())]),
        ))
        .map_err(|error| error.to_string())?;
    let owner_output = select_expr(amount_dataframe()?, owner_expr)?;
    let compatibility_output = select_expr(amount_dataframe()?, compatibility_expr)?;

    assert_eq!(
        float_values(
            owner_output
                .column(OUTPUT_COLUMN)
                .map_err(|error| error.to_string())?
        )?,
        float_values(
            compatibility_output
                .column(OUTPUT_COLUMN)
                .map_err(|error| error.to_string())?
        )?
    );
    Ok(())
}

#[test]
fn regex_family_extract_executes_through_package_boundary() -> Result<(), String> {
    let transformation = RegexExtractTransformation;
    let expr = transformation
        .execute(&args(
            CODE_COLUMN,
            HashMap::from([(PARAM_PATTERN.to_string(), REGEX_DIGITS.to_string())]),
        ))
        .map_err(|error| error.to_string())?;
    let output = select_expr(code_dataframe()?, expr)?;

    assert_eq!(
        string_values(
            output
                .column(OUTPUT_COLUMN)
                .map_err(|error| error.to_string())?
        )?,
        vec![FIRST_CODE_OUTPUT, SECOND_CODE_OUTPUT]
    );
    Ok(())
}

#[test]
fn datetime_family_parse_date_executes_through_package_boundary() -> Result<(), String> {
    let transformation = ParseDateTransformation;
    let expr = transformation
        .execute(&args(
            DATE_TEXT_COLUMN,
            HashMap::from([(PARAM_FORMAT.to_string(), DATE_FORMAT.to_string())]),
        ))
        .map_err(|error| error.to_string())?;
    let output = select_expr(date_text_dataframe()?, expr)?;

    assert_eq!(
        output
            .column(OUTPUT_COLUMN)
            .map_err(|error| error.to_string())?
            .dtype(),
        &DataType::Date
    );
    Ok(())
}

#[test]
fn type_family_to_int_executes_through_package_boundary() -> Result<(), String> {
    let transformation = ToIntTransformation;
    let expr = transformation
        .execute(&args(NUMBER_TEXT_COLUMN, HashMap::new()))
        .map_err(|error| error.to_string())?;
    let output = select_expr(number_text_dataframe()?, expr)?;

    assert_eq!(
        integer_values(
            output
                .column(OUTPUT_COLUMN)
                .map_err(|error| error.to_string())?
        )?,
        vec![FIRST_NUMBER_OUTPUT, SECOND_NUMBER_OUTPUT]
    );
    Ok(())
}

#[test]
fn package_boundary_maps_missing_numeric_parameter() {
    let transformation = AddTransformation;
    let error = transformation
        .execute(&args(AMOUNT_COLUMN, HashMap::new()))
        .expect_err("missing numeric value must fail");

    assert!(matches!(error, SchemaError::MissingParameter { .. }));
    assert!(error.to_string().contains(PARAM_VALUE));
}

#[test]
fn package_boundary_maps_missing_column_polars_error() -> Result<(), String> {
    let transformation = UpperCaseTransformation;
    let expr = transformation
        .execute(&args(MISSING_COLUMN, HashMap::new()))
        .map_err(|error| error.to_string())?;
    let error = select_expr(name_dataframe()?, expr).expect_err("missing column must fail");

    assert!(error.contains(MISSING_COLUMN));
    Ok(())
}

#[test]
fn package_boundary_exposes_bad_cast_as_null_output() -> Result<(), String> {
    let transformation = ToIntTransformation;
    let expr = transformation
        .execute(&args(NUMBER_TEXT_COLUMN, HashMap::new()))
        .map_err(|error| error.to_string())?;
    let output = select_expr(bad_number_text_dataframe()?, expr)?;
    let output_column = output
        .column(OUTPUT_COLUMN)
        .map_err(|error| error.to_string())?
        .i64()
        .map_err(|error| error.to_string())?;

    assert_eq!(output_column.null_count(), BAD_CAST_NULL_COUNT);
    assert_eq!(output_column.get(FIRST_BAD_CAST_ROW), None);
    Ok(())
}

#[test]
fn package_boundary_maps_invalid_cast_type_parameter() {
    let transformation = ConditionalCastTransformation;
    let error = transformation
        .execute(&args(
            NUMBER_TEXT_COLUMN,
            HashMap::from([
                (PARAM_CONDITION.to_string(), CONDITIONAL_AMOUNT.to_string()),
                (PARAM_TO_TYPE.to_string(), INVALID_CAST_TYPE.to_string()),
            ]),
        ))
        .expect_err("invalid cast type must fail");

    assert!(matches!(error, SchemaError::InvalidParameterValue { .. }));
    assert!(error.to_string().contains(PARAM_TO_TYPE));
}

#[test]
fn package_boundary_maps_invalid_regex_parameter() {
    let transformation = RegexExtractTransformation;
    let error = transformation
        .execute(&args(
            CODE_COLUMN,
            HashMap::from([(PARAM_PATTERN.to_string(), INVALID_REGEX.to_string())]),
        ))
        .expect_err("invalid regex must fail");

    assert!(matches!(error, SchemaError::InvalidParameterValue { .. }));
    assert!(error.to_string().contains(PARAM_PATTERN));
}

fn args(column: &str, params: HashMap<String, String>) -> TransformationArgs {
    TransformationArgs {
        column: column.to_string(),
        params,
        where_clause: None,
    }
}

fn args_with_where(
    column: &str,
    params: HashMap<String, String>,
    where_clause: &str,
) -> TransformationArgs {
    TransformationArgs {
        column: column.to_string(),
        params,
        where_clause: Some(where_clause.to_string()),
    }
}

fn status_dataframe() -> Result<DataFrame, String> {
    df! {
        STATUS_COLUMN => &[STATUS_ACTIVE, STATUS_ARCHIVED],
    }
    .map_err(|error| error.to_string())
}

fn sales_dataframe() -> Result<DataFrame, String> {
    df! {
        PRICE_COLUMN => &[FIRST_PRICE_INPUT, SECOND_PRICE_INPUT],
        QUANTITY_COLUMN => &[FIRST_QUANTITY_INPUT, SECOND_QUANTITY_INPUT],
    }
    .map_err(|error| error.to_string())
}

fn name_dataframe() -> Result<DataFrame, String> {
    df! {
        NAME_COLUMN => &[FIRST_NAME_INPUT, SECOND_NAME_INPUT],
    }
    .map_err(|error| error.to_string())
}

fn amount_dataframe() -> Result<DataFrame, String> {
    df! {
        AMOUNT_COLUMN => &[FIRST_AMOUNT_INPUT, SECOND_AMOUNT_INPUT],
    }
    .map_err(|error| error.to_string())
}

fn code_dataframe() -> Result<DataFrame, String> {
    df! {
        CODE_COLUMN => &[FIRST_CODE_INPUT, SECOND_CODE_INPUT],
    }
    .map_err(|error| error.to_string())
}

fn number_text_dataframe() -> Result<DataFrame, String> {
    df! {
        NUMBER_TEXT_COLUMN => &[FIRST_NUMBER_TEXT, SECOND_NUMBER_TEXT],
    }
    .map_err(|error| error.to_string())
}

fn bad_number_text_dataframe() -> Result<DataFrame, String> {
    df! {
        NUMBER_TEXT_COLUMN => &[BAD_NUMBER_TEXT],
    }
    .map_err(|error| error.to_string())
}

fn date_text_dataframe() -> Result<DataFrame, String> {
    df! {
        DATE_TEXT_COLUMN => &[FIRST_DATE_TEXT, SECOND_DATE_TEXT],
    }
    .map_err(|error| error.to_string())
}

fn select_expr(dataframe: DataFrame, expr: Expr) -> Result<DataFrame, String> {
    dataframe
        .lazy()
        .select([expr.alias(OUTPUT_COLUMN)])
        .collect()
        .map_err(|error| error.to_string())
}

fn filter_expr(dataframe: DataFrame, expr: Expr) -> Result<DataFrame, String> {
    dataframe
        .lazy()
        .filter(expr)
        .collect()
        .map_err(|error| error.to_string())
}

fn string_values(column: &Column) -> Result<Vec<&str>, String> {
    column
        .str()
        .map(|values| values.iter().flatten().collect())
        .map_err(|error| error.to_string())
}

fn float_values(column: &Column) -> Result<Vec<f64>, String> {
    column
        .f64()
        .map(|values| values.into_no_null_iter().collect())
        .map_err(|error| error.to_string())
}

fn integer_values(column: &Column) -> Result<Vec<i64>, String> {
    column
        .i64()
        .map(|values| values.into_no_null_iter().collect())
        .map_err(|error| error.to_string())
}
