#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Interaction smoke tests — tests that mutate app state via clicks/keys.
//!
//! Each test gets its own harness + tab since it modifies the app.
//!
//! Run with: cargo nextest run -p seaglass-test-harness -E 'test(interaction_)' --run-ignored all

mod common;

use seaglass_test_harness::driver::BrowserDriver;

// ── Keyboard interaction ────────────────────────────────────────

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_escape_no_crash() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_escape_no_crash",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("press Escape");
                        ctx.harness
                            .driver()
                            .press_key(ctx.harness.tab(), "Escape")
                            .await?;
                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(2))
                            .await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_escape_no_crash"
        );
    });
}

// ── Tab switching ───────────────────────────────────────────────

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_tab_switch_roundtrip() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_tab_switch_roundtrip",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        common::import_workflow_data(&ctx.harness).await?;
                        ctx.step("switch to Flow View");
                        ctx.harness.click_by_test_id("flow-view-tab").await?;
                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(5))
                            .await?;

                        ctx.step("switch back to Data Table");
                        ctx.harness.click_by_test_id("main-content-tab").await?;
                        ctx.harness
                            .wait_for_text("customer_id", std::time::Duration::from_secs(5))
                            .await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_tab_switch_roundtrip"
        );
    });
}

// ── Menu interaction ────────────────────────────────────────────

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_file_menu_click() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_file_menu_click",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("click File menu");
                        ctx.harness.click_by_test_id("file-menu").await?;
                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(2))
                            .await?;

                        ctx.step("close menu");
                        ctx.harness
                            .driver()
                            .press_key(ctx.harness.tab(), "Escape")
                            .await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_file_menu_click"
        );
    });
}

// ── Apply transformations ───────────────────────────────────────

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_apply_no_crash() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_apply_no_crash",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        common::import_workflow_data(&ctx.harness).await?;
                        ctx.step("click Apply");
                        ctx.harness.click_by_test_id("apply-button").await?;
                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(5))
                            .await?;

                        ctx.step("verify data intact");
                        ctx.harness
                            .wait_for_text("3 rows", std::time::Duration::from_secs(5))
                            .await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_apply_no_crash"
        );
    });
}
