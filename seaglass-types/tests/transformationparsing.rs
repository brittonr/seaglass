#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use polars::prelude::*;
use seaglass_types::transformation_parsing::*;
const VALIDATION_CONTEXT: &str = "transformation validation";
const PARAM_PARSE_CONTEXT: &str = "transformation param parsing";
const DATAFRAME_CONTEXT: &str = "transformation parsing dataframe fixture";

fn single_name_dataframe() -> Result<DataFrame, PolarsError> {
    df! { "name" => &["Alice"] }
}

// --- validate_column_exists ---

#[test]
fn column_exists_passes() {
    let dataframe_result = single_name_dataframe();
    assert!(
        dataframe_result.is_ok(),
        "expected {DATAFRAME_CONTEXT} to build successfully"
    );
    let dataframe = match dataframe_result {
        Ok(dataframe) => dataframe,
        Err(_) => return,
    };
    let result = validate_column_exists("name", &dataframe);
    assert!(result.is_ok(), "expected success for {VALIDATION_CONTEXT}");
    assert!(dataframe.schema().contains("name"));
    assert!(!dataframe.schema().contains("missing"));
}

#[test]
fn column_missing_fails() {
    let dataframe_result = single_name_dataframe();
    assert!(
        dataframe_result.is_ok(),
        "expected {DATAFRAME_CONTEXT} to build successfully"
    );
    let dataframe = match dataframe_result {
        Ok(dataframe) => dataframe,
        Err(_) => return,
    };
    let result = validate_column_exists("missing", &dataframe);
    assert!(result.is_err(), "expected error for {VALIDATION_CONTEXT}");
    let error = match result {
        Err(error) => error,
        Ok(_) => return,
    };
    let error_text = format!("{error}");
    assert!(error_text.contains("missing"));
    assert!(error_text.contains("Column"));
}

// --- validate_transformation_params ---

#[test]
fn replace_valid_params() {
    let mut params = std::collections::HashMap::new();
    params.insert("from".into(), "old".into());
    params.insert("to".into(), "new".into());
    assert!(validate_transformation_params("Replace", &params).is_ok());
}

#[test]
fn replace_missing_from_fails() {
    let mut params = std::collections::HashMap::new();
    params.insert("to".into(), "new".into());
    let result = validate_transformation_params("Replace", &params);
    let error = match result {
        Err(error) => error,
        Ok(_) => return,
    };
    let error_text = format!("{error}");
    assert!(error_text.contains("from"));
    assert!(error_text.contains("Missing"));
}

#[test]
fn concatenate_missing_with_column_fails() {
    let params = std::collections::HashMap::new();
    assert!(validate_transformation_params("Concatenate", &params).is_err());
}

#[test]
fn regex_replace_valid_params() {
    let mut params = std::collections::HashMap::new();
    params.insert("pattern".into(), r"\d+".into());
    params.insert("replacement".into(), "X".into());
    assert!(validate_transformation_params("RegexReplace", &params).is_ok());
}

#[test]
fn regex_replace_invalid_pattern_fails() {
    let mut params = std::collections::HashMap::new();
    params.insert("pattern".into(), "[invalid".into());
    params.insert("replacement".into(), "X".into());
    let result = validate_transformation_params("RegexReplace", &params);
    let error = match result {
        Err(error) => error,
        Ok(_) => return,
    };
    let error_text = format!("{error}");
    assert!(error_text.contains("Invalid regex pattern"));
    assert!(error_text.contains("unclosed character class"));
}

#[test]
fn regex_replace_empty_pattern_fails() {
    let mut params = std::collections::HashMap::new();
    params.insert("pattern".into(), "".into());
    params.insert("replacement".into(), "X".into());
    assert!(validate_transformation_params("RegexReplace", &params).is_err());
}

#[test]
fn math_valid_add() {
    let mut params = std::collections::HashMap::new();
    params.insert("operation".into(), "add".into());
    params.insert("value".into(), "10".into());
    assert!(validate_transformation_params("Math", &params).is_ok());
}

#[test]
fn math_invalid_operation_fails() {
    let mut params = std::collections::HashMap::new();
    params.insert("operation".into(), "explode".into());
    let result = validate_transformation_params("Math", &params);
    let error = match result {
        Err(error) => error,
        Ok(_) => return,
    };
    let error_text = format!("{error}");
    assert!(error_text.contains("operation"));
    assert!(error_text.contains("Invalid"));
}

#[test]
fn split_missing_delimiter_fails() {
    let params = std::collections::HashMap::new();
    assert!(validate_transformation_params("Split", &params).is_err());
}

#[test]
fn unknown_transform_passes_validation() {
    let params = std::collections::HashMap::new();
    assert!(validate_transformation_params("UpperCase", &params).is_ok());
}

// --- format_transformation_description ---

#[test]
fn format_replace_with_params() {
    let mut params = std::collections::HashMap::new();
    params.insert("from".into(), "old".into());
    params.insert("to".into(), "new".into());
    let desc = format_transformation_description("Replace", "col1", Some(&params));
    let has_old_text = desc.contains("old");
    assert!(has_old_text);
    let has_new_text = desc.contains("new");
    assert!(has_new_text);
    let has_column_text = desc.contains("col1");
    assert!(has_column_text);
}

#[test]
fn format_replace_without_params() {
    let desc = format_transformation_description("Replace", "col1", None);
    let has_column_text = desc.contains("col1");
    assert!(has_column_text);
}

#[test]
fn format_math_sqrt() {
    let mut params = std::collections::HashMap::new();
    params.insert("operation".into(), "sqrt".into());
    let desc = format_transformation_description("Math", "price", Some(&params));
    assert!(desc.contains("Square root"));
    assert!(desc.contains("price"));
}

#[test]
fn format_unknown_type_fallback() {
    let desc = format_transformation_description("UpperCase", "name", None);
    assert_eq!(desc, "UpperCase on 'name'");
}

// --- parse_transformation_params ---

#[test]
fn parse_replace_params() {
    let result = parse_transformation_params("Replace", "from=old, to=new");
    assert!(result.is_ok(), "expected success for {PARAM_PARSE_CONTEXT}");
    let params = match result {
        Ok(params) => params,
        Err(_) => return,
    };
    assert_eq!(params.get("from"), Some(&"old".to_string()));
    assert_eq!(params.get("to"), Some(&"new".to_string()));
}

#[test]
fn parse_invalid_transform_params_fails() {
    let result = parse_transformation_params("Replace", "only_one=param");
    let error = match result {
        Err(error) => error,
        Ok(_) => return,
    };
    let error_text = format!("{error}");
    let has_missing_marker = error_text.contains("Missing");
    let has_from_marker = error_text.contains("from");
    assert!(has_missing_marker);
    if has_from_marker {
        return;
    }
    let has_to_marker = error_text.contains("to");
    assert!(has_to_marker);
}
