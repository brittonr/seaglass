#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Undo/Redo tests — verify undo and redo work end-to-end via the Edit menu.
//!
//! Uses Edit menu → Undo / Redo items for a user-visible menu interaction.

mod common;

use seaglass_test_harness::driver::BrowserDriver;

const DOM_CLICK_OK_RESULT: &str = "ok";

async fn dispatch_click_by_test_id<D: BrowserDriver>(
    harness: &seaglass_test_harness::harness::WebTestHarness<D>,
    test_id: &str,
) -> Result<(), seaglass_test_harness::harness::HarnessError> {
    let test_id_json = serde_json::to_string(test_id).unwrap_or_else(|_| "\"\"".to_owned());
    let script = format!(
        r#"(() => {{
            const el = document.querySelector('[data-testid=' + {test_id_json} + ']');
            if (!el) return 'missing';
            el.scrollIntoView({{block: 'center', inline: 'center'}});
            el.click();
            return '{DOM_CLICK_OK_RESULT}';
        }})()"#
    );
    let result = harness.driver().exec_js(harness.tab(), &script).await?;
    if result == DOM_CLICK_OK_RESULT {
        Ok(())
    } else {
        harness.click_by_test_id(test_id).await
    }
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_undo_reverts_add_transformation() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_undo_reverts_add_transformation",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        common::import_workflow_data(&ctx.harness).await?;
                        ctx.step("wait for data");
                        ctx.harness
                            .wait_for_text("3 rows", std::time::Duration::from_secs(5))
                            .await?;

                        ctx.step("add transformation");
                        seaglass_test_harness::test_setup::select_transformation(
                            &ctx.harness,
                            "UpperCase",
                        )
                        .await?;
                        seaglass_test_harness::test_setup::select_column(&ctx.harness, "name")
                            .await?;
                        seaglass_test_harness::test_setup::click_add_transform(&ctx.harness)
                            .await?;

                        ctx.harness
                            .wait_for_text("Active (1)", std::time::Duration::from_secs(3))
                            .await?;

                        ctx.step("undo via Edit menu");
                        seaglass_test_harness::test_setup::click_menu_item(
                            &ctx.harness,
                            seaglass_test_harness::test_setup::MenuItemTarget {
                                menu_test_id: "edit-menu",
                                item_test_id: "edit-menu-undo",
                            },
                        )
                        .await?;
                        ctx.harness
                            .wait_for_app_idle(std::time::Duration::from_secs(3))
                            .await?;

                        ctx.harness
                            .wait_for_text("Active (0)", std::time::Duration::from_secs(3))
                            .await?;

                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(2))
                            .await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_undo_reverts_add_transformation"
        );
    });
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_undo_then_redo() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_undo_then_redo",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        common::import_workflow_data(&ctx.harness).await?;
                        ctx.step("wait for data");
                        ctx.harness
                            .wait_for_text("3 rows", std::time::Duration::from_secs(5))
                            .await?;

                        ctx.step("add transformation");
                        seaglass_test_harness::test_setup::select_transformation(
                            &ctx.harness,
                            "UpperCase",
                        )
                        .await?;
                        seaglass_test_harness::test_setup::select_column(&ctx.harness, "name")
                            .await?;
                        seaglass_test_harness::test_setup::click_add_transform(&ctx.harness)
                            .await?;

                        ctx.harness
                            .wait_for_text("Active (1)", std::time::Duration::from_secs(3))
                            .await?;

                        ctx.step("undo");
                        seaglass_test_harness::test_setup::click_menu_item(
                            &ctx.harness,
                            seaglass_test_harness::test_setup::MenuItemTarget {
                                menu_test_id: "edit-menu",
                                item_test_id: "edit-menu-undo",
                            },
                        )
                        .await?;
                        ctx.harness
                            .wait_for_app_idle(std::time::Duration::from_secs(3))
                            .await?;

                        ctx.harness
                            .wait_for_text("Active (0)", std::time::Duration::from_secs(3))
                            .await?;

                        ctx.step("redo");
                        seaglass_test_harness::test_setup::click_menu_item(
                            &ctx.harness,
                            seaglass_test_harness::test_setup::MenuItemTarget {
                                menu_test_id: "edit-menu",
                                item_test_id: "edit-menu-redo",
                            },
                        )
                        .await?;
                        ctx.harness
                            .wait_for_app_idle(std::time::Duration::from_secs(3))
                            .await?;

                        ctx.harness
                            .wait_for_text("Active (1)", std::time::Duration::from_secs(3))
                            .await?;

                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(2))
                            .await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_undo_then_redo"
        );
    });
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::function_length,
        reason = "the browser oracle keeps the ordered apply undo redo state transition and its failure handoffs visible in one test"
    )
)]
fn interaction_column_type_conversion_undo_redo_round_trip() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_column_type_conversion_undo_redo_round_trip",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        common::import_workflow_data(&ctx.harness).await?;
                        ctx.step("wait for customer table");
                        ctx.harness
                            .wait_for_text("customer_id", std::time::Duration::from_secs(5))
                            .await?;
                        ctx.harness
                            .wait_for_text_in_test_id(
                                "column-type-trigger-customer_id",
                                "Integer",
                                std::time::Duration::from_secs(3),
                            )
                            .await?;

                        ctx.step("convert customer_id to Text");
                        dispatch_click_by_test_id(&ctx.harness, "column-type-trigger-customer_id")
                            .await?;
                        ctx.harness
                            .wait_for_test_id(
                                "type-conversion-menu-customer_id",
                                std::time::Duration::from_secs(3),
                            )
                            .await?;
                        ctx.harness
                            .click_by_test_id("type-conversion-option-customer_id-text")
                            .await?;
                        ctx.harness
                            .wait_for_text("Active (1)", std::time::Duration::from_secs(5))
                            .await?;
                        ctx.harness
                            .wait_for_text_in_test_id(
                                "column-type-trigger-customer_id",
                                "Text",
                                std::time::Duration::from_secs(5),
                            )
                            .await?;

                        ctx.step("undo conversion as one history entry");
                        seaglass_test_harness::test_setup::click_menu_item(
                            &ctx.harness,
                            seaglass_test_harness::test_setup::MenuItemTarget {
                                menu_test_id: "edit-menu",
                                item_test_id: "edit-menu-undo",
                            },
                        )
                        .await?;
                        ctx.harness
                            .wait_for_app_idle(std::time::Duration::from_secs(5))
                            .await?;
                        ctx.harness
                            .wait_for_text("Active (0)", std::time::Duration::from_secs(5))
                            .await?;
                        ctx.harness
                            .wait_for_text_in_test_id(
                                "column-type-trigger-customer_id",
                                "Integer",
                                std::time::Duration::from_secs(5),
                            )
                            .await?;

                        ctx.step("redo conversion as one history entry");
                        seaglass_test_harness::test_setup::click_menu_item(
                            &ctx.harness,
                            seaglass_test_harness::test_setup::MenuItemTarget {
                                menu_test_id: "edit-menu",
                                item_test_id: "edit-menu-redo",
                            },
                        )
                        .await?;
                        ctx.harness
                            .wait_for_app_idle(std::time::Duration::from_secs(5))
                            .await?;
                        ctx.harness
                            .wait_for_text("Active (1)", std::time::Duration::from_secs(5))
                            .await?;
                        ctx.harness
                            .wait_for_text_in_test_id(
                                "column-type-trigger-customer_id",
                                "Text",
                                std::time::Duration::from_secs(5),
                            )
                            .await?;

                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(2))
                            .await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_column_type_conversion_undo_redo_round_trip"
        );
    });
}
