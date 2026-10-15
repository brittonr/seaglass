/// Assert that a table is internally rectangular.
pub fn assert_table_rectangular(table: &FixtureTable) -> Result<(), FixtureAssertionError> {
    for (row_index, row) in table.rows.iter().enumerate() {
        if row.len() != table.columns.len() {
            return Err(FixtureAssertionError::new(format!(
                "row {row_index} has {} values for {} columns",
                row.len(),
                table.columns.len()
            )));
        }
    }
    Ok(())
}

/// Assert an actual observation exactly matches expected normalized output.
pub fn assert_runtime_observation(
    expected: &RuntimeObservation,
    actual: &RuntimeObservation,
) -> Result<(), FixtureAssertionError> {
    assert_optional_table("output", &expected.output, &actual.output)?;
    assert_retained_outputs(&expected.retained_outputs, &actual.retained_outputs)?;
    assert_equal("validation", &expected.validation, &actual.validation)?;
    assert_equal("plan", &expected.plan, &actual.plan)?;
    assert_equal("cache", &expected.cache, &actual.cache)?;
    assert_equal("budget", &expected.budget, &actual.budget)?;
    assert_equal("error_label", &expected.error_label, &actual.error_label)?;
    Ok(())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "fixture mismatch diagnostics allocate owned messages through non-const test APIs"
    )
)]
fn assert_optional_table(
    label: &str,
    expected: &Option<FixtureTable>,
    actual: &Option<FixtureTable>,
) -> Result<(), FixtureAssertionError> {
    match (expected, actual) {
        (Some(expected_table), Some(actual_table)) => {
            assert_table(label, expected_table, actual_table)
        }
        (None, None) => Ok(()),
        _ => Err(FixtureAssertionError::new(format!(
            "{label} table presence mismatch: expected {} actual {}",
            expected.is_some(),
            actual.is_some()
        ))),
    }
}

fn assert_retained_outputs(
    expected: &std::collections::BTreeMap<String, FixtureTable>,
    actual: &std::collections::BTreeMap<String, FixtureTable>,
) -> Result<(), FixtureAssertionError> {
    assert!(
        expected.len() == actual.len(),
        "retained output count mismatch"
    );
    assert!(
        expected.keys().all(|k| actual.contains_key(k)),
        "actual is missing keys present in expected"
    );
    if expected.keys().ne(actual.keys()) {
        return Err(FixtureAssertionError::new(format!(
            "retained output keys mismatch: expected {:?} actual {:?}",
            expected.keys().collect::<Vec<_>>(),
            actual.keys().collect::<Vec<_>>()
        )));
    }
    for (key, expected_table) in expected {
        let Some(actual_table) = actual.get(key) else {
            return Err(FixtureAssertionError::new(format!(
                "missing retained output `{key}`"
            )));
        };
        assert_table(
            &format!("retained output `{key}`"),
            expected_table,
            actual_table,
        )?;
    }
    Ok(())
}

fn assert_table(
    label: &str,
    expected: &FixtureTable,
    actual: &FixtureTable,
) -> Result<(), FixtureAssertionError> {
    assert_table_rectangular(expected)?;
    assert_table_rectangular(actual)?;
    assert_equal(
        &format!("{label} columns"),
        &expected.columns,
        &actual.columns,
    )?;
    assert_equal(&format!("{label} rows"), &expected.rows, &actual.rows)?;
    Ok(())
}

fn assert_equal<T>(label: &str, expected: &T, actual: &T) -> Result<(), FixtureAssertionError>
where
    T: Eq + std::fmt::Debug,
{
    if expected == actual {
        Ok(())
    } else {
        Err(FixtureAssertionError::new(format!(
            "{label} mismatch: expected {expected:?} actual {actual:?}"
        )))
    }
}
