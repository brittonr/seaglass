#[test]
fn where_equals() {
    let result = execute("SELECT name FROM employees WHERE dept = 'Eng'", &tables());
    assert_eq!(result.height(), 3);
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn where_greater_than() {
    let result = execute("SELECT name FROM employees WHERE salary > 90000", &tables());
    assert_eq!(result.height(), 2); // Bob (95k) and Eve (110k)
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn where_and() {
    let result = execute(
        "SELECT name FROM employees WHERE dept = 'Eng' AND salary > 90000",
        &tables(),
    );
    assert_eq!(result.height(), 2); // Bob, Eve
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn where_or() {
    let result = execute(
        "SELECT name FROM employees WHERE dept = 'Sales' OR age > 35",
        &tables(),
    );
    // Sales: Carol, Dave. age>35: Eve. Eve already included via age. Total: 3
    assert_eq!(result.height(), 3);
}

#[test]
fn where_between() {
    let result = execute(
        "SELECT name FROM employees WHERE salary BETWEEN 70000 AND 95000",
        &tables(),
    );
    // Alice(80k), Bob(95k), Dave(70k)
    assert_eq!(result.height(), 3);
}

#[test]
fn where_in_list() {
    let result = execute(
        "SELECT name FROM employees WHERE name IN ('Alice', 'Eve')",
        &tables(),
    );
    assert_eq!(result.height(), 2);
}

#[test]
fn where_is_not_null() {
    let result = execute(
        "SELECT name FROM employees WHERE name IS NOT NULL",
        &tables(),
    );
    assert_eq!(result.height(), 5);
}

// --- ORDER BY ---

#[test]
fn order_by_ascending() {
    let result = execute(
        "SELECT name, salary FROM employees ORDER BY salary",
        &tables(),
    );
    let salaries = column_i64_values(&result, "salary");
    assert!(salaries.windows(2).all(|window| window[0] <= window[1]));
}

#[test]
fn order_by_descending() {
    let result = execute(
        "SELECT name, salary FROM employees ORDER BY salary DESC",
        &tables(),
    );
    let salaries = column_i64_values(&result, "salary");
    assert!(salaries.windows(2).all(|window| window[0] >= window[1]));
}

#[test]
fn order_by_replay_keeps_equal_key_rows_stable() {
    let run_once = || {
        let people = must_ok(
            df! {
                "name" => &["first", "second", "third", "fourth"],
                "bucket" => &[2i64, 1, 1, 2],
            },
            "build stable order table",
        );
        let result = execute(
            "SELECT name, bucket FROM people ORDER BY bucket",
            &single_table("people", people),
        );
        column_string_values(&result, "name")
            .into_iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    };

    let first = run_once();
    assert_eq!(first, vec!["second", "third", "first", "fourth"]);
    assert_eq!(first, run_once());
}

// --- LIMIT / OFFSET ---

#[test]
fn limit_rows() {
    let result = execute("SELECT name FROM employees LIMIT 2", &tables());
    assert_eq!(result.height(), 2);
}

#[test]
fn limit_with_offset() {
    let result = execute(
        "SELECT name FROM employees ORDER BY name LIMIT 2 OFFSET 1",
        &tables(),
    );
    assert_eq!(result.height(), 2);
}

// --- DISTINCT ---

#[test]
fn select_distinct() {
    let result = execute("SELECT DISTINCT dept FROM employees", &tables());
    assert_eq!(result.height(), 2); // Eng, Sales
}

#[test]
fn distinct_replay_preserves_first_seen_row_sequence() {
    let run_once = || {
        let result = execute("SELECT DISTINCT dept FROM employees", &tables());
        column_string_values(&result, "dept")
            .into_iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    };

    let first = run_once();
    assert_eq!(first, vec!["Eng", "Sales"]);
    assert_eq!(first, run_once());
}

// --- Aggregate functions ---

#[test]
fn count_star() {
    let result = execute("SELECT COUNT(*) FROM employees", &tables());
    assert_eq!(result.height(), 1);
    assert_eq!(first_u32(&result, "len"), 5);
}

#[test]
fn sum_aggregate() {
    let result = execute("SELECT SUM(salary) FROM employees", &tables());
    assert_eq!(result.height(), 1);
}

#[test]
fn avg_aggregate() {
    let result = execute("SELECT AVG(salary) FROM employees", &tables());
    assert_eq!(result.height(), 1);
}

#[test]
fn min_max_aggregate() {
    let result = execute(
        "SELECT MIN(salary) AS min_sal, MAX(salary) AS max_sal FROM employees",
        &tables(),
    );
    assert_eq!(result.height(), 1);
}

// --- GROUP BY ---

#[test]
fn group_by_count() {
    let result = execute(
        "SELECT dept, COUNT(*) FROM employees GROUP BY dept",
        &tables(),
    );
    assert_eq!(result.height(), 2); // Eng, Sales
}

#[test]
fn group_by_with_aggregate() {
    let result = execute(
        "SELECT dept, AVG(salary) FROM employees GROUP BY dept",
        &tables(),
    );
    assert_eq!(result.height(), 2);
}

#[test]
fn group_by_replay_preserves_first_seen_group_sequence() {
    let run_once = || {
        let result = execute(
            "SELECT dept, COUNT(*) FROM employees GROUP BY dept",
            &tables(),
        );
        column_string_values(&result, "dept")
            .into_iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    };

    let first = run_once();
    assert_eq!(first, vec!["Eng", "Sales"]);
    assert_eq!(first, run_once());
}

// --- Expressions ---

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn arithmetic_expression_in_select() {
    let result = execute(
        "SELECT name, salary * 2 AS double_salary FROM employees",
        &tables(),
    );
    assert!(result.column("double_salary").is_ok());
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test target exercises runtime-only APIs and cannot be a const function"
    )
)]
fn case_expression() {
    let result = execute(
        "SELECT name, CASE WHEN salary > 90000 THEN 'high' ELSE 'normal' END AS tier FROM employees",
        &tables(),
    );
    assert!(result.column("tier").is_ok());
    assert_eq!(result.height(), 5);
}

// --- String functions ---
