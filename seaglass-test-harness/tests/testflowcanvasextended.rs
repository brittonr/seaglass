#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Extended flow canvas tests — run pipeline, zoom fit, and context menu.

mod common;

use seaglass_test_harness::driver::BrowserDriver;

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_flow_run_pipeline() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_flow_run_pipeline",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("switch to flow view");
                        seaglass_test_harness::test_setup::switch_to_flow_view(&ctx.harness)
                            .await?;
                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(3))
                            .await?;

                        if !ctx
                            .harness
                            .is_visible("flow-run-pipeline")
                            .await
                            .unwrap_or(false)
                        {
                            tracing::info!("SKIP: flow-run-pipeline not visible");
                            return Ok(());
                        }

                        ctx.step("click run pipeline");
                        ctx.harness.click_by_test_id("flow-run-pipeline").await?;
                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(5))
                            .await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_flow_run_pipeline"
        );
    });
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_flow_zoom_fit() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_flow_zoom_fit",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("switch to flow view");
                        seaglass_test_harness::test_setup::switch_to_flow_view(&ctx.harness)
                            .await?;
                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(3))
                            .await?;

                        if !ctx
                            .harness
                            .is_visible("flow-zoom-fit")
                            .await
                            .unwrap_or(false)
                        {
                            tracing::info!("SKIP: flow-zoom-fit not visible");
                            return Ok(());
                        }

                        ctx.step("click zoom fit");
                        ctx.harness.click_by_test_id("flow-zoom-fit").await?;
                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(2))
                            .await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_flow_zoom_fit"
        );
    });
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_flow_context_menu_canvas() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_flow_context_menu_canvas",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("switch to flow view");
                        seaglass_test_harness::test_setup::switch_to_flow_view(&ctx.harness)
                            .await?;
                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(3))
                            .await?;

                        ctx.step("get canvas center");
                        let center = ctx.harness.element_center_by_test_id("flow-canvas").await;
                        if let Ok((cx, cy)) = center {
                            ctx.step("open context menu");
                            ctx.harness.open_context_menu_at(cx, cy).await?;
                            ctx.harness
                                .wait_for_test_id(
                                    "context-menu-add-node",
                                    std::time::Duration::from_secs(2),
                                )
                                .await?;

                            let text = ctx.harness.page_text().await?;
                            assert!(
                                text.contains("Add Node"),
                                "Context menu should contain 'Add Node'"
                            );
                        }

                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(2))
                            .await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_flow_context_menu_canvas"
        );
    });
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_flow_context_menu_dismiss() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_flow_context_menu_dismiss",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("switch to flow view");
                        seaglass_test_harness::test_setup::switch_to_flow_view(&ctx.harness)
                            .await?;
                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(3))
                            .await?;

                        let center = ctx.harness.element_center_by_test_id("flow-canvas").await;
                        if let Ok((cx, cy)) = center {
                            ctx.step("open context menu");
                            ctx.harness.open_context_menu_at(cx, cy).await?;
                            ctx.harness
                                .wait_for_test_id(
                                    "context-menu-add-node",
                                    std::time::Duration::from_secs(2),
                                )
                                .await?;

                            ctx.step("dismiss with Escape");
                            ctx.harness
                                .driver()
                                .press_key(ctx.harness.tab(), "Escape")
                                .await?;
                            ctx.harness
                                .wait_for_selector_absent(
                                    "[data-testid='context-menu-add-node']",
                                    std::time::Duration::from_secs(2),
                                )
                                .await?;
                        }

                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(2))
                            .await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_flow_context_menu_dismiss"
        );
    });
}
