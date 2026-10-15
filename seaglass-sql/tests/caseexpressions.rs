#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn must_some<T>(value: Option<T>, context: &str) -> T {
    match value {
        Some(inner) => inner,
        None => {
            assert!(false, "{context}");
            std::process::abort();
        }
    }
}

#[test]
fn insert_when_into_case_end() {
    let expr = must_some(
        seaglass_sql::insert_when_clause("CASE END"),
        "insert WHEN into CASE END",
    );
    assert!(expr.contains("WHEN"));
    assert!(expr.contains("THEN"));
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn insert_when_into_existing_case() {
    let expr = must_some(
        seaglass_sql::insert_when_clause("CASE WHEN x > 0 THEN 'pos' END"),
        "insert WHEN into populated CASE expression",
    );
    // Should have two WHEN clauses
    assert!(expr.matches("WHEN").count() >= 2);
}

#[test]
fn insert_when_non_case_returns_none() {
    let result = seaglass_sql::insert_when_clause("not a case expression");
    assert!(result.is_none());
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn insert_else_into_case() {
    let expr = must_some(
        seaglass_sql::insert_else_clause("CASE WHEN x > 0 THEN 'pos' END"),
        "insert ELSE into CASE expression",
    );
    assert!(expr.contains("ELSE"));
}

#[test]
fn insert_else_non_case_returns_none() {
    let result = seaglass_sql::insert_else_clause("just a regular expression");
    assert!(result.is_none());
}
