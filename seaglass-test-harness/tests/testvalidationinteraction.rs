#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Validation panel interactions — warning-mode results on load and after applying.
//!
//! Run with: cargo nextest run -p seaglass-test-harness -E 'test(interaction_validation)' --run-ignored all

mod common;

// ── Validation panel visible with content on load ───────────────

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_validation_panel_visible_on_load() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_validation_panel_visible_on_load",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("wait for data");
                        ctx.harness
                            .wait_for_text("50 rows", std::time::Duration::from_secs(5))
                            .await?;

                        ctx.step("check validation panel visible");
                        let is_panel_visible = ctx
                            .harness
                            .is_visible("validation-panel")
                            .await
                            .unwrap_or(false);
                        assert!(is_panel_visible, "validation-panel should be visible");

                        ctx.step("check warning-mode findings");
                        let warnings = ctx
                            .harness
                            .scoped_text("[data-testid='validation-panel'] .validation-warning-section")
                            .await?;
                        assert!(
                            warnings.contains("Age must be between 0 and 120"),
                            "sample row violation must be visible as a warning: {warnings}"
                        );
                        assert!(
                            warnings.contains("fewer than 15 employees"),
                            "sample aggregate violation must be visible as a warning: {warnings}"
                        );

                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(2))
                            .await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_validation_panel_visible_on_load"
        );
    });
}

// ── Validation panel persists after apply ────────────────────────

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_validation_panel_after_apply() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_validation_panel_after_apply",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("wait for data");
                        ctx.harness
                            .wait_for_text("50 rows", std::time::Duration::from_secs(5))
                            .await?;

                        ctx.step("capture warnings before apply");
                        let before = ctx
                            .harness
                            .scoped_text("[data-testid='validation-panel'] .validation-warning-section")
                            .await?;
                        assert!(before.contains("Age must be between 0 and 120"));

                        ctx.step("click Apply");
                        ctx.harness.click_by_test_id("apply-button").await?;
                        ctx.harness
                            .wait_for_idle(std::time::Duration::from_secs(5))
                            .await
                            .unwrap_or(());

                        ctx.step("verify panel still visible");
                        let is_panel_visible = ctx
                            .harness
                            .is_visible("validation-panel")
                            .await
                            .unwrap_or(false);
                        assert!(
                            is_panel_visible,
                            "validation-panel should remain visible after apply"
                        );

                        ctx.step("verify warnings survive reapplying");
                        let after = ctx
                            .harness
                            .scoped_text("[data-testid='validation-panel'] .validation-warning-section")
                            .await?;
                        assert_eq!(after, before, "reapplying unchanged data must not lose or duplicate warnings");

                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(2))
                            .await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_validation_panel_after_apply"
        );
    });
}
