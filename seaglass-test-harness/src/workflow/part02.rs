#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "the pinned compiler rejects const evaluation because this helper implements a trait or calls non-const library operations"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "fallible shell and test helpers preserve structured failure evidence; assertions would replace required errors with panics"))]
fn validate_column_conversion_row(
    expected_column: &str,
    row: &seaglass_runtime_fixtures::DogfoodUiColumnConversionRow,
) -> Result<ColumnConversionMenuExpectation, ColumnConversionPlanError> {
    let row_column = row.column_name.trim();
    if row_column != expected_column {
        return Err(ColumnConversionPlanError::MixedColumns {
            expected: expected_column.to_owned(),
            found: row.column_name.clone(),
        });
    }
    if row.id.trim().is_empty() {
        return Err(ColumnConversionPlanError::EmptyRowId {
            column_name: expected_column.to_owned(),
        });
    }
    if row.preview_text.trim().is_empty() {
        return Err(ColumnConversionPlanError::EmptyPreviewText {
            row_id: row.id.clone(),
        });
    }
    if row.selector_or_test_id.trim().is_empty() {
        return Err(ColumnConversionPlanError::EmptyOptionTestId {
            row_id: row.id.clone(),
        });
    }
    if row
        .format_test_id
        .as_deref()
        .is_some_and(|test_id| test_id.trim().is_empty())
    {
        return Err(ColumnConversionPlanError::EmptyFormatTestId {
            row_id: row.id.clone(),
        });
    }

    Ok(ColumnConversionMenuExpectation {
        row_id: row.id.clone(),
        preview_text: row.preview_text.clone(),
        invalid_sample: row.invalid_sample.clone(),
        option_test_id: row.selector_or_test_id.clone(),
        format_test_id: row.format_test_id.clone(),
        expected_disabled: !row.can_apply,
    })
}

pub fn column_conversion_menu_plan(
    rows: &[seaglass_runtime_fixtures::DogfoodUiColumnConversionRow],
) -> Result<ColumnConversionMenuPlan, ColumnConversionPlanError> {
    let first = rows.first().ok_or(ColumnConversionPlanError::EmptyRows)?;
    let column_name = first.column_name.trim();
    if column_name.is_empty() {
        return Err(ColumnConversionPlanError::EmptyColumnName);
    }
    let column_suffix = column_suffix(column_name);
    let expectations = rows
        .iter()
        .map(|row| validate_column_conversion_row(column_name, row))
        .collect::<Result<Vec<_>, _>>()?;

    Ok(ColumnConversionMenuPlan {
        column_name: column_name.to_owned(),
        trigger_test_id: format!("column-type-trigger-{column_suffix}"),
        menu_test_id: format!("type-conversion-menu-{column_suffix}"),
        column_suffix,
        expectations,
    })
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "fallible shell and test helpers preserve structured failure evidence; assertions would replace required errors with panics"))]
fn column_conversion_menu_diagnostic_script(
    plan: &ColumnConversionMenuPlan,
) -> Result<String, crate::harness::HarnessError> {
    let menu_id_json = serde_json::to_string(&plan.menu_test_id)
        .map_err(|error| driver_other(format!("menu id encode failed: {error}")))?;
    let expectations_json = serde_json::to_string(&plan.expectations)
        .map_err(|error| driver_other(format!("menu expectations encode failed: {error}")))?;

    Ok(format!(
        r#"(() => {{
            const menuId = {menu_id_json};
            const expectations = {expectations_json};
            const byTestId = (id) => document.querySelector('[data-testid=' + JSON.stringify(id) + ']');
            const menu = byTestId(menuId);
            if (!menu) {{
                return JSON.stringify({{ ok: false, missing: ['menu:' + menuId] }});
            }}
            const text = menu.textContent || '';
            const missing = [];
            for (const expectation of expectations) {{
                if (!text.includes(expectation.preview_text)) {{
                    missing.push('preview:' + expectation.row_id);
                }}
                if (expectation.invalid_sample !== null && !text.includes(expectation.invalid_sample)) {{
                    missing.push('invalid_sample:' + expectation.row_id);
                }}
                if (expectation.format_test_id !== null && !byTestId(expectation.format_test_id)) {{
                    missing.push('format:' + expectation.row_id);
                }}
                const option = byTestId(expectation.option_test_id);
                if (!option) {{
                    missing.push('option:' + expectation.row_id);
                    continue;
                }}
                if (Boolean(option.disabled) !== expectation.expected_disabled) {{
                    missing.push('disabled:' + expectation.row_id);
                }}
            }}
            return JSON.stringify({{ ok: missing.length === 0, missing }});
        }})()"#
    ))
}

fn column_conversion_menu_ready_script(
    plan: &ColumnConversionMenuPlan,
) -> Result<String, crate::harness::HarnessError> {
    let diagnostic_script = column_conversion_menu_diagnostic_script(plan)?;
    Ok(format!("(() => JSON.parse({diagnostic_script}).ok)()"))
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "fallible shell and test helpers preserve structured failure evidence; assertions would replace required errors with panics"))]
pub async fn assert_column_conversion_menu_contract<D: BrowserDriver>(
    harness: &crate::harness::WebTestHarness<D>,
    rows: &[seaglass_runtime_fixtures::DogfoodUiColumnConversionRow],
    timeout: std::time::Duration,
) -> Result<(), crate::harness::HarnessError> {
    let plan = column_conversion_menu_plan(rows).map_err(column_conversion_plan_error)?;
    let absent_selector = format!("[data-testid=\"{}\"]", plan.menu_test_id);
    let diagnostic_script = column_conversion_menu_diagnostic_script(&plan)?;
    let ready_script = column_conversion_menu_ready_script(&plan)?;

    harness.click_by_test_id(&plan.trigger_test_id).await?;
    harness
        .wait_for_test_id(&plan.menu_test_id, timeout)
        .await?;
    if let Err(error) = harness.poll_until_js(&ready_script, timeout).await {
        let diagnostics = harness
            .driver()
            .exec_js(harness.tab(), &diagnostic_script)
            .await
            .unwrap_or_else(|driver_error| format!("diagnostic unavailable: {driver_error}"));
        return Err(driver_other(format!(
            "{COLUMN_CONVERSION_MENU_MISMATCH} for {}: {diagnostics}; wait_error={error}",
            plan.column_name
        )));
    }
    harness.click_by_test_id(&plan.trigger_test_id).await?;
    harness
        .wait_for_selector_absent(&absent_selector, timeout)
        .await?;
    Ok(())
}

/// Select a transformation type by clicking the SearchableSelect and typing.
///
/// Locates `[data-testid="transform-type-select"]`, clicks its input,
/// types the name, waits for the exact matching option, and confirms.
pub async fn select_transformation(
    harness: &crate::harness::WebTestHarness<crate::drivers::omp::OmpDriver>,
    transform_name: &str,
) -> Result<(), crate::harness::HarnessError> {
    select_searchable_exact(
        harness,
        SearchableSelectTarget {
            test_id: "transform-type-select",
            value: transform_name,
        },
    )
    .await
}

/// Select a source column by clicking the SearchableSelect and typing.
///
/// Locates `[data-testid="transform-column-select"]`, clicks its input,
/// types the name, waits for the exact matching option, and confirms.
pub async fn select_column(
    harness: &crate::harness::WebTestHarness<crate::drivers::omp::OmpDriver>,
    column_name: &str,
) -> Result<(), crate::harness::HarnessError> {
    select_searchable_exact(
        harness,
        SearchableSelectTarget {
            test_id: "transform-column-select",
            value: column_name,
        },
    )
    .await
}

/// Wait for the default sample data fixture to be visible.
pub async fn wait_for_sample_data<D: BrowserDriver>(
    harness: &crate::harness::WebTestHarness<D>,
) -> Result<(), crate::harness::HarnessError> {
    wait_for_sample_data_with_timeout(harness, UI_WAIT).await
}

/// Wait for sample data with a caller-owned timeout for focused tests.
pub async fn wait_for_sample_data_with_timeout<D: BrowserDriver>(
    harness: &crate::harness::WebTestHarness<D>,
    timeout: std::time::Duration,
) -> Result<(), crate::harness::HarnessError> {
    harness.wait_for_text(SAMPLE_ROW_COUNT_TEXT, timeout).await
}

/// Wait for the active transformation count label.
pub async fn wait_for_active_transform_count<D: BrowserDriver>(
    harness: &crate::harness::WebTestHarness<D>,
    count: u32,
) -> Result<(), crate::harness::HarnessError> {
    let label = format!("Active ({count})");
    harness.wait_for_text(&label, UI_WAIT).await
}

/// Click a test-id control only when it exists and is not disabled.
pub async fn click_enabled_test_id<D: BrowserDriver>(
    harness: &crate::harness::WebTestHarness<D>,
    test_id: &str,
) -> Result<(), crate::harness::HarnessError> {
    if harness
        .element_attribute(test_id, DISABLED_ATTRIBUTE)
        .await?
        .is_some()
    {
        return Err(crate::harness::HarnessError::Driver(crate::driver::DriverError::Other(
            format!("{DISABLED_CONTROL_ERROR}: {test_id}"),
        )));
    }

    harness.click_by_test_id(test_id).await
}

/// Click the "Add transformation" button.
///
/// Callers wait for the resulting active-transform count or downstream output,
/// so this helper does not add an extra best-effort idle probe.
pub async fn click_add_transform(harness: &crate::harness::WebTestHarness<crate::drivers::omp::OmpDriver>) -> Result<(), crate::harness::HarnessError> {
    click_enabled_test_id(harness, "transform-add-button").await?;
    Ok(())
}

/// Add the standard UpperCase(name) transformation used by workflow tests.
pub async fn add_uppercase_name_transformation(
    harness: &crate::harness::WebTestHarness<crate::drivers::omp::OmpDriver>,
) -> Result<(), crate::harness::HarnessError> {
    select_transformation(harness, "UpperCase").await?;
    select_column(harness, "name").await?;
    click_add_transform(harness).await?;
    wait_for_active_transform_count(harness, DEFAULT_ACTIVE_TRANSFORM_COUNT).await
}
