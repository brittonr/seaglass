fn parse_coordinate_field(
    parsed: &serde_json::Value,
    field: CoordinateField<'_>,
) -> Result<u32, crate::harness::HarnessError> {
    let key = field.key;
    let context = field.context;
    let raw_value = parsed[key].as_u64().ok_or_else(|| {
        crate::harness::HarnessError::Driver(crate::driver::DriverError::Other(format!(
            "{context}: missing {key}"
        )))
    })?;
    u32::try_from(raw_value).map_err(|_| {
        crate::harness::HarnessError::Driver(crate::driver::DriverError::Other(format!(
            "{context}: {key} out of range"
        )))
    })
}

fn parse_xy_coords(target: CoordinateParseTarget<'_>) -> Result<(u32, u32), crate::harness::HarnessError> {
    let coords = target.coords;
    let context = target.context;
    let parsed: serde_json::Value = serde_json::from_str(coords).map_err(|error| {
        crate::harness::HarnessError::Driver(crate::driver::DriverError::Other(format!(
            "{context}: {error}"
        )))
    })?;
    let x = parse_coordinate_field(&parsed, CoordinateField { key: "x", context })?;
    let y = parse_coordinate_field(&parsed, CoordinateField { key: "y", context })?;
    Ok((x, y))
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "fallible shell and test helpers preserve structured failure evidence; assertions would replace required errors with panics"))]
fn parse_nested_xy_coords(
    target: NestedCoordinateParseTarget<'_>,
) -> Result<(u32, u32), crate::harness::HarnessError> {
    let point = target.parsed.get(target.field).ok_or_else(|| {
        crate::harness::HarnessError::Driver(crate::driver::DriverError::Other(format!(
            "{}: missing {}",
            target.context, target.field
        )))
    })?;
    let x = parse_coordinate_field(
        point,
        CoordinateField {
            key: "x",
            context: target.context,
        },
    )?;
    let y = parse_coordinate_field(
        point,
        CoordinateField {
            key: "y",
            context: target.context,
        },
    )?;
    Ok((x, y))
}

fn searchable_select_id_json(test_id: &str) -> String {
    serde_json::to_string(test_id).unwrap_or_else(|_| "\"\"".to_owned())
}

fn searchable_select_value_json(value: &str) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "\"\"".to_owned())
}

fn searchable_select_find_input_script(id_json: &str) -> String {
    format!(
        r#"(() => {{
            const wrapper = document.querySelector('[data-testid=' + {id_json} + ']');
            if (!wrapper) return 'null';
            const input = wrapper.querySelector('input');
            if (!input) return 'null';
            const r = input.getBoundingClientRect();
            return JSON.stringify({{x: Math.round(r.x + r.width/2), y: Math.round(r.y + r.height/2)}});
        }})()"#
    )
}

fn searchable_select_select_all_script(id_json: &str) -> String {
    format!(
        r#"(() => {{
            const wrapper = document.querySelector('[data-testid=' + {id_json} + ']');
            if (wrapper) {{
                const input = wrapper.querySelector('input');
                if (input) input.select();
            }}
        }})()"#
    )
}

fn searchable_select_exact_match_script(target: SearchableSelectJson<'_>) -> String {
    let id_json = target.id_json;
    let value_json = target.value_json;
    format!(
        r#"(() => {{
            const wrapper = document.querySelector('[data-testid=' + {id_json} + ']');
            if (!wrapper) return false;
            const options = wrapper.querySelectorAll('[class*="option"], [role="option"], li, .searchable-option');
            const target = {value_json};
            for (const opt of options) {{
                if (opt.textContent && opt.textContent.trim() === target) return true;
            }}
            return false;
        }})()"#
    )
}

fn searchable_select_click_option_script(target: SearchableSelectJson<'_>) -> String {
    let id_json = target.id_json;
    let value_json = target.value_json;
    format!(
        r#"(() => {{
            const wrapper = document.querySelector('[data-testid=' + {id_json} + ']');
            if (!wrapper) return 'null';
            const options = wrapper.querySelectorAll('[class*="option"], [role="option"], li, .searchable-option');
            const target = {value_json};
            for (const opt of options) {{
                if (opt.textContent && opt.textContent.trim() === target) {{
                    const r = opt.getBoundingClientRect();
                    return JSON.stringify({{x: Math.round(r.x + r.width/2), y: Math.round(r.y + r.height/2)}});
                }}
            }}
            return 'null';
        }})()"#
    )
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "fallible shell and test helpers preserve structured failure evidence; assertions would replace required errors with panics"))]
fn searchable_select_fast_input_script(target: SearchableSelectJson<'_>) -> String {
    let id_json = target.id_json;
    let value_json = target.value_json;
    format!(
        r#"(() => {{
            const wrapper = document.querySelector('[data-testid=' + {id_json} + ']');
            if (!wrapper) return 'missing-wrapper';
            const input = wrapper.querySelector('input');
            if (!input) return 'missing-input';
            input.focus();
            input.value = {value_json};
            input.dispatchEvent(new InputEvent('input', {{
                bubbles: true,
                cancelable: true,
                data: {value_json},
                inputType: 'insertText'
            }}));
            return '{FAST_SEARCHABLE_TYPED_RESULT}';
        }})()"#
    )
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "fallible shell and test helpers preserve structured failure evidence; assertions would replace required errors with panics"))]
fn searchable_select_fast_select_when_ready_script(target: SearchableSelectJson<'_>) -> String {
    let id_json = target.id_json;
    let value_json = target.value_json;
    format!(
        r#"(() => {{
            const wrapper = document.querySelector('[data-testid=' + {id_json} + ']');
            if (!wrapper) return false;
            const options = wrapper.querySelectorAll('[class*="option"], [role="option"], li, .searchable-option');
            const target = {value_json};
            for (const opt of options) {{
                if (opt.textContent && opt.textContent.trim() === target) {{
                    opt.dispatchEvent(new MouseEvent('mousedown', {{
                        bubbles: true,
                        cancelable: true,
                        button: 0
                    }}));
                    return {FAST_SEARCHABLE_SELECTED_RESULT};
                }}
            }}
            return false;
        }})()"#
    )
}

async fn click_searchable_input<D: BrowserDriver>(
    harness: &crate::harness::WebTestHarness<D>,
    target: SearchableInputTarget<'_>,
) -> Result<(), crate::harness::HarnessError> {
    let find_input = searchable_select_find_input_script(target.id_json);
    let coords = harness.driver().exec_js(harness.tab(), &find_input).await?;
    if coords == "null" || coords.is_empty() {
        return Err(crate::harness::HarnessError::ElementNotFound {
            selector: "[data-testid]".to_owned(),
            text: target.test_id.to_owned(),
        });
    }
    let (x, y) = parse_xy_coords(CoordinateParseTarget {
        coords: &coords,
        context: "coord parse",
    })?;
    harness.driver().click(harness.tab(), x, y).await?;
    Ok(())
}

async fn focus_and_type_searchable_value<D: BrowserDriver>(
    harness: &crate::harness::WebTestHarness<D>,
    target: SearchableValueTarget<'_>,
) -> Result<(), crate::harness::HarnessError> {
    let select_all = searchable_select_select_all_script(target.id_json);
    harness.driver().exec_js(harness.tab(), &select_all).await?;
    harness
        .driver()
        .type_text(harness.tab(), target.value)
        .await?;
    Ok(())
}

async fn wait_for_searchable_option<D: BrowserDriver>(
    harness: &crate::harness::WebTestHarness<D>,
    target: SearchableOptionWait<'_>,
) -> Result<(), crate::harness::HarnessError> {
    let exact_match_check = searchable_select_exact_match_script(target.json);
    harness
        .poll_until_js(&exact_match_check, target.timeout)
        .await
        .map_err(|_| crate::harness::HarnessError::ElementNotFound {
            selector: format!(
                "SearchableSelect option in [data-testid={}]",
                target.select.test_id
            ),
            text: target.select.value.to_owned(),
        })?;
    Ok(())
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "the pinned compiler rejects const evaluation because this helper implements a trait or calls non-const library operations"))]
fn fast_searchable_input_ready(
    result: &str,
    target: SearchableSelectTarget<'_>,
) -> Result<(), crate::harness::HarnessError> {
    if result == FAST_SEARCHABLE_TYPED_RESULT {
        return Ok(());
    }
    Err(crate::harness::HarnessError::ElementNotFound {
        selector: "SearchableSelect input in [data-testid]".to_owned(),
        text: target.test_id.to_owned(),
    })
}

async fn wait_for_fast_searchable_option_selected<D: BrowserDriver>(
    harness: &crate::harness::WebTestHarness<D>,
    target: SearchableOptionWait<'_>,
) -> Result<(), crate::harness::HarnessError> {
    let select_when_ready = searchable_select_fast_select_when_ready_script(target.json);
    harness
        .poll_until_js(&select_when_ready, target.timeout)
        .await
        .map_err(|_| crate::harness::HarnessError::ElementNotFound {
            selector: format!(
                "SearchableSelect option in [data-testid={}]",
                target.select.test_id
            ),
            text: target.select.value.to_owned(),
        })
}
