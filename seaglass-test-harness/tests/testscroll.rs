#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Scroll and pagination tests.
//!
//! Tests that scrolling the data table works without crashes and
//! that content remains accessible after scrolling.
//!
//! Run with: cargo nextest run -p seaglass-test-harness -E 'test(interaction_scroll)' --run-ignored all

mod common;

use seaglass_test_harness::driver::BrowserDriver;

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_scroll_table_down() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_scroll_table_down",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        common::import_workflow_data(&ctx.harness).await?;
                        ctx.step("wait for data");
                        ctx.harness
                            .wait_for_text("customer_id", std::time::Duration::from_secs(5))
                            .await?;

                        ctx.step("scroll down");
                        ctx.harness
                            .driver()
                            .scroll(ctx.harness.tab(), 640, 400, 500)
                            .await?;
                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(2))
                            .await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_scroll_table_down"
        );
    });
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_scroll_to_bottom_and_back() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_scroll_to_bottom_and_back",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        common::import_workflow_data(&ctx.harness).await?;
                        ctx.step("wait for data");
                        ctx.harness
                            .wait_for_text("customer_id", std::time::Duration::from_secs(5))
                            .await?;

                        ctx.step("scroll down multiple times");
                        for _ in 0..5 {
                            ctx.harness
                                .driver()
                                .scroll(ctx.harness.tab(), 640, 400, 1000)
                                .await?;
                        }
                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(2))
                            .await?;

                        ctx.step("scroll back up");
                        for _ in 0..5 {
                            ctx.harness
                                .driver()
                                .scroll(ctx.harness.tab(), 640, 400, -1000)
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
            "interaction_scroll_to_bottom_and_back"
        );
    });
}
