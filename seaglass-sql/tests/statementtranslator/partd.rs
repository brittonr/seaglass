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
fn similar_to_wildcards_apply_outside_bracket_expressions_only() {
    let wildcard = execute(
        "SELECT name FROM names WHERE name SIMILAR TO 'Ali_e'",
        &pattern_tables(),
    );
    assert_eq!(
        column_string_values(&wildcard, "name"),
        vec!["Alice", "Ali_e"]
    );

    let literal = execute(
        "SELECT name FROM names WHERE name SIMILAR TO 'Ali[_]e'",
        &pattern_tables(),
    );
    assert_eq!(column_string_values(&literal, "name"), vec!["Ali_e"]);
}

#[test]
fn similar_to_character_classes_keep_their_underscore_members() {
    let result = execute(
        "SELECT name FROM names WHERE name SIMILAR TO '[A-Za-z_]+'",
        &pattern_tables(),
    );
    assert_eq!(
        column_string_values(&result, "name"),
        vec!["Alice", "Malice", "lice", "Ali_e"]
    );
}

#[test]
fn similar_to_backslash_escapes_a_wildcard() {
    let result = execute(
        "SELECT name FROM names WHERE name SIMILAR TO 'Ali\\_e'",
        &pattern_tables(),
    );
    assert_eq!(column_string_values(&result, "name"), vec!["Ali_e"]);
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
fn unaliased_self_join_names_the_alias_requirement() {
    // A table name qualifies its columns, but a table joined to itself needs aliases to
    // tell the sides apart; the error names the alias form that works.
    let mut tables = std::collections::HashMap::new();
    tables.insert(
        "lhs".to_string(),
        must_ok(df! { "id" => &[1_i64], "label" => &["one"] }, "left table"),
    );
    tables.insert(
        "rhs".to_string(),
        must_ok(df! { "id" => &[1_i64], "name" => &["matched"] }, "right table"),
    );

    let named = execute("SELECT * FROM lhs JOIN rhs ON lhs.id = rhs.id", &tables);
    assert_eq!(named.height(), 1);

    let error = must_err(
        seaglass_sql::engine::statement_translator::execute(
            "SELECT * FROM lhs JOIN lhs ON lhs.id = lhs.id",
            &tables,
        ),
        "an unaliased self-join cannot tell its sides apart",
    );
    let message = error.to_string();
    assert!(
        message.contains("JOIN ON equality must compare keys from opposite relations"),
        "{message}"
    );
    assert!(
        message.contains("alias both relations and qualify the keys"),
        "{message}"
    );

    let joined = execute(
        "SELECT * FROM lhs AS l JOIN rhs AS r ON l.id = r.id",
        &tables,
    );
    assert_eq!(joined.height(), 1);
}

#[test]
fn right_join_preserves_right_rows_and_null_extends_left_on_keys() {
    let mut tables = std::collections::HashMap::new();
    tables.insert(
        "lhs".to_string(),
        must_ok(df! { "id" => &[1_i64, 3], "label" => &["one", "three"] }, "left table"),
    );
    tables.insert(
        "rhs".to_string(),
        must_ok(
            df! { "lookup" => &[1_i64, 2], "name" => &["matched", "unmatched"] },
            "right table",
        ),
    );

    for condition in ["a.id = b.lookup", "b.lookup = a.id"] {
        let result = execute(
            &format!(
                "SELECT b.name, a.label, a.id, b.lookup FROM lhs AS a \
                 RIGHT JOIN rhs AS b ON {condition} ORDER BY b.lookup"
            ),
            &tables,
        );
        assert_eq!(column_string_values(&result, "name"), vec!["matched", "unmatched"]);
        assert_eq!(
            column_optional_string_values(&result, "label"),
            vec![Some("one"), None]
        );
        assert_eq!(
            must_ok(named_column(&result, "id").i64(), "nullable left key")
                .iter()
                .collect::<Vec<_>>(),
            vec![Some(1), None]
        );
        assert_eq!(column_i64_values(&result, "lookup"), vec![1, 2]);
    }
}

#[test]
fn right_join_using_keeps_unmatched_right_key() {
    let mut tables = std::collections::HashMap::new();
    tables.insert(
        "lhs".to_string(),
        must_ok(df! { "id" => &[1_i64], "lhs_label" => &["one"] }, "left table"),
    );
    tables.insert(
        "rhs".to_string(),
        must_ok(
            df! { "id" => &[1_i64, 2], "rhs_name" => &["matched", "unmatched"] },
            "right table",
        ),
    );
    let result = execute(
        "SELECT id, lhs_label, rhs_name FROM lhs RIGHT JOIN rhs USING (id) ORDER BY id",
        &tables,
    );
    assert_eq!(column_i64_values(&result, "id"), vec![1, 2]);
    assert_eq!(
        column_optional_string_values(&result, "lhs_label"),
        vec![Some("one"), None]
    );
    assert_eq!(column_string_values(&result, "rhs_name"), vec!["matched", "unmatched"]);
}

#[test]
fn join_types_count_fan_out_rows() {
    // `employees` holds Eng three times and Sales twice. A joined key with three right rows
    // produces 3 x 3 rows, so the counts below catch a join that drops or multiplies matches.
    let tables = tables();
    let left = "(SELECT dept AS k FROM employees)";
    let right = "(SELECT dept AS k FROM employees WHERE dept = 'Eng')";
    let count = |sql: &str| -> usize {
        let result = execute(sql, &tables);
        must_some(
            column_i64_values(&result, "c").first().copied(),
            "join count",
        ) as usize
    };
    assert_eq!(
        count(&format!("SELECT COUNT(*) AS c FROM {left} l JOIN {right} r ON l.k = r.k")),
        9
    );
    assert_eq!(
        count(&format!(
            "SELECT COUNT(*) AS c FROM {left} l LEFT JOIN {right} r ON l.k = r.k"
        )),
        11
    );
    assert_eq!(
        count(&format!(
            "SELECT COUNT(*) AS c FROM {left} l RIGHT JOIN {right} r ON l.k = r.k"
        )),
        9
    );
    assert_eq!(
        count(&format!(
            "SELECT COUNT(*) AS c FROM {left} l FULL JOIN {right} r ON l.k = r.k"
        )),
        11
    );
    assert_eq!(
        count(&format!("SELECT COUNT(*) AS c FROM {left} l CROSS JOIN {right} r")),
        15
    );
    assert_eq!(
        count(&format!(
            "SELECT COUNT(*) AS c FROM {left} l LEFT JOIN {right} r ON l.k = r.k \
             WHERE r.k IS NULL"
        )),
        2
    );
}

#[test]
fn right_join_lists_the_left_relation_columns_first() {
    let mut tables = std::collections::HashMap::new();
    tables.insert(
        "lhs".to_string(),
        must_ok(df! { "id" => &[1_i64], "lhs_label" => &["one"] }, "left table"),
    );
    tables.insert(
        "rhs".to_string(),
        must_ok(
            df! { "id" => &[1_i64, 2], "rhs_name" => &["matched", "unmatched"] },
            "right table",
        ),
    );
    // A right join runs as a left join with the inputs swapped; the result used to list the
    // right relation's columns first, unlike INNER, LEFT, and FULL.
    let result = execute(
        "SELECT * FROM lhs l RIGHT JOIN rhs r ON l.id = r.id ORDER BY r.id",
        &tables,
    );
    assert_eq!(
        result
            .get_column_names()
            .iter()
            .map(|name| name.as_str())
            .collect::<Vec<_>>(),
        vec!["l.id", "lhs_label", "r.id", "rhs_name"]
    );
    assert_eq!(
        must_ok(named_column(&result, "l.id").i64(), "nullable left key")
            .iter()
            .collect::<Vec<_>>(),
        vec![Some(1), None]
    );
    assert_eq!(column_i64_values(&result, "r.id"), vec![1, 2]);
}

#[test]
fn full_join_using_names_the_key_once_and_fills_it_from_either_side() {
    let mut tables = std::collections::HashMap::new();
    tables.insert(
        "lhs".to_string(),
        must_ok(df! { "id" => &[1_i64], "lhs_label" => &["one"] }, "left table"),
    );
    tables.insert(
        "rhs".to_string(),
        must_ok(
            df! { "id" => &[1_i64, 2], "rhs_name" => &["matched", "unmatched"] },
            "right table",
        ),
    );
    let result = execute(
        "SELECT * FROM lhs FULL JOIN rhs USING (id) ORDER BY id",
        &tables,
    );
    // SQL names a USING key once; the fuller join keeps the right-only row's key in that
    // column instead of carrying a duplicate `id_right` and a NULL key.
    assert_eq!(
        result
            .get_column_names()
            .iter()
            .map(|name| name.as_str())
            .collect::<Vec<_>>(),
        vec!["id", "lhs_label", "rhs_name"]
    );
    assert_eq!(column_i64_values(&result, "id"), vec![1, 2]);
    assert_eq!(
        column_optional_string_values(&result, "lhs_label"),
        vec![Some("one"), None]
    );
    assert_eq!(
        column_optional_string_values(&result, "rhs_name"),
        vec![Some("matched"), Some("unmatched")]
    );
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
        column_string_values(&result, "name")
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
