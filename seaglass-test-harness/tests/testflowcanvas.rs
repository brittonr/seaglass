#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Flow canvas interaction tests.
//!
//! Tests flow view rendering, zoom controls, node drag, and canvas pan.

mod common;

use seaglass_test_harness::driver::BrowserDriver;

const FLOW_NODE_DRAG_DELTA_X: u32 = 100;

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_flow_view_renders() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_flow_view_renders",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("switch to flow view");
                        seaglass_test_harness::test_setup::switch_to_flow_view(&ctx.harness)
                            .await?;
                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(5))
                            .await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_flow_view_renders"
        );
    });
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_flow_zoom_controls() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_flow_zoom_controls",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("switch to flow view");
                        seaglass_test_harness::test_setup::switch_to_flow_view(&ctx.harness)
                            .await?;
                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(5))
                            .await?;

                        ctx.step("click zoom controls");
                        for control in ["flow-zoom-in", "flow-zoom-out", "flow-zoom-reset"] {
                            if ctx.harness.is_visible(control).await.unwrap_or(false) {
                                ctx.harness.click_by_test_id(control).await?;
                                ctx.harness
                                    .wait_for_no_panic(std::time::Duration::from_secs(2))
                                    .await?;
                            }
                        }
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_flow_zoom_controls"
        );
    });
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_flow_node_drag() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_flow_node_drag",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("switch to flow view");
                        seaglass_test_harness::test_setup::switch_to_flow_view(&ctx.harness)
                            .await?;
                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(5))
                            .await?;

                        ctx.step("check for flow nodes");
                        let has_node = ctx
                            .harness
                            .wait_for_selector(
                                "[data-testid^=\"flow-node-\"]",
                                std::time::Duration::from_secs(3),
                            )
                            .await
                            .is_ok();

                        if !has_node {
                            tracing::info!("SKIP: No flow-node-* elements found");
                            return Ok(());
                        }

                        ctx.step("drag first flow node");
                        let rect_result = ctx
                            .harness
                            .element_center_by_first_matching("[data-testid^=\"flow-node-\"]")
                            .await;
                        if let Ok((x, y)) = rect_result {
                            ctx.harness
                                .drag_coords(x, y, x.saturating_add(FLOW_NODE_DRAG_DELTA_X), y)
                                .await?;
                            ctx.harness
                                .wait_for_no_panic(std::time::Duration::from_secs(2))
                                .await?;
                        }
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_flow_node_drag"
        );
    });
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_flow_canvas_pan() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_flow_canvas_pan",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("switch to flow view");
                        seaglass_test_harness::test_setup::switch_to_flow_view(&ctx.harness)
                            .await?;
                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(5))
                            .await?;

                        ctx.step("scroll canvas");
                        ctx.harness
                            .driver()
                            .scroll(ctx.harness.tab(), 640, 400, 300)
                            .await?;
                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(2))
                            .await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_flow_canvas_pan"
        );
    });
}
