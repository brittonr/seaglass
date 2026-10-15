type AdapterValue = crate::adapters::AdapterValue;
type HashMap<K, V> = std::collections::HashMap<K, V>;
type ValidationAdapter = super::ValidationAdapter;

fn row_with_name(value: &str) -> HashMap<String, AdapterValue> {
    HashMap::from([("name".to_string(), AdapterValue::String(value.to_string()))])
}

#[test]
fn like_treats_regex_metacharacters_as_literals() {
    let adapter = ValidationAdapter::new();
    let is_literal_match = adapter
        .validate_row("name LIKE 'a.c[1]'", &row_with_name("a.c[1]"))
        .expect("literal regex metacharacters should evaluate");
    let is_regex_wildcard_match = adapter
        .validate_row("name LIKE 'a.c[1]'", &row_with_name("abc1"))
        .expect("literal regex metacharacters should not create invalid regex");

    assert!(is_literal_match);
    assert!(!is_regex_wildcard_match);
}

#[test]
fn like_preserves_percent_and_underscore_wildcards() {
    let adapter = ValidationAdapter::new();
    let has_percent_match = adapter
        .validate_row("name LIKE 'a%z'", &row_with_name("abcz"))
        .expect("percent wildcard should evaluate");
    let has_underscore_match = adapter
        .validate_row("name LIKE 'a_c'", &row_with_name("abc"))
        .expect("underscore wildcard should evaluate");
    let is_underscore_two_char_match = adapter
        .validate_row("name LIKE 'a_c'", &row_with_name("abbc"))
        .expect("underscore wildcard should be exactly one character");

    assert!(has_percent_match);
    assert!(has_underscore_match);
    assert!(!is_underscore_two_char_match);
}

#[test]
fn null_predicate_propagates_missing_column_error() {
    let adapter = ValidationAdapter::new();
    let error = adapter
        .validate_row("missing IS NULL", &row_with_name("Alice"))
        .expect_err("missing IS NULL should not become a passing predicate");

    let message = error.to_string();
    assert!(message.contains("missing"));
}

#[test]
fn not_null_predicate_propagates_missing_column_error() {
    let adapter = ValidationAdapter::new();
    let error = adapter
        .validate_row("missing IS NOT NULL", &row_with_name("Alice"))
        .expect_err("missing IS NOT NULL should not become a failing predicate");

    let message = error.to_string();
    assert!(message.contains("missing"));
}

#[test]
fn null_predicate_preserves_valid_null_semantics() {
    let adapter = ValidationAdapter::new();
    let row = HashMap::from([("name".to_string(), AdapterValue::Null)]);

    let is_null = adapter
        .validate_row("name IS NULL", &row)
        .expect("valid IS NULL should evaluate");
    let has_non_null_value = adapter
        .validate_row("name IS NOT NULL", &row)
        .expect("valid IS NOT NULL should evaluate");

    assert!(is_null);
    assert!(!has_non_null_value);
}

#[test]
fn arithmetic_divide_by_zero_fails_closed() {
    let adapter = ValidationAdapter::new();
    let row = HashMap::new();
    let error = adapter
        .validate_row("10 / 0 = 0", &row)
        .expect_err("divide by zero must not be substituted with zero");

    assert!(error.to_string().contains("Division by zero"));
}

#[test]
fn arithmetic_modulo_by_zero_fails_closed() {
    let adapter = ValidationAdapter::new();
    let row = HashMap::new();
    let error = adapter
        .validate_row("10 % 0 = 0", &row)
        .expect_err("modulo by zero must not be substituted with zero");

    assert!(error.to_string().contains("Modulo by zero"));
}

#[test]
fn arithmetic_valid_divide_and_modulo_still_evaluate() {
    let adapter = ValidationAdapter::new();
    let row = HashMap::new();

    let is_divide_valid = adapter
        .validate_row("10 / 2 = 5", &row)
        .expect("valid division should evaluate");
    let is_modulo_valid = adapter
        .validate_row("10 % 3 = 1", &row)
        .expect("valid modulo should evaluate");

    assert!(is_divide_valid);
    assert!(is_modulo_valid);
}
