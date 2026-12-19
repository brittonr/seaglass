






const RAPID_MENU_SWITCH_TIMEOUT_SECS: u64 = 3;

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "the pinned compiler rejects const evaluation because the selector helper formats an owned string"))]
fn menu_dropdown(menu: &str) -> String {
    format!("{menu}-menu-dropdown")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MenuOpenTarget<'a> {
    button_test_id: &'a str,
    menu_name: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MenuDismissTarget<'a> {
    button_test_id: &'a str,
    dropdown_test_id: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MenuSwitchState<'a> {
    dropdown_test_id: &'a str,
    sentinel_test_id: &'a str,
    previous_dropdown_test_id: Option<&'a str>,
}

const fn rapid_menu_switch_timeout() -> std::time::Duration {
    std::time::Duration::from_secs(RAPID_MENU_SWITCH_TIMEOUT_SECS)
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "the pinned compiler rejects const evaluation because serde JSON serialization allocates and is non-const"))]
fn json_string(value: &str) -> String {
    match serde_json::to_string(value) {
        Ok(serialized) => serialized,
        Err(_) => "\"\"".to_owned(),
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "the pinned compiler rejects const evaluation because serde JSON serialization allocates and is non-const"))]
fn json_optional_string(value: Option<&str>) -> String {
    match serde_json::to_string(&value) {
        Ok(serialized) => serialized,
        Err(_) => "null".to_owned(),
    }
}

fn menu_switch_state_script(target: MenuSwitchState<'_>) -> String {
    let dropdown = json_string(target.dropdown_test_id);
    let sentinel = json_string(target.sentinel_test_id);
    let previous = json_optional_string(target.previous_dropdown_test_id);
    format!(
        r#"(() => {{
            const selector = id => '[data-testid="' + id.replace(/\\/g, '\\\\').replace(/"/g, '\\"') + '"]';
            const present = id => document.querySelector(selector(id)) !== null;
            const absent = id => document.querySelector(selector(id)) === null;
            const previous = {previous};
            return present({dropdown}) && present({sentinel}) && (previous === null || absent(previous));
        }})()"#
    )
}

async fn wait_for_menu_switch_state(
    ctx: &seaglass_test_harness::browser_test::BrowserTestContext<seaglass_test_harness::drivers::omp::OmpDriver>,
    target: MenuSwitchState<'_>,
) -> Result<(), seaglass_test_harness::harness::HarnessError> {
    let script = menu_switch_state_script(target);
    ctx.harness
        .poll_until_js(&script, rapid_menu_switch_timeout())
        .await?;
    ctx.harness.wait_for_no_panic(std::time::Duration::from_secs(1)).await
}

#[test]
fn menu_switch_state_script_requires_open_dropdown_and_sentinel() {
    let script = menu_switch_state_script(MenuSwitchState {
        dropdown_test_id: "file-menu-dropdown",
        sentinel_test_id: "save-pipeline-button",
        previous_dropdown_test_id: None,
    });

    assert!(script.contains("present(\"file-menu-dropdown\")"));
    assert!(script.contains("present(\"save-pipeline-button\")"));
    assert!(script.contains("previous === null"));
}

#[test]
fn menu_switch_state_script_rejects_still_open_previous_dropdown() {
    let script = menu_switch_state_script(MenuSwitchState {
        dropdown_test_id: "edit-menu-dropdown",
        sentinel_test_id: "edit-menu-undo",
        previous_dropdown_test_id: Some("file-menu-dropdown"),
    });

    assert!(script.contains("const previous = \"file-menu-dropdown\""));
    assert!(script.contains("absent(previous)"));
}

async fn open_menu(
    ctx: &seaglass_test_harness::browser_test::BrowserTestContext<seaglass_test_harness::drivers::omp::OmpDriver>,
    target: MenuOpenTarget<'_>,
) -> Result<String, seaglass_test_harness::harness::HarnessError> {
    let dropdown = menu_dropdown(target.menu_name);
    ctx.step(&format!("open {} menu", target.menu_name));
    ctx.harness.click_by_test_id(target.button_test_id).await?;
    ctx.harness
        .wait_for_test_id(&dropdown, std::time::Duration::from_secs(3))
        .await?;
    ctx.harness
        .wait_for_no_panic(std::time::Duration::from_secs(2))
        .await?;
    Ok(dropdown)
}

async fn dismiss_menu(
    ctx: &seaglass_test_harness::browser_test::BrowserTestContext<seaglass_test_harness::drivers::omp::OmpDriver>,
    target: MenuDismissTarget<'_>,
) -> Result<(), seaglass_test_harness::harness::HarnessError> {
    ctx.step("dismiss menu");
    ctx.harness.click_by_test_id(target.button_test_id).await?;
    ctx.harness
        .wait_for_selector_absent(
            &format!("[data-testid='{}']", target.dropdown_test_id),
            std::time::Duration::from_secs(3),
        )
        .await?;
    ctx.harness
        .wait_for_no_panic(std::time::Duration::from_secs(1))
        .await?;
    Ok(())
}

// ── Edit menu ───────────────────────────────────────────────────

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_menu_edit_opens() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_menu_edit_opens",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        let dropdown = open_menu(
                            ctx,
                            MenuOpenTarget {
                                button_test_id: "edit-menu",
                                menu_name: "edit",
                            },
                        )
                        .await?;

                        ctx.step("check edit menu items");
                        for item in ["edit-menu-undo", "edit-menu-redo", "edit-copy-table-tsv"] {
                            ctx.harness
                                .wait_for_test_id(item, std::time::Duration::from_secs(2))
                                .await?;
                        }

                        dismiss_menu(
                            ctx,
                            MenuDismissTarget {
                                button_test_id: "edit-menu",
                                dropdown_test_id: &dropdown,
                            },
                        )
                        .await
                    })
                },
            )
            .await,
            "interaction_menu_edit_opens"
        );
    });
}

// ── View menu ───────────────────────────────────────────────────

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_menu_view_opens() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_menu_view_opens",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        let dropdown = open_menu(
                            ctx,
                            MenuOpenTarget {
                                button_test_id: "view-menu",
                                menu_name: "view",
                            },
                        )
                        .await?;

                        ctx.step("check view menu items");
                        for item in [
                            "view-theme-light",
                            "view-theme-dark",
                            "view-theme-retro",
                            "view-toggle-left-sidebar",
                        ] {
                            ctx.harness
                                .wait_for_test_id(item, std::time::Duration::from_secs(2))
                                .await?;
                        }

                        dismiss_menu(
                            ctx,
                            MenuDismissTarget {
                                button_test_id: "view-menu",
                                dropdown_test_id: &dropdown,
                            },
                        )
                        .await
                    })
                },
            )
            .await,
            "interaction_menu_view_opens"
        );
    });
}

// ── Help menu ───────────────────────────────────────────────────
