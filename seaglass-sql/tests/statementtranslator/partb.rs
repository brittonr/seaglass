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

#[test]
fn limit_null_and_offset_null_mean_absent() {
    let all = execute("SELECT name FROM employees", &tables()).height();
    assert_eq!(
        execute("SELECT name FROM employees LIMIT NULL", &tables()).height(),
        all
    );
    assert_eq!(
        execute("SELECT name FROM employees LIMIT 2 OFFSET NULL", &tables()).height(),
        2
    );
    assert_eq!(
        execute(
            "SELECT name FROM employees ORDER BY name LIMIT NULL OFFSET 2",
            &tables(),
        )
        .height(),
        all - 2
    );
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

#[test]
fn distinct_order_by_must_name_a_selected_column() {
    // The plain path sorts over the pre-projection relation, so ORDER BY a column outside the
    // DISTINCT select list silently ordered deduplicated rows by a hidden column; Postgres and
    // DuckDB refuse the query.
    let error = must_err(
        seaglass_sql::engine::statement_translator::execute(
            "SELECT DISTINCT dept FROM employees ORDER BY salary",
            &tables(),
        ),
        "DISTINCT cannot order by an unpublished column",
    );
    let message = error.to_string();
    assert!(
        message.contains("ORDER BY column 'salary' is not in the DISTINCT select list"),
        "{message}"
    );

    let desc = execute("SELECT DISTINCT dept FROM employees ORDER BY dept DESC", &tables());
    assert_eq!(column_string_values(&desc, "dept"), vec!["Sales", "Eng"]);
    assert_eq!(
        execute("SELECT DISTINCT dept AS d FROM employees ORDER BY d", &tables()).height(),
        2
    );
    assert_eq!(
        execute("SELECT DISTINCT dept AS d FROM employees ORDER BY 1", &tables()).height(),
        2
    );
    assert_eq!(
        execute("SELECT DISTINCT * FROM employees ORDER BY salary DESC", &tables()).height(),
        5
    );
}

// --- Aggregate functions ---

#[test]
fn count_star() {
    let result = execute("SELECT COUNT(*) FROM employees", &tables());
    assert_eq!(result.height(), 1);
    // COUNT is an integer count, so it carries SQL's BIGINT type rather than Polars' UInt32
    // `len()`; the explicit type is also what lets it collect under a UNION ALL subquery. An
    // unnamed expression takes its SQL text as the column name, not Polars' `len`.
    assert_eq!(named_column(&result, "COUNT(*)").dtype(), &DataType::Int64);
    assert_eq!(column_i64_values(&result, "COUNT(*)"), vec![5]);

    let named = execute("SELECT COUNT(name) FROM employees", &tables());
    assert_eq!(named_column(&named, "COUNT(name)").dtype(), &DataType::Int64);
    assert_eq!(column_i64_values(&named, "COUNT(name)"), vec![5]);
}

#[test]
fn unnamed_expressions_are_named_after_their_sql_text() {
    // The translator named an expression after its root column, so `SELECT salary + 1`
    // published the computed values under `salary`; a later step read them as the original.
    let result = execute("SELECT salary + 1 FROM employees", &tables());
    assert_eq!(
        column_i64_values(&result, "salary + 1"),
        vec![80001, 95001, 60001, 70001, 110001]
    );

    let bare = execute("SELECT salary FROM employees", &tables());
    assert_eq!(
        column_i64_values(&bare, "salary"),
        vec![80000, 95000, 60000, 70000, 110000]
    );

    let aliased = execute("SELECT salary + 1 AS next FROM employees", &tables());
    assert_eq!(
        column_i64_values(&aliased, "next"),
        vec![80001, 95001, 60001, 70001, 110001]
    );

    let grouped = execute(
        "SELECT name, COUNT(*) FROM employees GROUP BY name",
        &tables(),
    );
    assert_eq!(column_i64_values(&grouped, "COUNT(*)"), vec![1, 1, 1, 1, 1]);
}

#[test]
fn count_star_collects_over_a_set_operation_subquery() {
    // `COUNT(*)` was `len()`, which failed to collect under a UNION ALL subquery with
    // "casting from UInt32 to UInt128 not supported"; the same count over a plain subquery
    // and over UNION (distinct) worked.
    let union_all = execute(
        "SELECT COUNT(*) AS c \
         FROM (SELECT name FROM employees UNION ALL SELECT name FROM employees) s",
        &tables(),
    );
    assert_eq!(column_i64_values(&union_all, "c"), vec![10]);

    let distinct = execute(
        "SELECT COUNT(*) AS c \
         FROM (SELECT name FROM employees UNION SELECT name FROM employees) s",
        &tables(),
    );
    assert_eq!(column_i64_values(&distinct, "c"), vec![5]);

    let empty = execute(
        "SELECT COUNT(*) AS c FROM employees WHERE salary > 999999",
        &tables(),
    );
    assert_eq!(column_i64_values(&empty, "c"), vec![0]);
}

#[test]
fn sum_aggregate() {
    let result = execute("SELECT SUM(salary) AS total FROM employees", &tables());
    assert_eq!(result.height(), 1);
    let total = must_ok(
        must_ok(
            result
                .column("total")
                .and_then(|column| column.get(0)),
            "sum row",
        )
        .try_extract::<i64>(),
        "sum value",
    );
    assert_eq!(total, 415_000);
}

#[test]
fn sum_integer_overflow_fails_instead_of_wrapping() {
    let tables = single_table(
        "t",
        must_ok(
            df! {
                "x" => &[i64::MAX, 1_i64],
            },
            "build overflow dataframe",
        ),
    );
    let error = execute_err("SELECT SUM(x) AS total FROM t", &tables);
    assert!(
        error.to_string().contains("SUM overflowed the 64-bit integer range"),
        "{error}"
    );
}

#[test]
fn constant_sum_checks_the_total_integer_range() {
    let inputs = single_table("t", must_ok(df! { "x" => [1_i64, 2] }, "constant SUM rows"));
    for value in ["9223372036854775807", "-4611686018427387905"] {
        let error = execute_err(&format!("SELECT SUM({value}) AS total FROM t"), &inputs);
        assert!(error.to_string().contains("SUM overflowed the 64-bit integer range"), "{error}");
    }
    let result = execute(
        "SELECT SUM(4611686018427387903) AS positive, SUM(-4611686018427387904) AS negative, \
         SUM(DISTINCT 9223372036854775807) AS distinct_value, SUM(1.5) AS floating FROM t",
        &inputs,
    );
    for (name, expected) in [("positive", i64::MAX - 1), ("negative", i64::MIN), ("distinct_value", i64::MAX)] {
        assert_eq!(must_ok(named_column(&result, name).get(0), "constant integer sum"), AnyValue::Int64(expected));
    }
    assert_eq!(must_ok(named_column(&result, "floating").get(0), "constant float sum"), AnyValue::Float64(3.0));
    let empty = execute("SELECT SUM(9223372036854775807) AS total FROM t WHERE 1 = 0", &inputs);
    assert_eq!(must_ok(named_column(&empty, "total").get(0), "empty constant sum"), AnyValue::Null);
}

#[test]
fn constant_window_sum_checks_each_partition_integer_range() {
    let inputs = single_table("t", must_ok(df! { "grp" => ["a", "b", "a"] }, "window SUM groups"));
    let error = execute_err("SELECT SUM(9223372036854775807) OVER (PARTITION BY grp) AS total FROM t", &inputs);
    assert!(error.to_string().contains("SUM overflowed the 64-bit integer range"), "{error}");
    let result = execute(
        "SELECT SUM(4611686018427387903) OVER (PARTITION BY grp) AS total, \
         SUM(1.5) OVER (PARTITION BY grp) AS floating FROM t",
        &inputs,
    );
    for (index, expected) in [i64::MAX - 1, 4_611_686_018_427_387_903, i64::MAX - 1].into_iter().enumerate() {
        assert_eq!(must_ok(named_column(&result, "total").get(index), "constant window sum"), AnyValue::Int64(expected));
    }
    for (index, expected) in [3.0_f64, 1.5, 3.0].into_iter().enumerate() {
        assert_eq!(must_ok(named_column(&result, "floating").get(index), "constant float window sum"), AnyValue::Float64(expected));
    }
}

#[test]
fn sum_over_no_rows_is_null_not_zero() {
    // Polars returns 0 for an integer SUM over no rows (or only nulls); SQL returns NULL.
    let empty = execute("SELECT SUM(salary) AS total FROM employees WHERE 1 = 0", &tables());
    assert_eq!(empty.height(), 1);
    assert!(
        empty
            .column("total")
            .and_then(|column| column.get(0))
            .is_ok_and(|value| value.is_null()),
        "SUM over no rows must be NULL"
    );

    let all_null = execute(
        "SELECT SUM(salary) AS total FROM employees WHERE salary IS NULL",
        &tables(),
    );
    assert!(
        all_null
            .column("total")
            .and_then(|column| column.get(0))
            .is_ok_and(|value| value.is_null()),
        "SUM over only nulls must be NULL"
    );

    let coalesced = execute(
        "SELECT COALESCE(SUM(salary), 0) AS total FROM employees WHERE 1 = 0",
        &tables(),
    );
    let coalesced_total = must_ok(
        must_ok(
            coalesced
                .column("total")
                .and_then(|column| column.get(0)),
            "coalesced sum row",
        )
        .try_extract::<i64>(),
        "coalesced sum value",
    );
    assert_eq!(coalesced_total, 0);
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
