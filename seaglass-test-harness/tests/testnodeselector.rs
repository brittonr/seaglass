#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Node selector tests — verify switching between nodes in the sidebar.
//!
//! Run with: cargo nextest run -p seaglass-test-harness -E 'test(interaction_node_selector)' --run-ignored all

mod common;

use seaglass_test_harness::driver::BrowserDriver;

// ── Node selector is visible ────────────────────────────────────

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_node_selector_visible() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_node_selector_visible",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        common::import_workflow_data(&ctx.harness).await?;
                        ctx.step("wait for data");
                        ctx.harness
                            .wait_for_text("3 rows", std::time::Duration::from_secs(5))
                            .await?;

                        let is_visible = ctx
                            .harness
                            .is_visible("node-selector")
                            .await
                            .unwrap_or(false);
                        assert!(is_visible, "node-selector must be visible for imported data");

                        ctx.step("read node-selector text");
                        let text = ctx.harness.text_by_test_id("node-selector").await?;
                        assert!(
                            !text.trim().is_empty(),
                            "node-selector should show a node name, got empty"
                        );

                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(2))
                            .await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_node_selector_visible"
        );
    });
}

// ── Click node selector doesn't crash ───────────────────────────

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_node_selector_click() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_node_selector_click",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        common::import_workflow_data(&ctx.harness).await?;
                        ctx.step("wait for data");
                        ctx.harness
                            .wait_for_text("3 rows", std::time::Duration::from_secs(5))
                            .await?;

                        assert!(ctx.harness.is_visible("node-selector").await?);

                        ctx.step("click node-selector");
                        ctx.harness.click_by_test_id("node-selector").await?;
                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(3))
                            .await?;

                        ctx.step("dismiss dropdown");
                        ctx.harness
                            .driver()
                            .press_key(ctx.harness.tab(), "Escape")
                            .await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_node_selector_click"
        );
    });
}
