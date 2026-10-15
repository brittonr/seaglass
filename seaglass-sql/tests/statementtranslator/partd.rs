#[test]
fn like_uses_full_string_matching() {
    let result = execute(
        "SELECT name FROM names WHERE name LIKE 'lice'",
        &pattern_tables(),
    );
    assert_eq!(column_string_values(&result, "name"), vec!["lice"]);
}

#[test]
fn similar_to_uses_full_string_matching() {
    let result = execute(
        "SELECT name FROM names WHERE name SIMILAR TO 'lice'",
        &pattern_tables(),
    );
    assert_eq!(column_string_values(&result, "name"), vec!["lice"]);
}

#[test]
fn like_rejects_non_literal_patterns() {
    let error = execute_err("SELECT name FROM employees WHERE name LIKE dept", &tables());
    assert!(matches!(
        error,
        seaglass_sql::ExpressionError::UnsupportedOperation(_)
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
fn missing_table_errors() {
    let error_text = execute_err("SELECT * FROM nonexistent", &tables()).to_string();
    assert!(error_text.contains("nonexistent"));
}

#[test]
fn invalid_sql_errors() {
    let error = execute_err("THIS IS NOT SQL", &tables());
    let text = error.to_string();
    assert!(!text.is_empty());
}

#[test]
fn non_select_errors() {
    let error_text = execute_err("INSERT INTO employees VALUES ('X')", &tables()).to_string();
    assert!(error_text.contains("SELECT"));
}

// --- Subquery ---

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn subquery_in_from() {
    // Aliased subqueries prefix columns: sub.name, sub.salary
    let result = execute(
        "SELECT sub.name FROM (SELECT name, salary FROM employees WHERE salary > 70000) sub",
        &tables(),
    );
    // Alice(80k), Bob(95k), Eve(110k) — Dave exactly 70k excluded
    assert_eq!(result.height(), 3);
}

// --- JOIN ---

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn inner_join() {
    let mut tables = tables();
    tables.insert(
        "departments".to_string(),
        must_ok(
            df! {
                "dept_name" => &["Eng", "Sales"],
                "budget" => &[500_000_i64, 300_000],
            },
            "build departments dataframe",
        ),
    );

    let result = execute(
        "SELECT e.name, d.budget FROM employees e INNER JOIN departments d ON e.dept = d.dept_name",
        &tables,
    );
    assert_eq!(result.height(), 5); // all employees match a dept
}

#[test]
fn join_replay_preserves_left_row_sequence() {
    let run_once = || {
        let mut tables = tables();
        tables.insert(
            "departments".to_string(),
            must_ok(
                df! {
                    "dept_name" => &["Sales", "Eng"],
                    "budget" => &[300_000_i64, 500_000],
                },
                "build departments dataframe",
            ),
        );
        let result = execute(
            "SELECT e.name FROM employees e INNER JOIN departments d ON e.dept = d.dept_name",
            &tables,
        );
        column_string_values(&result, "e.name")
            .into_iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    };

    let first = run_once();
    assert_eq!(first, vec!["Alice", "Bob", "Carol", "Dave", "Eve"]);
    assert_eq!(first, run_once());
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn missing_table_error_sorts_available_table_names() {
    let mut tables = std::collections::HashMap::new();
    tables.insert("zeta".to_string(), employees());
    tables.insert("alpha".to_string(), employees());

    let error = must_err(
        seaglass_sql::engine::statement_translator::execute("SELECT * FROM missing", &tables),
        "missing table should fail",
    );

    assert_eq!(
        error.to_string(),
        "Evaluation error: table 'missing' not found. Available tables: alpha, zeta"
    );
}
