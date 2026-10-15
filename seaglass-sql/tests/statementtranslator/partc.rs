const TEMPORAL_TABLE_NAME: &str = "temporal_values";
const TEMPORAL_COLUMN_NAME: &str = "raw_value";
const VALID_DATE_TEXT: &str = "2024-01-15";
const VALID_DATETIME_TEXT: &str = "2024-01-15 10:30:00";
const INVALID_DATE_TEXT: &str = "not-a-date";
const STABLE_INVALID_DATE_ERROR: &str =
    "one or more values do not match the requested Date or Datetime format";

fn temporal_tables(value: &str) -> std::collections::HashMap<String, DataFrame> {
    single_table(
        TEMPORAL_TABLE_NAME,
        must_ok(
            df!(TEMPORAL_COLUMN_NAME => [value]),
            "build temporal string dataframe",
        ),
    )
}

#[test]
fn upper_function() {
    let result = execute("SELECT UPPER(name) AS upper_name FROM employees", &tables());
    let values = column_string_values(&result, "upper_name");
    assert_eq!(values[0], "ALICE");
}

#[test]
fn lower_function() {
    let result = execute("SELECT LOWER(name) AS lower_name FROM employees", &tables());
    let values = column_string_values(&result, "lower_name");
    assert_eq!(values[0], "alice");
}

#[test]
fn length_function() {
    let result = execute("SELECT LENGTH(name) AS name_len FROM employees", &tables());
    let name_char_counts: Vec<u32> = must_ok(
        named_column(&result, "name_len").u32(),
        "view name_len as u32",
    )
    .into_no_null_iter()
    .collect();
    assert_eq!(name_char_counts[0], 5); // "Alice"
}

// --- CAST ---

#[test]
fn cast_to_float() {
    let result = execute(
        "SELECT CAST(salary AS DOUBLE) AS sal_f FROM employees",
        &tables(),
    );
    assert_eq!(named_column(&result, "sal_f").dtype(), &DataType::Float64);
}

// --- COALESCE ---

#[test]
fn cast_string_column_to_date_parses_valid_input() {
    let result = execute(
        "SELECT CAST(raw_value AS DATE) AS parsed FROM temporal_values",
        &temporal_tables(VALID_DATE_TEXT),
    );

    assert_eq!(named_column(&result, "parsed").dtype(), &DataType::Date);
    assert_eq!(
        must_ok(named_column(&result, "parsed").get(0), "read parsed date").to_string(),
        VALID_DATE_TEXT
    );
}

#[test]
fn cast_date_column_to_date_is_idempotent() {
    let parsed = execute(
        "SELECT CAST(raw_value AS DATE) AS raw_value FROM temporal_values",
        &temporal_tables(VALID_DATE_TEXT),
    );
    assert_eq!(
        named_column(&parsed, TEMPORAL_COLUMN_NAME).dtype(),
        &DataType::Date
    );

    let result = execute(
        "SELECT CAST(raw_value AS DATE) AS parsed FROM temporal_values",
        &single_table(TEMPORAL_TABLE_NAME, parsed),
    );
    assert_eq!(named_column(&result, "parsed").dtype(), &DataType::Date);
}

#[test]
fn cast_string_column_to_datetime_parses_valid_input() {
    let result = execute(
        "SELECT CAST(raw_value AS TIMESTAMP) AS parsed FROM temporal_values",
        &temporal_tables(VALID_DATETIME_TEXT),
    );

    assert!(matches!(
        named_column(&result, "parsed").dtype(),
        DataType::Datetime(_, _)
    ));
    assert!(must_ok(
        named_column(&result, "parsed").get(0),
        "read parsed datetime"
    )
    .to_string()
    .starts_with(VALID_DATETIME_TEXT));
}

#[test]
fn cast_string_column_to_date_rejects_invalid_input_with_typed_error() {
    let error = execute_err(
        "SELECT CAST(raw_value AS DATE) AS parsed FROM temporal_values",
        &temporal_tables(INVALID_DATE_TEXT),
    );

    assert!(
        matches!(
            &error,
            seaglass_sql::ExpressionError::InvalidDate(message)
                if message == STABLE_INVALID_DATE_ERROR
        ),
        "unexpected temporal error: {error:?}"
    );
    assert!(!error.to_string().contains("conversion from"));
}

#[test]
fn coalesce_returns_first_non_null() {
    let mut tables = tables();
    let df = must_ok(
        df! {
            "a" => &[Option::<&str>::None, Some("x"), None],
            "b" => &[Some("fallback"), None, Some("y")],
        },
        "build COALESCE dataframe",
    );
    tables.insert("t".to_string(), df);

    let result = execute("SELECT COALESCE(a, b) AS result FROM t", &tables);
    let values = column_optional_string_values(&result, "result");
    assert_eq!(values[0], Some("fallback"));
    assert_eq!(values[1], Some("x"));
    assert_eq!(values[2], Some("y"));
}

// --- UNION ---

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn union_all() {
    let mut tables = tables();
    debug_assert!(tables.contains_key("employees"));
    debug_assert_eq!(tables.len(), 1);

    tables.insert(
        "contractors".to_string(),
        must_ok(
            df! {
                "name" => &["Frank", "Grace"],
                "dept" => &["Eng", "Sales"],
                "salary" => &[90000i64, 75000],
                "age" => &[33i64, 29],
            },
            "build contractors dataframe",
        ),
    );

    let result = execute(
        "SELECT name FROM employees UNION ALL SELECT name FROM contractors",
        &tables,
    );
    assert_eq!(result.height(), 7); // 5 + 2
}

// --- CTE (WITH) ---

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn with_clause() {
    let result = execute(
        "WITH eng AS (SELECT name, salary FROM employees WHERE dept = 'Eng') \
         SELECT name FROM eng WHERE salary > 90000",
        &tables(),
    );
    assert_eq!(result.height(), 2); // Bob, Eve
}

// --- Error cases ---

#[test]
fn empty_statement_boundary_error() {
    let error = execute_err("   ", &tables());
    assert!(matches!(
        error,
        seaglass_sql::ExpressionError::BoundaryViolation(_)
    ));
}

#[test]
fn oversized_statement_boundary_error() {
    let oversized_sql_bytes = "x".repeat(OVERSIZED_STATEMENT_LEN_BYTES);
    let error = execute_err(&oversized_sql_bytes, &tables());
    assert!(matches!(
        error,
        seaglass_sql::ExpressionError::BoundaryViolation(_)
    ));
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn multi_statement_boundary_error() {
    let error = execute_err("SELECT * FROM employees; SELECT 1", &tables());
    assert!(matches!(
        error,
        seaglass_sql::ExpressionError::BoundaryViolation(_)
    ));
}
