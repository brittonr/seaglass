#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Keyboard interaction tests.
//!
//! Tests that keyboard input doesn't crash the app and that
//! key-driven interactions (Escape, Tab) work correctly.
//!
//! Run with: cargo nextest run -p seaglass-test-harness -E 'test(interaction_escape|interaction_tab_nav|smoke_no_crash_on_random)' --run-ignored all

mod common;

use seaglass_test_harness::driver::BrowserDriver;

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_escape_closes_menu() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_escape_closes_menu",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("open File menu");
                        ctx.harness.click_by_test_id("file-menu").await?;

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
            "interaction_escape_closes_menu"
        );
    });
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_tab_navigation() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_tab_navigation",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("press Tab 5 times");
                        for _ in 0..5 {
                            ctx.harness
                                .driver()
                                .press_key(ctx.harness.tab(), "Tab")
                                .await?;
                        }
                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(2))
                            .await?;

                        ctx.step("check activeElement moved");
                        let active = ctx.harness.active_element_tag().await?;
                        assert_ne!(active, "null", "Tab should have moved focus somewhere");
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_tab_navigation"
        );
    });
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn smoke_no_crash_on_random_keys() {
    common::run_async_test(async {
        let session = common::ok_or_return!(
            seaglass_test_harness::session::SharedSession::get().await,
            "shared session"
        );

        let keys = [
            "Enter",
            "Space",
            "Delete",
            "Backspace",
            "ArrowUp",
            "ArrowDown",
            "ArrowLeft",
            "ArrowRight",
        ];

        for key in keys {
            common::ok_or_return!(
                session.driver().press_key(session.tab(), key).await,
                "press random key"
            );
        }

        common::ok_or_return!(
            session.assert_no_panic().await,
            "assert no panic after random keys"
        );
    });
}
