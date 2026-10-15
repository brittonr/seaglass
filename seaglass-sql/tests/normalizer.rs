#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn double_equals_becomes_single() {
    assert_eq!(
        seaglass_sql::engine::normalizer::normalize("a == b"),
        "a = b"
    );
}

#[test]
fn single_equals_unchanged() {
    assert_eq!(
        seaglass_sql::engine::normalizer::normalize("a = b"),
        "a = b"
    );
}

#[test]
fn matches_becomes_similar_to() {
    let result = seaglass_sql::engine::normalizer::normalize("name MATCHES 'pattern'");
    assert_eq!(result, "name SIMILAR TO 'pattern'");
}

#[test]
fn in_brackets_becomes_parens() {
    let result = seaglass_sql::engine::normalizer::normalize("x IN [1, 2, 3]");
    assert_eq!(result, "x IN (1, 2, 3)");
}

#[test]
fn in_brackets_with_strings() {
    let result = seaglass_sql::engine::normalizer::normalize("status IN ['a', 'b']");
    assert_eq!(result, "status IN ('a', 'b')");
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn backtick_becomes_double_quote() {
    let result = seaglass_sql::engine::normalizer::normalize("`my column` > 10");
    assert_eq!(result, "\"my column\" > 10");
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn standard_sql_passthrough() {
    let input = "age > 18 AND name = 'Bob'";
    assert_eq!(seaglass_sql::engine::normalizer::normalize(input), input);
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn double_equals_inside_string_literal_preserved() {
    let result = seaglass_sql::engine::normalizer::normalize("name = 'a == b'");
    // == inside string literal should NOT be normalized
    assert_eq!(result, "name = 'a == b'");
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn normalize_is_idempotent() {
    let input = "x == 1 AND y MATCHES 'pat' AND z IN [1,2]";
    let once = seaglass_sql::engine::normalizer::normalize(input);
    let twice = seaglass_sql::engine::normalizer::normalize(&once);
    assert_eq!(once, twice);
}

#[test]
fn matches_case_insensitive() {
    let result = seaglass_sql::engine::normalizer::normalize("col matches 'pat'");
    assert!(result.contains("SIMILAR TO"));
}

#[test]
fn empty_input() {
    assert_eq!(seaglass_sql::engine::normalizer::normalize(""), "");
}
