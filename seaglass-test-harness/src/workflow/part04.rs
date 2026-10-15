async fn try_fast_searchable_select<D: BrowserDriver>(
    harness: &crate::harness::WebTestHarness<D>,
    json: SearchableSelectJson<'_>,
    select: SearchableSelectTarget<'_>,
) -> Result<(), crate::harness::HarnessError> {
    let input_script = searchable_select_fast_input_script(json);
    let input_result = harness
        .driver()
        .exec_js(harness.tab(), &input_script)
        .await?;
    fast_searchable_input_ready(&input_result, select)?;
    wait_for_fast_searchable_option_selected(
        harness,
        SearchableOptionWait {
            json,
            select,
            timeout: FAST_SEARCHABLE_OPTION_WAIT,
        },
    )
    .await
}

async fn click_or_confirm_searchable_option<D: BrowserDriver>(
    harness: &crate::harness::WebTestHarness<D>,
    target: SearchableSelectJson<'_>,
) -> Result<(), crate::harness::HarnessError> {
    debug_assert!(!target.id_json.is_empty());
    debug_assert!(!target.value_json.is_empty());

    let click_exact = searchable_select_click_option_script(target);
    let coords = harness
        .driver()
        .exec_js(harness.tab(), &click_exact)
        .await?;
    if coords != "null" && !coords.is_empty() {
        let (option_x, option_y) = parse_xy_coords(CoordinateParseTarget {
            coords: &coords,
            context: "option coord parse",
        })?;
        harness
            .driver()
            .click(harness.tab(), option_x, option_y)
            .await?;
        return Ok(());
    }
    harness.driver().press_key(harness.tab(), "Enter").await?;
    Ok(())
}

/// Deterministic SearchableSelect interaction:
///
/// 1. Click the input inside the wrapper identified by `data-testid`
/// 2. Clear existing text and type the requested value
/// 3. Wait until the exact matching option appears in the dropdown
/// 4. Click the exact matching option, or press Enter if coordinates vanish
/// 5. Fail with `HarnessError::ElementNotFound` if the option never appears
///
/// No fixed sleeps — waits for the option transition and leaves downstream
/// readiness checks to the caller's next explicit assertion.
pub async fn select_searchable_exact<D: BrowserDriver>(
    harness: &crate::harness::WebTestHarness<D>,
    target: SearchableSelectTarget<'_>,
) -> Result<(), crate::harness::HarnessError> {
    debug_assert!(!target.test_id.trim().is_empty());
    debug_assert!(!target.value.trim().is_empty());

    let id_json = searchable_select_id_json(target.test_id);
    let value_json = searchable_select_value_json(target.value);
    let json = SearchableSelectJson {
        id_json: &id_json,
        value_json: &value_json,
    };

    if try_fast_searchable_select(harness, json, target)
        .await
        .is_ok()
    {
        return Ok(());
    }

    click_searchable_input(
        harness,
        SearchableInputTarget {
            id_json: &id_json,
            test_id: target.test_id,
        },
    )
    .await?;
    focus_and_type_searchable_value(
        harness,
        SearchableValueTarget {
            id_json: &id_json,
            value: target.value,
        },
    )
    .await?;
    wait_for_searchable_option(
        harness,
        SearchableOptionWait {
            json,
            select: target,
            timeout: UI_WAIT,
        },
    )
    .await?;
    click_or_confirm_searchable_option(harness, json).await?;
    Ok(())
}

/// Click a menu button, wait for the menu to open, then click a menu item.
///
/// `menu_test_id` is the `data-testid` of the menu trigger button.
/// `item_test_id` is the `data-testid` of the item to click.
/// Callers wait for the resulting selector, text, or count transition.
pub async fn click_menu_item<D: BrowserDriver>(
    harness: &crate::harness::WebTestHarness<D>,
    target: MenuItemTarget<'_>,
) -> Result<(), crate::harness::HarnessError> {
    harness.click_by_test_id(target.menu_test_id).await?;
    harness
        .wait_and_click_by_test_id(target.item_test_id, UI_WAIT)
        .await?;
    Ok(())
}

/// Switch to flow view.
///
/// Tries `data-testid="flow-view-tab"` first, then falls back to text
/// matching "Flow View" and "Flow" to handle different UI states.
pub async fn switch_to_flow_view<D: BrowserDriver>(
    harness: &crate::harness::WebTestHarness<D>,
) -> Result<(), crate::harness::HarnessError> {
    if harness.click_by_test_id("flow-view-tab").await.is_err() {
        if harness.click_by_text("*", "Flow View").await.is_err() {
            harness.click_by_text("div", "Flow").await?;
        }
    }
    harness
        .wait_for_selector("[data-testid=\"flow-canvas\"]", UI_WAIT)
        .await?;
    Ok(())
}

/// Dispatch a keyboard shortcut via JS `dispatchEvent`.
///
/// Dispatch directly to the Dioxus document listener when a shortcut needs
/// an explicit DOM keyboard event (for example Ctrl+/ in the command palette).
pub async fn dispatch_keyboard_shortcut<D: BrowserDriver>(
    harness: &crate::harness::WebTestHarness<D>,
    shortcut: KeyboardShortcut<'_>,
) -> Result<(), crate::harness::HarnessError> {
    let script = format!(
        r#"document.dispatchEvent(new KeyboardEvent('keydown', {{
            key: {key_json}, code: {code_json},
            ctrlKey: {ctrl}, shiftKey: {shift}, altKey: {alt},
            bubbles: true
        }}))"#,
        key_json = serde_json::to_string(shortcut.key).unwrap_or_else(|_| "\"\"".to_owned()),
        code_json = serde_json::to_string(shortcut.code).unwrap_or_else(|_| "\"\"".to_owned()),
        ctrl = shortcut.modifiers.is_ctrl_pressed,
        shift = shortcut.modifiers.is_shift_pressed,
        alt = shortcut.modifiers.is_alt_pressed,
    );
    harness.driver().exec_js(harness.tab(), &script).await?;
    Ok(())
}

/// Apply the current pipeline by clicking the Apply button.
pub async fn apply_current_pipeline<D: BrowserDriver>(
    harness: &crate::harness::WebTestHarness<D>,
) -> Result<(), crate::harness::HarnessError> {
    harness.click_by_test_id("apply-button").await?;
    harness.wait_for_app_idle(UI_WAIT).await?;
    Ok(())
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "fallible shell and test helpers preserve structured failure evidence; assertions would replace required errors with panics"))]
/// Open the command palette through the same shortcut path used by users.
pub async fn open_command_palette<D: BrowserDriver>(
    harness: &crate::harness::WebTestHarness<D>,
) -> Result<(), crate::harness::HarnessError> {
    dispatch_keyboard_shortcut(
        harness,
        KeyboardShortcut {
            key: "/",
            code: "Slash",
            modifiers: ShortcutModifiers {
                is_ctrl_pressed: true,
                is_shift_pressed: false,
                is_alt_pressed: false,
            },
        },
    )
    .await?;
    harness
        .wait_for_command_palette_open(true, COMMAND_PALETTE_WAIT)
        .await?;
    harness
        .wait_for_selector("[data-testid='command-palette']", COMMAND_PALETTE_WAIT)
        .await
}

/// Execute a command palette item after filtering by query.
pub async fn run_command_palette_command<D: BrowserDriver>(
    harness: &crate::harness::WebTestHarness<D>,
    command: CommandPaletteCommand<'_>,
) -> Result<(), crate::harness::HarnessError> {
    debug_assert!(!command.query.trim().is_empty());
    debug_assert!(!command.item_test_id.trim().is_empty());

    open_command_palette(harness).await?;
    harness
        .fill_input("command-palette-input", command.query)
        .await?;
    harness
        .wait_and_click_by_test_id(command.item_test_id, COMMAND_PALETTE_WAIT)
        .await?;
    harness
        .wait_for_command_palette_open(false, COMMAND_PALETTE_WAIT)
        .await?;
    harness
        .wait_for_selector_absent("[data-testid='command-palette']", COMMAND_PALETTE_WAIT)
        .await?;
    Ok(())
}

/// Wait for a selector to reach at least `minimum_count` matches.
pub async fn wait_for_selector_count_at_least<D: BrowserDriver>(
    harness: &crate::harness::WebTestHarness<D>,
    selector: &str,
    minimum_count: u32,
    timeout: std::time::Duration,
) -> Result<(), crate::harness::HarnessError> {
    let selector_json = serde_json::to_string(selector).unwrap_or_else(|_| "\"\"".to_owned());
    let script = format!(
        r#"(() => document.querySelectorAll({selector_json}).length >= {minimum_count})()"#
    );
    harness.poll_until_js(&script, timeout).await
}

/// Wait for a selector to reach at most `maximum_count` matches.
pub async fn wait_for_selector_count_at_most<D: BrowserDriver>(
    harness: &crate::harness::WebTestHarness<D>,
    selector: &str,
    maximum_count: u32,
    timeout: std::time::Duration,
) -> Result<(), crate::harness::HarnessError> {
    let selector_json = serde_json::to_string(selector).unwrap_or_else(|_| "\"\"".to_owned());
    let script = format!(
        r#"(() => document.querySelectorAll({selector_json}).length <= {maximum_count})()"#
    );
    harness.poll_until_js(&script, timeout).await
}
