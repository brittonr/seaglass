#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Tests for autocomplete context detection and suggestion generation

// --- Context parsing ---

#[test]
fn empty_input_expects_column() {
    assert_eq!(
        seaglass_sql::autocomplete::context::parse_sql_context("", 0u32),
        seaglass_sql::autocomplete::types::SqlContext::ExpectingColumn
    );
}

#[test]
fn after_column_expects_operator() {
    assert_eq!(
        seaglass_sql::autocomplete::context::parse_sql_context("age", 3u32),
        seaglass_sql::autocomplete::types::SqlContext::ExpectingOperator
    );
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn after_operator_expects_value() {
    assert_eq!(
        seaglass_sql::autocomplete::context::parse_sql_context("age > ", 6u32),
        seaglass_sql::autocomplete::types::SqlContext::ExpectingValue
    );
}

#[test]
fn after_equals_expects_value() {
    assert_eq!(
        seaglass_sql::autocomplete::context::parse_sql_context("name = ", 7u32),
        seaglass_sql::autocomplete::types::SqlContext::ExpectingValue
    );
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn after_condition_expects_logical() {
    assert_eq!(
        seaglass_sql::autocomplete::context::parse_sql_context("age > 18 ", 9u32),
        seaglass_sql::autocomplete::types::SqlContext::ExpectingLogicalOperator
    );
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn after_and_expects_column() {
    assert_eq!(
        seaglass_sql::autocomplete::context::parse_sql_context("age > 18 AND ", 13u32),
        seaglass_sql::autocomplete::types::SqlContext::ExpectingColumn
    );
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn after_or_expects_column() {
    assert_eq!(
        seaglass_sql::autocomplete::context::parse_sql_context("age > 18 OR ", 12u32),
        seaglass_sql::autocomplete::types::SqlContext::ExpectingColumn
    );
}

#[test]
fn after_not_expects_column() {
    assert_eq!(
        seaglass_sql::autocomplete::context::parse_sql_context("NOT ", 4u32),
        seaglass_sql::autocomplete::types::SqlContext::ExpectingColumn
    );
}

#[test]
fn inside_string_single_quote() {
    assert_eq!(
        seaglass_sql::autocomplete::context::parse_sql_context("name = 'ali", 11u32),
        seaglass_sql::autocomplete::types::SqlContext::InString('\'')
    );
}

#[test]
fn inside_string_double_quote() {
    assert_eq!(
        seaglass_sql::autocomplete::context::parse_sql_context("name = \"ali", 11),
        seaglass_sql::autocomplete::types::SqlContext::InString('"')
    );
}

#[test]
fn inside_array_brackets() {
    assert_eq!(
        seaglass_sql::autocomplete::context::parse_sql_context("name IN [", 9u32),
        seaglass_sql::autocomplete::types::SqlContext::InArray
    );
}

#[test]
fn after_matches_expects_value() {
    assert_eq!(
        seaglass_sql::autocomplete::context::parse_sql_context("name MATCHES ", 13u32),
        seaglass_sql::autocomplete::types::SqlContext::ExpectingValue
    );
}

#[test]
fn after_in_expects_value() {
    assert_eq!(
        seaglass_sql::autocomplete::context::parse_sql_context("status IN ", 10u32),
        seaglass_sql::autocomplete::types::SqlContext::ExpectingValue
    );
}

// --- Suggestion generation ---

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn column_suggestions_from_context() {
    let columns = vec!["name".into(), "age".into(), "city".into()];
    let suggestions = seaglass_sql::autocomplete::suggestions::generate_suggestions(
        &seaglass_sql::autocomplete::types::SqlContext::ExpectingColumn,
        &columns,
        "",
        0u32,
    );
    assert!(!suggestions.is_empty());
    assert!(suggestions.iter().any(|s| s.text == "name"));
    assert!(suggestions.iter().any(|s| s.text == "age"));
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn column_suggestions_filtered_by_prefix() {
    let columns = vec!["name".into(), "age".into(), "nationality".into()];
    let suggestions = seaglass_sql::autocomplete::suggestions::generate_suggestions(
        &seaglass_sql::autocomplete::types::SqlContext::ExpectingColumn,
        &columns,
        "na",
        2u32,
    );
    // Should include "name" and "nationality" but not "age"
    assert!(suggestions.iter().all(|s| {
        s.suggestion_type != seaglass_sql::autocomplete::types::SuggestionType::Column
            || s.text.starts_with("na")
    }));
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn operator_suggestions_after_column() {
    let columns: Vec<String> = vec![];
    let suggestions = seaglass_sql::autocomplete::suggestions::generate_suggestions(
        &seaglass_sql::autocomplete::types::SqlContext::ExpectingOperator,
        &columns,
        "age ",
        4u32,
    );
    assert!(!suggestions.is_empty());
    assert!(suggestions.iter().any(|s| s.display == "="));
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn logical_operator_suggestions_after_condition() {
    let columns: Vec<String> = vec![];
    let suggestions = seaglass_sql::autocomplete::suggestions::generate_suggestions(
        &seaglass_sql::autocomplete::types::SqlContext::ExpectingLogicalOperator,
        &columns,
        "age > 18 ",
        9u32,
    );
    assert!(suggestions.iter().any(|s| s.display == "AND"));
    assert!(suggestions.iter().any(|s| s.display == "OR"));
}

#[test]
fn suggestions_truncated_to_limit() {
    let columns: Vec<String> = (0..50).map(|i| format!("col_{i}")).collect();
    let suggestions = seaglass_sql::autocomplete::suggestions::generate_suggestions(
        &seaglass_sql::autocomplete::types::SqlContext::ExpectingColumn,
        &columns,
        "",
        0u32,
    );
    assert!(suggestions.len() <= 10, "should be truncated to 10");
}

#[test]
fn no_suggestions_in_string_context() {
    let columns = vec!["name".into()];
    let suggestions = seaglass_sql::autocomplete::suggestions::generate_suggestions(
        &seaglass_sql::autocomplete::types::SqlContext::InString('\''),
        &columns,
        "name = 'ali",
        11u32,
    );
    assert!(suggestions.is_empty());
}
