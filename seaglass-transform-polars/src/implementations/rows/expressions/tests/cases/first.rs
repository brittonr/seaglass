use super::super::*;

#[test]
fn test_metadata_name() {
    let t = ComputedColumnTransformation;
    assert_eq!(t.metadata().name, "ComputedColumn");
    assert_eq!(t.metadata().category, TransformationCategory::Data);
}

#[test]
fn test_execute_arithmetic() {
    let t = ComputedColumnTransformation;
    let args = TransformationArgs {
        column: "result".to_string(),
        params: HashMap::from([
            ("expression".to_string(), "price * quantity".to_string()),
            ("output_column".to_string(), "total".to_string()),
        ]),
        where_clause: None,
    };
    let expr = t.execute(&args);
    assert!(expr.is_ok(), "arithmetic expression should parse: {expr:?}");
}

#[test]
fn test_execute_string_function() {
    let t = ComputedColumnTransformation;
    let args = TransformationArgs {
        column: "result".to_string(),
        params: HashMap::from([
            (
                "expression".to_string(),
                "CONCAT(first_name, ' ', last_name)".to_string(),
            ),
            ("output_column".to_string(), "full_name".to_string()),
        ]),
        where_clause: None,
    };
    let expr = t.execute(&args);
    assert!(expr.is_ok(), "string function should parse: {expr:?}");
}

#[test]
fn test_execute_case_expression() {
    let t = ComputedColumnTransformation;
    let args = TransformationArgs {
        column: "result".to_string(),
        params: HashMap::from([
            (
                "expression".to_string(),
                "CASE WHEN age < 18 THEN 'minor' ELSE 'adult' END".to_string(),
            ),
            ("output_column".to_string(), "age_group".to_string()),
        ]),
        where_clause: None,
    };
    let expr = t.execute(&args);
    assert!(expr.is_ok(), "CASE expression should parse: {expr:?}");
}

#[test]
fn test_execute_coalesce() {
    let t = ComputedColumnTransformation;
    let args = TransformationArgs {
        column: "result".to_string(),
        params: HashMap::from([
            (
                "expression".to_string(),
                "COALESCE(preferred_name, first_name)".to_string(),
            ),
            ("output_column".to_string(), "display_name".to_string()),
        ]),
        where_clause: None,
    };
    let expr = t.execute(&args);
    assert!(expr.is_ok(), "COALESCE should parse: {expr:?}");
}

#[test]
fn test_execute_missing_expression() {
    let t = ComputedColumnTransformation;
    let args = TransformationArgs {
        column: "result".to_string(),
        params: HashMap::new(),
        where_clause: None,
    };
    let err = t.execute(&args).unwrap_err();
    assert!(
        err.to_string().contains("expression"),
        "error should mention missing expression param"
    );
}

#[test]
fn test_execute_empty_expression() {
    let t = ComputedColumnTransformation;
    let args = TransformationArgs {
        column: "result".to_string(),
        params: HashMap::from([
            ("expression".to_string(), "   ".to_string()),
            ("output_column".to_string(), "out".to_string()),
        ]),
        where_clause: None,
    };
    let err = t.execute(&args).unwrap_err();
    assert!(
        err.to_string().contains("empty"),
        "error should mention empty expression"
    );
}

#[test]
fn test_execute_invalid_syntax() {
    let t = ComputedColumnTransformation;
    let args = TransformationArgs {
        column: "result".to_string(),
        params: HashMap::from([
            ("expression".to_string(), "price *".to_string()),
            ("output_column".to_string(), "out".to_string()),
        ]),
        where_clause: None,
    };
    let err = t.execute(&args).unwrap_err();
    let has_parse_error_text = err.to_string().contains("parse error");
    let has_expression_text = err.to_string().contains("Expression");
    let is_parse_failure_indicated = has_parse_error_text || has_expression_text;
    assert!(
        is_parse_failure_indicated,
        "error should indicate parse failure: {err}"
    );
}
