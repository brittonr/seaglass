//! Functional core: pure column type conversion logic.
//!
//! Validates type conversion inputs, maps UI type names to transformation types,
//! suggests conversions based on data patterns, and emits transformation intents.
//! Compatibility wrappers still build transformation structs for staged callers.
//! No framework, no I/O, no state management.

use seaglass_types::pipeline::{OutputMode, Transformation};
use thiserror::Error;

/// Errors from pure type conversion logic.
#[derive(Error, Debug)]
pub enum ColumnTypeError {
    #[error("Missing required field: {0}")]
    MissingField(&'static str),

    #[error("Unsupported column type: {0}")]
    UnsupportedType(String),

    #[error("Invalid format: expected {expected}, got {actual}")]
    InvalidFormat { expected: String, actual: String },

    #[error("Empty data")]
    EmptyData,
}

/// Supported column types for validation.
const VALID_TYPES: &[&str] = &["Text", "Integer", "Decimal", "Date", "DateTime", "Boolean"];

const SUGGESTION_CAPACITY: usize = 5;
const PREVIEW_EXAMPLE_LIMIT: usize = 3;
const DEFAULT_DATE_FORMAT: &str = "%Y-%m-%d";
const DEFAULT_DATETIME_FORMAT: &str = "%Y-%m-%d %H:%M:%S";
const FORMAT_PARAM: &str = "format";
const TYPE_CONVERSION_TRANSFORMATION_INDEX: u32 = 0;

/// Inputs required to validate a type conversion.
#[derive(Debug, Clone, Copy)]
pub struct ConversionInput<'a> {
    pub node_id: &'a str,
    pub column_name: &'a str,
    pub target_type: &'a str,
}

/// Source and destination types for a conversion check.
#[derive(Debug, Clone, Copy)]
pub struct ConversionPair<'a> {
    pub from_type: &'a str,
    pub to_type: &'a str,
}

/// Column and type requested by a display type-conversion action.
#[derive(Debug, Clone, Copy)]
pub struct TypeConversionSpec<'a> {
    pub column_name: &'a str,
    pub target_type: &'a str,
}

/// Pure transformation intent emitted by display column-type logic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TypeConversionIntent<'a> {
    pub column_name: &'a str,
    pub target_type: &'a str,
    pub format: Option<&'a str>,
}

impl TypeConversionIntent<'_> {
    /// Human-facing description used by compatibility transformation adapters.
    pub fn compatibility_description(&self) -> String {
        format!("Convert '{}' to {}", self.column_name, self.target_type)
    }
}

/// One invalid full-column conversion example.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversionInvalidExample {
    pub row_index: usize,
    pub value: String,
}

/// Bounded preview of whether column values can be converted to a target UI type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversionPreview {
    pub checked_count: usize,
    pub invalid_count: usize,
    pub invalid_examples: Vec<String>,
    pub invalid_example_rows: Vec<ConversionInvalidExample>,
}

impl ConversionPreview {
    pub fn can_apply(&self) -> bool {
        self.invalid_count == 0
    }

    pub fn summary(&self, target_type: &str) -> String {
        if self.checked_count == 0 {
            return format!("No non-empty values to preview for {target_type}");
        }
        if self.can_apply() {
            return format!(
                "Preview: {checked_count} full-column value(s) can convert to {target_type}",
                checked_count = self.checked_count
            );
        }
        format!(
            "Preview: {invalid_count} of {checked_count} full-column value(s) may fail converting to {target_type}",
            invalid_count = self.invalid_count,
            checked_count = self.checked_count
        )
    }

    pub fn invalid_examples_with_rows(&self) -> String {
        if self.invalid_example_rows.is_empty() {
            return self.invalid_examples.join(", ");
        }

        self.invalid_example_rows
            .iter()
            .map(|example| {
                format!(
                    "row {row}: {value}",
                    row = example.row_index.saturating_add(1),
                    value = example.value
                )
            })
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// Validate that conversion inputs are non-empty and the target type is supported.
pub fn validate_conversion_inputs(input: ConversionInput<'_>) -> Result<(), ColumnTypeError> {
    if input.node_id.trim().is_empty() {
        return Err(ColumnTypeError::MissingField("node_id"));
    }
    if input.column_name.trim().is_empty() {
        return Err(ColumnTypeError::MissingField("column_name"));
    }
    if input.target_type.trim().is_empty() {
        return Err(ColumnTypeError::MissingField("target_type"));
    }
    if !VALID_TYPES.contains(&input.target_type) {
        return Err(ColumnTypeError::UnsupportedType(input.target_type.into()));
    }
    Ok(())
}

/// Return the valid conversion targets for a given column type.
pub fn valid_conversions(current_type: &str) -> Result<Vec<&'static str>, ColumnTypeError> {
    if current_type.trim().is_empty() {
        return Err(ColumnTypeError::MissingField("current_type"));
    }
    match current_type {
        "Text" => Ok(vec!["Integer", "Decimal", "Date", "DateTime", "Boolean"]),
        "Integer" => Ok(vec!["Text", "Decimal", "Boolean"]),
        "Decimal" => Ok(vec!["Text", "Integer"]),
        "Date" => Ok(vec!["Text", "DateTime"]),
        "DateTime" => Ok(vec!["Text", "Date"]),
        "Boolean" => Ok(vec!["Text", "Integer"]),
        _ => Err(ColumnTypeError::UnsupportedType(current_type.into())),
    }
}

/// Map a UI type name to the corresponding transformation type name.
pub fn ui_type_to_transformation_type(ui_type: &str) -> Result<&'static str, ColumnTypeError> {
    match ui_type {
        "Text" => Ok("ToString"),
        "Integer" => Ok("ToInt"),
        "Decimal" => Ok("ToFloat"),
        "Date" => Ok("ToDate"),
        "DateTime" => Ok("ToDateTime"),
        "Boolean" => Ok("ToBoolean"),
        _ => Err(ColumnTypeError::UnsupportedType(ui_type.into())),
    }
}

/// Check whether converting from `from_type` to `to_type` is valid.
pub fn is_valid_conversion(conversion: ConversionPair<'_>) -> Result<bool, ColumnTypeError> {
    Ok(valid_conversions(conversion.from_type)?.contains(&conversion.to_type))
}

/// Build a pure type-conversion intent from display inputs.
pub fn type_conversion_intent(
    spec: TypeConversionSpec<'_>,
) -> Result<TypeConversionIntent<'_>, ColumnTypeError> {
    type_conversion_intent_with_format(spec, None)
}

/// Build a pure type-conversion intent with an optional parse format.
pub fn type_conversion_intent_with_format<'a>(
    spec: TypeConversionSpec<'a>,
    format: Option<&'a str>,
) -> Result<TypeConversionIntent<'a>, ColumnTypeError> {
    validate_type_conversion_spec(spec)?;
    Ok(TypeConversionIntent {
        column_name: spec.column_name,
        target_type: spec.target_type,
        format: conversion_format_param(spec.target_type, format),
    })
}

fn validate_type_conversion_spec(spec: TypeConversionSpec<'_>) -> Result<(), ColumnTypeError> {
    if spec.column_name.trim().is_empty() {
        return Err(ColumnTypeError::MissingField("column_name"));
    }
    if spec.target_type.trim().is_empty() {
        return Err(ColumnTypeError::MissingField("target_type"));
    }
    if !VALID_TYPES.contains(&spec.target_type) {
        return Err(ColumnTypeError::UnsupportedType(spec.target_type.into()));
    }
    Ok(())
}

/// Compatibility wrapper: build a `Transformation` for a type conversion.
pub fn build_type_conversion(
    spec: TypeConversionSpec<'_>,
) -> Result<Transformation, ColumnTypeError> {
    build_type_conversion_with_format(spec, None)
}

/// Compatibility wrapper: build a `Transformation` with an optional parse format.
pub fn build_type_conversion_with_format(
    spec: TypeConversionSpec<'_>,
    format: Option<&str>,
) -> Result<Transformation, ColumnTypeError> {
    let intent = type_conversion_intent_with_format(spec, format)?;
    let type_name = ui_type_to_transformation_type(intent.target_type)?;
    let description = format!(
        "Convert column '{}' to {}",
        intent.column_name, intent.target_type
    );
    let mut transformation = Transformation::new(type_name, intent.column_name, &description)
        .with_output_mode(OutputMode::Replace)
        .with_index(TYPE_CONVERSION_TRANSFORMATION_INDEX);

    if let Some(format) = intent.format {
        let mut params = std::collections::HashMap::new();
        params.insert(FORMAT_PARAM.to_string(), format.to_string());
        transformation = transformation.with_params(params);
    }

    Ok(transformation)
}

fn conversion_format_param<'a>(target_type: &str, format: Option<&'a str>) -> Option<&'a str> {
    match target_type {
        "Date" | "DateTime" => format.and_then(non_empty_format),
        _ => None,
    }
}

/// Preview a conversion against full column display values.
///
/// Empty and null display values are skipped because the executor can preserve them as nulls;
/// non-empty examples that cannot parse into the target type are reported before mutation.
pub fn preview_conversion(
    column_data: &[String],
    target_type: &str,
) -> Result<ConversionPreview, ColumnTypeError> {
    preview_conversion_with_format(column_data, target_type, None)
}

/// Preview a conversion against full column display values with an optional parse format.
pub fn preview_conversion_with_format(
    column_data: &[String],
    target_type: &str,
    format: Option<&str>,
) -> Result<ConversionPreview, ColumnTypeError> {
    if !VALID_TYPES.contains(&target_type) {
        return Err(ColumnTypeError::UnsupportedType(target_type.into()));
    }

    let mut invalid_examples = Vec::with_capacity(PREVIEW_EXAMPLE_LIMIT);
    let mut invalid_example_rows = Vec::with_capacity(PREVIEW_EXAMPLE_LIMIT);
    let mut checked_count = 0usize;
    let mut invalid_count = 0usize;

    for (row_index, value) in column_data.iter().map(|value| value.trim()).enumerate() {
        if should_skip_preview_value(value) {
            continue;
        }
        checked_count = checked_count.saturating_add(1);
        if !value_matches_target_type(value, target_type, format) {
            invalid_count = invalid_count.saturating_add(1);
            if invalid_examples.len() < PREVIEW_EXAMPLE_LIMIT {
                invalid_examples.push(value.to_string());
                invalid_example_rows.push(ConversionInvalidExample {
                    row_index,
                    value: value.to_string(),
                });
            }
        }
    }

    Ok(ConversionPreview {
        checked_count,
        invalid_count,
        invalid_examples,
        invalid_example_rows,
    })
}

fn should_skip_preview_value(value: &str) -> bool {
    value.is_empty() || value.eq_ignore_ascii_case("null")
}

const TYPE_MISMATCH_GUIDANCE: &str = "If this is a column type mismatch, use the column header type menu to convert the input column first (for example Text -> Integer/Decimal/Date/DateTime/Boolean), then rerun the transformation.";
const TYPE_MISMATCH_ERROR_MARKERS: &[&str] = &[
    "type mismatch",
    "column type mismatch",
    "invalid dtype",
    "dtype",
    "cannot cast",
    "could not cast",
    "invalid operation",
    "not supported for dtype",
];

/// Add user-facing conversion guidance to transformation execution errors that look type-related.
pub fn with_type_mismatch_guidance(error_message: &str) -> String {
    if error_message.contains(TYPE_MISMATCH_GUIDANCE) {
        return error_message.to_string();
    }

    let lower_error = error_message.to_lowercase();
    let looks_type_related = TYPE_MISMATCH_ERROR_MARKERS
        .iter()
        .any(|marker| lower_error.contains(marker));

    if looks_type_related {
        format!("{error_message} {TYPE_MISMATCH_GUIDANCE}")
    } else {
        error_message.to_string()
    }
}

fn value_matches_target_type(value: &str, target_type: &str, format: Option<&str>) -> bool {
    match target_type {
        "Text" => true,
        "Integer" => value.parse::<i64>().is_ok(),
        "Decimal" => value
            .parse::<f64>()
            .map(|parsed| parsed.is_finite())
            .unwrap_or(false),
        "Date" => parse_date(value, format),
        "DateTime" => parse_datetime(value, format),
        "Boolean" => parse_boolean(value),
        _ => false,
    }
}

fn parse_date(value: &str, format: Option<&str>) -> bool {
    let format = normalized_format(format, DEFAULT_DATE_FORMAT);
    chrono::NaiveDate::parse_from_str(value, format).is_ok()
}

fn parse_datetime(value: &str, format: Option<&str>) -> bool {
    if let Some(format) = format.and_then(non_empty_format) {
        return chrono::NaiveDateTime::parse_from_str(value, format).is_ok()
            || chrono::NaiveDate::parse_from_str(value, format).is_ok();
    }

    chrono::NaiveDate::parse_from_str(value, DEFAULT_DATE_FORMAT).is_ok()
        || chrono::NaiveDateTime::parse_from_str(value, DEFAULT_DATETIME_FORMAT).is_ok()
        || chrono::DateTime::parse_from_rfc3339(value).is_ok()
}

fn normalized_format<'a>(format: Option<&'a str>, default: &'a str) -> &'a str {
    format.and_then(non_empty_format).unwrap_or(default)
}

fn non_empty_format(format: &str) -> Option<&str> {
    let trimmed = format.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

fn parse_boolean(value: &str) -> bool {
    matches!(
        value.to_ascii_lowercase().as_str(),
        "true" | "false" | "1" | "0" | "yes" | "no"
    )
}

/// Suggest type conversions based on sample data values.
pub fn suggest_conversions(
    column_data: &[String],
    current_type: &str,
) -> Result<Vec<String>, ColumnTypeError> {
    if column_data.is_empty() {
        return Err(ColumnTypeError::EmptyData);
    }
    debug_assert!(!column_data.is_empty());

    let mut suggestions = Vec::with_capacity(SUGGESTION_CAPACITY);
    debug_assert!(suggestions.is_empty());
    debug_assert!(suggestions.capacity() >= SUGGESTION_CAPACITY);

    let is_all_numeric = column_data.iter().all(|v| v.parse::<f64>().is_ok());
    let is_all_boolean = column_data.iter().all(|v| {
        let lower = v.to_lowercase();
        matches!(lower.as_str(), "true" | "false" | "1" | "0" | "yes" | "no")
    });
    let is_all_dates = column_data.iter().all(|v| {
        chrono::NaiveDate::parse_from_str(v, "%Y-%m-%d").is_ok()
            || chrono::NaiveDateTime::parse_from_str(v, "%Y-%m-%d %H:%M:%S").is_ok()
    });

    match current_type {
        "Text" => {
            if is_all_numeric {
                suggestions.push("Integer".into());
                suggestions.push("Decimal".into());
            }
            if is_all_boolean {
                suggestions.push("Boolean".into());
            }
            if is_all_dates {
                suggestions.push("Date".into());
                suggestions.push("DateTime".into());
            }
        }
        "Integer" => {
            suggestions.push("Text".into());
            suggestions.push("Decimal".into());
            if column_data.iter().all(|v| matches!(v.as_str(), "0" | "1")) {
                suggestions.push("Boolean".into());
            }
        }
        _ => {
            suggestions.extend(
                valid_conversions(current_type)?
                    .iter()
                    .map(|s| s.to_string()),
            );
        }
    }

    Ok(suggestions)
}

/// Resolve which columns to use for an operation based on whether it needs all columns.
///
/// For operations that need all columns (like reordering), returns all available columns.
/// For selective operations, returns only the selected columns.
/// Pure function: no I/O, no side effects.
pub fn resolve_operation_columns(
    is_reorder_operation: bool,
    selected: &[String],
    available: &[String],
) -> Vec<String> {
    if is_reorder_operation {
        available.to_vec()
    } else {
        selected.to_vec()
    }
}

// Simple non-error-handling versions for backward compatibility with service layer

/// Get valid type conversions for a given column type (simple version).
pub fn get_valid_conversions(current_type: &str) -> Vec<&'static str> {
    match current_type {
        "Text" => vec!["Integer", "Decimal", "Date", "DateTime", "Boolean"],
        "Integer" => vec!["Text", "Decimal", "Boolean"],
        "Decimal" => vec!["Text", "Integer"],
        "Date" => vec!["Text", "DateTime"],
        "DateTime" => vec!["Text", "Date"],
        "Boolean" => vec!["Text", "Integer"],
        _ => Vec::new(),
    }
}

/// Convert UI type name to transformation type (simple version).
pub fn ui_type_to_transformation(ui_type: &str) -> Option<&'static str> {
    match ui_type {
        "Integer" => Some("ToInt"),
        "Decimal" => Some("ToFloat"),
        "Text" => Some("ToString"),
        "Date" => Some("ToDate"),
        "DateTime" => Some("ToDateTime"),
        "Boolean" => Some("ToBoolean"),
        _ => None,
    }
}

/// Check if a conversion is valid (simple version).
pub fn is_valid_conversion_simple(conversion: ConversionPair<'_>) -> bool {
    get_valid_conversions(conversion.from_type).contains(&conversion.to_type)
}

/// Compatibility wrapper: build a type conversion transformation for a column.
pub fn build_type_conversion_transformation(
    spec: TypeConversionSpec<'_>,
) -> Option<seaglass_types::pipeline::Transformation> {
    build_type_conversion_transformation_with_format(spec, None)
}

/// Compatibility wrapper: build a type conversion transformation with an optional parse format.
pub fn build_type_conversion_transformation_with_format(
    spec: TypeConversionSpec<'_>,
    format: Option<&str>,
) -> Option<seaglass_types::pipeline::Transformation> {
    let intent = type_conversion_intent_with_format(spec, format).ok()?;
    let type_name = ui_type_to_transformation(intent.target_type)?;
    let description = intent.compatibility_description();
    let mut transformation =
        seaglass_types::pipeline::Transformation::new(type_name, intent.column_name, &description);

    if let Some(format) = intent.format {
        let mut params = std::collections::HashMap::new();
        params.insert(FORMAT_PARAM.to_string(), format.to_string());
        transformation = transformation.with_params(params);
    }

    transformation = transformation.with_output_mode(seaglass_types::pipeline::OutputMode::Replace);
    Some(transformation)
}

#[cfg(test)]
mod tests {
    use super::{
        build_type_conversion, build_type_conversion_transformation,
        build_type_conversion_transformation_with_format, build_type_conversion_with_format,
        get_valid_conversions, preview_conversion, preview_conversion_with_format,
        type_conversion_intent, type_conversion_intent_with_format, ui_type_to_transformation,
        ui_type_to_transformation_type, with_type_mismatch_guidance, ColumnTypeError,
        ConversionInvalidExample, TypeConversionIntent, TypeConversionSpec,
    };

    #[test]
    fn maps_datetime_to_datetime_transformation() {
        assert_eq!(
            ui_type_to_transformation_type("DateTime").expect("DateTime type should map"),
            "ToDateTime"
        );
        assert_eq!(ui_type_to_transformation("DateTime"), Some("ToDateTime"));
    }

    #[test]
    fn text_columns_offer_datetime_conversion() {
        assert!(get_valid_conversions("Text").contains(&"DateTime"));
    }

    #[test]
    fn type_conversion_intent_carries_display_facts_without_pipeline_payload() {
        let intent = type_conversion_intent_with_format(
            TypeConversionSpec {
                column_name: "created_at",
                target_type: "DateTime",
            },
            Some(" %m/%d/%Y %H:%M "),
        )
        .expect("valid intent should build");

        assert_eq!(
            intent,
            TypeConversionIntent {
                column_name: "created_at",
                target_type: "DateTime",
                format: Some("%m/%d/%Y %H:%M"),
            }
        );
        assert_eq!(
            intent.compatibility_description(),
            "Convert 'created_at' to DateTime"
        );
    }

    #[test]
    fn type_conversion_intent_rejects_empty_column() {
        let error = type_conversion_intent(TypeConversionSpec {
            column_name: " ",
            target_type: "Integer",
        })
        .expect_err("empty column should fail closed");

        assert!(matches!(
            error,
            ColumnTypeError::MissingField("column_name")
        ));
    }

    #[test]
    fn type_conversion_intent_rejects_unsupported_type() {
        let error = type_conversion_intent(TypeConversionSpec {
            column_name: "quantity",
            target_type: "Geometry",
        })
        .expect_err("unsupported type should fail closed");

        assert!(matches!(error, ColumnTypeError::UnsupportedType(_)));
        assert!(error.to_string().contains("Geometry"));
    }

    #[test]
    fn compatibility_builder_rejects_empty_column_intent() {
        let transformation = build_type_conversion_transformation(TypeConversionSpec {
            column_name: "",
            target_type: "Integer",
        });

        assert!(transformation.is_none());
    }

    #[test]
    fn structural_dtype_labels_do_not_offer_implicit_text_conversion() {
        for dtype_label in ["List", "Array", "Struct", "Categorical", "Unknown"] {
            assert!(
                get_valid_conversions(dtype_label).is_empty(),
                "{dtype_label} should fail closed until explicit conversion UX exists"
            );
            assert_eq!(ui_type_to_transformation(dtype_label), None);
        }
    }

    #[test]
    fn builds_datetime_conversion_with_replace_output() {
        let transformation = build_type_conversion(TypeConversionSpec {
            column_name: "created_at",
            target_type: "DateTime",
        })
        .expect("DateTime conversion should build");

        assert_eq!(transformation.type_name.as_str(), "ToDateTime");
        assert_eq!(transformation.column, "created_at");
        assert!(
            transformation.params.is_none(),
            "blank DateTime format should leave backend inference enabled"
        );
    }

    #[test]
    fn builds_datetime_conversion_with_custom_format_param() {
        let transformation = build_type_conversion_with_format(
            TypeConversionSpec {
                column_name: "created_at",
                target_type: "DateTime",
            },
            Some("%m/%d/%Y %H:%M"),
        )
        .expect("DateTime conversion should build");

        assert_eq!(
            transformation
                .params
                .as_ref()
                .and_then(|params| params.get("format"))
                .map(String::as_str),
            Some("%m/%d/%Y %H:%M")
        );
    }

    #[test]
    fn compatibility_builder_keeps_date_and_datetime_distinct() {
        let date = build_type_conversion_transformation(TypeConversionSpec {
            column_name: "created_on",
            target_type: "Date",
        })
        .expect("Date conversion should build");
        let datetime = build_type_conversion_transformation(TypeConversionSpec {
            column_name: "created_at",
            target_type: "DateTime",
        })
        .expect("DateTime conversion should build");

        assert_eq!(date.type_name.as_str(), "ToDate");
        assert_eq!(datetime.type_name.as_str(), "ToDateTime");
    }

    #[test]
    fn previews_valid_full_column_values() {
        let values = vec!["1".to_string(), "2".to_string(), "null".to_string()];
        let preview = preview_conversion(&values, "Integer").expect("integer preview should run");

        assert!(preview.can_apply());
        assert_eq!(preview.checked_count, 2);
        assert_eq!(preview.invalid_count, 0);
        assert!(preview
            .summary("Integer")
            .contains("full-column value(s) can convert"));
    }

    #[test]
    fn previews_date_values_as_datetime_compatible() {
        let values = vec!["2026-01-01".to_string(), "2026-01-02".to_string()];
        let preview = preview_conversion(&values, "DateTime").expect("datetime preview should run");

        assert!(preview.can_apply());
        assert_eq!(preview.checked_count, 2);
    }

    #[test]
    fn previews_invalid_examples_before_apply() {
        let values = vec![
            "2026-01-01".to_string(),
            "not-a-date".to_string(),
            "also bad".to_string(),
        ];
        let preview = preview_conversion(&values, "Date").expect("date preview should run");

        assert!(!preview.can_apply());
        assert_eq!(preview.checked_count, 3);
        assert_eq!(preview.invalid_count, 2);
        assert_eq!(preview.invalid_examples, vec!["not-a-date", "also bad"]);
        assert_eq!(
            preview.invalid_example_rows,
            vec![
                ConversionInvalidExample {
                    row_index: 1,
                    value: "not-a-date".to_string()
                },
                ConversionInvalidExample {
                    row_index: 2,
                    value: "also bad".to_string()
                }
            ]
        );
        assert_eq!(
            preview.invalid_examples_with_rows(),
            "row 2: not-a-date, row 3: also bad"
        );
        assert!(preview.summary("Date").contains("may fail"));
    }

    #[test]
    fn previews_custom_date_format_before_apply() {
        let values = vec!["01/31/2026".to_string(), "02/01/2026".to_string()];

        let default_preview = preview_conversion(&values, "Date").expect("date preview should run");
        let custom_preview = preview_conversion_with_format(&values, "Date", Some("%m/%d/%Y"))
            .expect("custom date preview should run");

        assert!(!default_preview.can_apply());
        assert!(custom_preview.can_apply());
        assert_eq!(custom_preview.checked_count, 2);
    }

    #[test]
    fn previews_invalid_custom_date_format_before_apply() {
        let values = vec!["2026-01-01".to_string()];
        let preview = preview_conversion_with_format(&values, "Date", Some("%m/%d/%Y"))
            .expect("custom date preview should run");

        assert!(!preview.can_apply());
        assert_eq!(preview.checked_count, 1);
        assert_eq!(preview.invalid_count, 1);
        assert_eq!(preview.invalid_examples, vec!["2026-01-01"]);
    }

    #[test]
    fn compatibility_builder_keeps_datetime_format_param() {
        let transformation = build_type_conversion_transformation_with_format(
            TypeConversionSpec {
                column_name: "created_at",
                target_type: "DateTime",
            },
            Some("%m/%d/%Y %H:%M"),
        )
        .expect("DateTime conversion should build");

        assert_eq!(transformation.type_name.as_str(), "ToDateTime");
        assert_eq!(
            transformation
                .params
                .as_ref()
                .and_then(|params| params.get("format"))
                .map(String::as_str),
            Some("%m/%d/%Y %H:%M")
        );
    }

    #[test]
    fn type_mismatch_guidance_points_to_conversion_menu() {
        let guided = with_type_mismatch_guidance(
            "pipeline execution failed on backend 'polars': Type mismatch: expected Integer, found String",
        );

        assert!(guided.contains("column header type menu"));
        assert!(guided.contains("Text -> Integer/Decimal/Date/DateTime/Boolean"));
    }

    #[test]
    fn type_mismatch_guidance_is_not_duplicated_or_added_to_unrelated_errors() {
        let original = "Missing parameter 'columns' for SelectColumns transformation";
        assert_eq!(with_type_mismatch_guidance(original), original);

        let guided_once = with_type_mismatch_guidance("invalid dtype for arithmetic expression");
        let guided_twice = with_type_mismatch_guidance(&guided_once);
        assert_eq!(guided_once, guided_twice);
    }
}
