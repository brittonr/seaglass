use polars::prelude::*;

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn must_ok<T, E: std::fmt::Display>(result: Result<T, E>, context: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => {
            assert!(false, "{context}: {error}");
            std::process::abort();
        }
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn must_some<T>(option: Option<T>, context: &str) -> T {
    match option {
        Some(value) => value,
        None => {
            assert!(false, "{context}");
            std::process::abort();
        }
    }
}

/// Parse a SQL expression string into a sqlparser AST node
fn parse_expr(sql: &str) -> sqlparser::ast::Expr {
    // Wrap in SELECT so sqlparser can parse it as an expression
    let full = format!("SELECT {sql}");
    let statements = must_ok(
        sqlparser::parser::Parser::parse_sql(&sqlparser::dialect::GenericDialect {}, &full),
        "parse SQL expression into AST",
    );
    let statement = must_some(
        statements.into_iter().next(),
        "expected parsed SQL statement",
    );
    match statement {
        sqlparser::ast::Statement::Query(query) => match *query.body {
            sqlparser::ast::SetExpr::Select(select) => match &select.projection[0] {
                sqlparser::ast::SelectItem::UnnamedExpr(expr) => expr.clone(),
                sqlparser::ast::SelectItem::ExprWithAlias { expr, .. } => expr.clone(),
                other => {
                    assert!(false, "unexpected projection type: {other:?}");
                    std::process::abort();
                }
            },
            other => {
                assert!(false, "expected Select expression, got {other:?}");
                std::process::abort();
            }
        },
        other => {
            assert!(false, "expected Query statement, got {other:?}");
            std::process::abort();
        }
    }
}

/// Evaluate a Polars expression against a single-row DataFrame
fn eval_expr(expr: Expr, df: &DataFrame) -> DataFrame {
    must_ok(
        df.clone().lazy().select([expr]).collect(),
        "evaluate translated expression against dataframe",
    )
}

fn translate_expr(parsed: &sqlparser::ast::Expr) -> Expr {
    must_ok(
        seaglass_sql::engine::polars_translator::translate(parsed),
        "translate SQL AST to Polars expression",
    )
}

fn translate_expr_at(parsed: &sqlparser::ast::Expr, now: chrono::DateTime<chrono::Utc>) -> Expr {
    must_ok(
        seaglass_sql::engine::polars_translator::translate_at(parsed, now),
        "translate SQL AST to Polars expression with explicit time",
    )
}

fn translated_sample(sql: &str) -> DataFrame {
    let parsed = parse_expr(sql);
    let expr = translate_expr(&parsed);
    eval_expr(expr, &sample_df())
}

fn translated_sample_at(sql: &str, now: chrono::DateTime<chrono::Utc>) -> DataFrame {
    let parsed = parse_expr(sql);
    let expr = translate_expr_at(&parsed, now);
    eval_expr(expr, &sample_df())
}

fn translated_with_df(sql: &str, df: &DataFrame) -> DataFrame {
    let parsed = parse_expr(sql);
    let expr = translate_expr(&parsed);
    eval_expr(expr, df)
}

fn first_column(df: &DataFrame) -> &Column {
    &df.columns()[0]
}

fn first_i32(df: &DataFrame) -> i32 {
    must_some(
        must_ok(first_column(df).i32(), "view first column as i32").get(0),
        "expected first i32 value",
    )
}

fn first_i64(df: &DataFrame) -> i64 {
    must_some(
        must_ok(first_column(df).i64(), "view first column as i64").get(0),
        "expected first i64 value",
    )
}

fn first_f64(df: &DataFrame) -> f64 {
    must_some(
        must_ok(first_column(df).f64(), "view first column as f64").get(0),
        "expected first f64 value",
    )
}

fn first_string(df: &DataFrame) -> &str {
    must_some(
        must_ok(first_column(df).str(), "view first column as string").get(0),
        "expected first string value",
    )
}

fn first_bool(df: &DataFrame) -> bool {
    must_some(
        must_ok(first_column(df).bool(), "view first column as bool").get(0),
        "expected first bool value",
    )
}

fn first_u32(df: &DataFrame) -> u32 {
    must_some(
        must_ok(first_column(df).u32(), "view first column as u32").get(0),
        "expected first u32 value",
    )
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn first_float64_close(df: &DataFrame, expected: f64) {
    let value = first_f64(df);
    assert!((value - expected).abs() < 0.001, "value: {value}");
}

fn first_column_f64_values(df: &DataFrame) -> Vec<f64> {
    must_ok(first_column(df).f64(), "view first column as f64")
        .iter()
        .map(|value| must_some(value, "expected f64 value"))
        .collect()
}

fn column_i64(df: &DataFrame, name: &str) -> Option<i64> {
    must_ok(
        must_ok(df.column(name), "look up named column").i64(),
        "view named column as i64",
    )
    .get(0)
}

fn sample_df() -> DataFrame {
    must_ok(
        df! {
            "x" => &[10i64],
            "y" => &[3i64],
            "name" => &["Alice"],
            "flag" => &[true],
        },
        "build sample dataframe",
    )
}

fn fixed_now() -> chrono::DateTime<chrono::Utc> {
    must_ok(
        chrono::DateTime::parse_from_rfc3339("2026-01-02T03:04:05Z"),
        "parse fixed RFC3339 timestamp",
    )
    .with_timezone(&chrono::Utc)
}

// --- Identifiers ---
