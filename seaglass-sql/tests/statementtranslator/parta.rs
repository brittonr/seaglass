use chrono::TimeZone;
use polars::prelude::*;

const OVERSIZED_STATEMENT_LEN_BYTES: usize = 1_000_001;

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

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn must_err<T, E>(result: Result<T, E>, context: &str) -> E {
    match result {
        Err(error) => error,
        Ok(_) => {
            assert!(false, "{context}");
            std::process::abort();
        }
    }
}

fn single_table(name: &str, df: DataFrame) -> std::collections::HashMap<String, DataFrame> {
    let mut tables = std::collections::HashMap::new();
    tables.insert(name.to_string(), df);
    tables
}

fn employees() -> DataFrame {
    must_ok(
        df! {
            "name" => &["Alice", "Bob", "Carol", "Dave", "Eve"],
            "dept" => &["Eng", "Eng", "Sales", "Sales", "Eng"],
            "salary" => &[80_000_i64, 95_000, 60_000, 70_000, 110_000],
            "age" => &[30i64, 25, 35, 28, 40],
        },
        "build employees dataframe",
    )
}

fn tables() -> std::collections::HashMap<String, DataFrame> {
    single_table("employees", employees())
}

fn pattern_tables() -> std::collections::HashMap<String, DataFrame> {
    single_table(
        "names",
        must_ok(
            df! {
                "name" => &["Alice", "Malice", "lice", "Ali_e"],
            },
            "build pattern dataframe",
        ),
    )
}

fn execute(sql: &str, tables: &std::collections::HashMap<String, DataFrame>) -> DataFrame {
    must_ok(
        seaglass_sql::engine::statement_translator::execute(sql, tables),
        "execute SQL statement",
    )
}

fn execute_at(sql: &str, tables: &std::collections::HashMap<String, DataFrame>) -> DataFrame {
    let now_utc = must_some(
        chrono::Utc
            .with_ymd_and_hms(2026, 4, 29, 12, 34, 56)
            .single(),
        "fixed UTC timestamp should be valid",
    );
    must_ok(
        seaglass_sql::engine::statement_translator::execute_at(sql, tables, now_utc),
        "execute SQL statement with timestamp context",
    )
}

fn execute_err(
    sql: &str,
    tables: &std::collections::HashMap<String, DataFrame>,
) -> seaglass_sql::ExpressionError {
    must_err(
        seaglass_sql::engine::statement_translator::execute(sql, tables),
        "expected SQL statement to fail",
    )
}

fn named_column<'a>(df: &'a DataFrame, name: &str) -> &'a Column {
    must_ok(df.column(name), "look up named column")
}

fn column_i64_values(df: &DataFrame, name: &str) -> Vec<i64> {
    must_ok(named_column(df, name).i64(), "view column as i64")
        .into_no_null_iter()
        .collect()
}

fn column_optional_i64_values(df: &DataFrame, name: &str) -> Vec<Option<i64>> {
    must_ok(named_column(df, name).i64(), "view column as i64")
        .iter()
        .collect()
}

fn column_i32_values(df: &DataFrame, name: &str) -> Vec<i32> {
    must_ok(named_column(df, name).i32(), "view column as i32")
        .into_no_null_iter()
        .collect()
}

fn column_string_values<'a>(df: &'a DataFrame, name: &str) -> Vec<&'a str> {
    must_ok(named_column(df, name).str(), "view column as string")
        .iter()
        .flatten()
        .collect()
}

fn column_optional_string_values<'a>(df: &'a DataFrame, name: &str) -> Vec<Option<&'a str>> {
    must_ok(
        named_column(df, name).str(),
        "view column as optional string",
    )
    .iter()
    .collect()
}

// --- Basic SELECT ---

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn select_star() {
    let result = execute("SELECT * FROM employees", &tables());
    assert_eq!(result.height(), 5);
    assert_eq!(result.width(), 4);
}

#[test]
fn select_specific_columns() {
    let result = execute("SELECT name, salary FROM employees", &tables());
    assert_eq!(result.width(), 2);
    assert_eq!(result.get_column_names(), &["name", "salary"]);
}

#[test]
fn select_with_alias() {
    let result = execute("SELECT name AS employee_name FROM employees", &tables());
    assert!(result.column("employee_name").is_ok());
}

#[test]
fn scalar_literal_projection_preserves_from_cardinality() {
    let result = execute("SELECT 1 AS one FROM employees", &tables());
    assert_eq!(result.height(), 5);
    assert_eq!(result.width(), 1);
    assert_eq!(column_i32_values(&result, "one"), vec![1, 1, 1, 1, 1]);
}

#[test]
fn mixed_column_and_scalar_projection_preserves_from_cardinality() {
    let result = execute("SELECT name, 1 AS one FROM employees", &tables());
    assert_eq!(result.height(), 5);
    assert_eq!(result.width(), 2);
    assert_eq!(
        column_string_values(&result, "name"),
        vec!["Alice", "Bob", "Carol", "Dave", "Eve"]
    );
    assert_eq!(column_i32_values(&result, "one"), vec![1, 1, 1, 1, 1]);
}

#[test]
fn unknown_column_errors_list_only_relation_columns() {
    // Every plain projection used to anchor itself to an internal row index, so Polars
    // listed `__seaglass_internal_scalar_projection_row_anchor` among the valid columns.
    let error = execute_err("SELECT nope FROM employees", &tables());
    let message = error.to_string();
    assert!(
        message.contains("unable to find column \"nope\""),
        "{message}"
    );
    assert!(!message.contains("__seaglass_internal"), "{message}");
    assert!(
        message.contains("\"name\"") && message.contains("\"dept\""),
        "the real relation columns should be listed: {message}"
    );
}

#[test]
fn current_date_requires_statement_timestamp_context() {
    let error = execute_err("SELECT CURRENT_DATE AS today FROM employees", &tables());
    let message = error.to_string();
    assert!(
        message.contains("requires explicit timestamp context"),
        "expected timestamp-context error, got: {message}"
    );
    assert!(
        message.contains("execute_at(...)"),
        "statement engine should point callers at execute_at(...), got: {message}"
    );
}

#[test]
fn current_date_uses_explicit_statement_timestamp_context() {
    let result = execute_at("SELECT CURRENT_DATE AS today FROM employees", &tables());
    assert_eq!(result.height(), 5);
    assert_eq!(named_column(&result, "today").dtype(), &DataType::Date);
}

#[test]
fn mixed_column_and_current_date_projection_preserves_from_cardinality() {
    let result = execute_at(
        "SELECT name, CURRENT_DATE AS today FROM employees",
        &tables(),
    );
    assert_eq!(result.height(), 5);
    assert_eq!(result.width(), 2);
    assert_eq!(
        column_string_values(&result, "name"),
        vec!["Alice", "Bob", "Carol", "Dave", "Eve"]
    );
    assert_eq!(named_column(&result, "today").dtype(), &DataType::Date);
}

#[test]
fn current_timestamp_requires_statement_timestamp_context() {
    let error = execute_err("SELECT CURRENT_TIMESTAMP AS ts FROM employees", &tables());
    let message = error.to_string();
    assert!(
        message.contains("requires explicit timestamp context"),
        "expected timestamp-context error, got: {message}"
    );
    assert!(
        message.contains("execute_at(...)"),
        "statement engine should point callers at execute_at(...), got: {message}"
    );
}

#[test]
fn current_timestamp_uses_explicit_statement_timestamp_context() {
    let result = execute_at("SELECT CURRENT_TIMESTAMP AS ts FROM employees", &tables());
    assert_eq!(result.height(), 5);
    assert!(
        matches!(
            named_column(&result, "ts").dtype(),
            DataType::Datetime(_, _)
        ),
        "expected datetime column, got {:?}",
        named_column(&result, "ts").dtype()
    );
}

#[test]
fn now_uses_explicit_statement_timestamp_context() {
    let result = execute_at("SELECT NOW() AS ts FROM employees", &tables());
    assert_eq!(result.height(), 5);
    assert!(
        matches!(
            named_column(&result, "ts").dtype(),
            DataType::Datetime(_, _)
        ),
        "expected datetime column, got {:?}",
        named_column(&result, "ts").dtype()
    );
}

// --- WHERE clauses ---
