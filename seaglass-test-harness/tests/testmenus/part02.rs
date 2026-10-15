#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_menu_help_opens() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_menu_help_opens",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        let dropdown = open_menu(
                            ctx,
                            MenuOpenTarget {
                                button_test_id: "help-menu",
                                menu_name: "help",
                            },
                        )
                        .await?;

                        ctx.step("check help menu items");
                        for item in ["help-documentation", "help-about"] {
                            ctx.harness
                                .wait_for_test_id(item, std::time::Duration::from_secs(2))
                                .await?;
                        }

                        dismiss_menu(
                            ctx,
                            MenuDismissTarget {
                                button_test_id: "help-menu",
                                dropdown_test_id: &dropdown,
                            },
                        )
                        .await
                    })
                },
            )
            .await,
            "interaction_menu_help_opens"
        );
    });
}

// ── Rapid menu switching ────────────────────────────────────────

async fn verify_rapid_menu_switch(
    ctx: &seaglass_test_harness::browser_test::BrowserTestContext<seaglass_test_harness::drivers::omp::OmpDriver>,
) -> Result<(), seaglass_test_harness::harness::HarnessError> {
    debug_assert!(!ctx.harness.config().app_url.trim().is_empty());
    debug_assert!(!ctx.harness.config().ready_selector.trim().is_empty());

    let menus = [
        ("file-menu", "file", "save-pipeline-button"),
        ("edit-menu", "edit", "edit-menu-undo"),
        ("view-menu", "view", "view-theme-light"),
        ("help-menu", "help", "help-documentation"),
    ];

    let mut previous_dropdown: Option<String> = None;
    let mut final_menu_button = None;
    let mut final_dropdown = None;
    for (button, menu_name, sentinel) in menus {
        let previous = previous_dropdown.as_deref();
        let dropdown = menu_dropdown(menu_name);
        ctx.step(&format!("switch to {menu_name} menu"));
        ctx.harness.click_by_test_id(button).await?;
        wait_for_menu_switch_state(
            ctx,
            MenuSwitchState {
                dropdown_test_id: &dropdown,
                sentinel_test_id: sentinel,
                previous_dropdown_test_id: previous,
            },
        )
        .await?;
        previous_dropdown = Some(dropdown.clone());
        final_menu_button = Some(button);
        final_dropdown = Some(dropdown);
    }

    if let (Some(button), Some(dropdown)) = (final_menu_button, final_dropdown.as_deref()) {
        dismiss_menu(
            ctx,
            MenuDismissTarget {
                button_test_id: button,
                dropdown_test_id: dropdown,
            },
        )
        .await?;
    }

    ctx.step("verify data intact");
    ctx.harness
        .wait_for_text_in_test_id("row-count-display", "3", std::time::Duration::from_secs(3))
        .await?;
    Ok(())
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_menu_rapid_switch() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_menu_rapid_switch",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| Box::pin(async move {
                    common::import_workflow_data(&ctx.harness).await?;
                    verify_rapid_menu_switch(ctx).await
                }),
            )
            .await,
            "interaction_menu_rapid_switch"
        );
    });
}
