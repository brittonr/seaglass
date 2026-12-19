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

#[test]
fn mixed_case_branches_resolve_to_text() -> Result<(), Box<dyn std::error::Error>> {
    // Polars' common supertype turns a numeric/text `CASE` into a string column; PostgreSQL refuses
    // the query instead. The inventory records the divergence, and this pins the dtype a caller
    // sees so a coercion change is deliberate.
    use polars::prelude::*;
    use seaglass_sql::engine::SqlEngine;

    let ids = Series::new("id".into(), [1_i64, 2]);
    let frame = DataFrame::new(ids.len(), vec![ids.into_column()])?;
    let mut sql_engine = seaglass_sql::engine::create_engine();
    sql_engine.register_table("t", &frame)?;

    let mixed = sql_engine.execute_sql(
        "select case when id = 1 then 1 else 'a' end as x from t",
    )?;
    assert!(
        matches!(mixed.column("x")?.dtype(), DataType::String),
        "a mixed CASE publishes a string column: {:?}",
        mixed.column("x")?.dtype()
    );
    assert!(
        sql_engine
            .execute_sql("select (case when id = 1 then 1 else 'a' end) + 1 as x from t")
            .is_err(),
        "numeric arithmetic on the text column fails"
    );
    Ok(())
}
