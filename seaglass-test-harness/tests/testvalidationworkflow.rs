#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Validation workflow tests — warnings remain visible through validation apply.
//!
//! Run with: cargo nextest run -p seaglass-test-harness -E 'test(interaction_validation_)' --run-ignored all

mod common;

async fn wait_for_validation_ready(
    ctx: &seaglass_test_harness::browser_test::BrowserTestContext<
        seaglass_test_harness::drivers::omp::OmpDriver,
    >,
) -> Result<(), seaglass_test_harness::harness::HarnessError> {
    ctx.step("wait for data");
    ctx.harness
        .wait_for_text("50 rows", std::time::Duration::from_secs(5))
        .await?;
    ctx.harness
        .wait_for_test_id("validation-panel", std::time::Duration::from_secs(5))
        .await?;
    Ok(())
}

// ── Validation apply button click ───────────────────────────────

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_validation_apply_button() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_validation_apply_button",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        wait_for_validation_ready(ctx).await?;
                        ctx.harness
                            .wait_for_test_id(
                                "validation-apply-button",
                                std::time::Duration::from_secs(5),
                            )
                            .await?;
                        let before = ctx.harness.scoped_text(
                            "[data-testid='validation-panel'] .validation-warning-section",
                        ).await?;
                        assert!(before.contains("Age must be between 0 and 120"));

                        ctx.step("click validation apply");
                        ctx.harness
                            .click_by_test_id("validation-apply-button")
                            .await?;
                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(3))
                            .await?;

                        ctx.step("verify warning findings remain after validation apply");
                        let after = ctx.harness.scoped_text(
                            "[data-testid='validation-panel'] .validation-warning-section",
                        ).await?;
                        assert_eq!(after, before, "validation apply must preserve warning findings");
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_validation_apply_button"
        );
    });
}

// ── Warning summary reflects visible findings ────────────────────

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_validation_warning_summary_visible() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_validation_warning_summary_visible",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        wait_for_validation_ready(ctx).await?;

                        ctx.step("check warning summary agrees with displayed findings");
                        let count = ctx.harness.element_count(
                            "[data-testid='validation-panel'] .validation-warning-item",
                        ).await?;
                        assert!(count > 0, "sample violations should produce warning findings");
                        let summary = ctx.harness.scoped_text(
                            "[data-testid='validation-panel'] .validation-summary-stats .text-warning",
                        ).await?;
                        assert_eq!(summary.trim(), count.to_string(), "summary must count visible warning findings");
                        let errors = ctx.harness.scoped_text(
                            "[data-testid='validation-panel'] .validation-summary-stats .text-error",
                        ).await?;
                        assert_eq!(errors.trim(), "0", "warning-mode violations must not increment the error total");
                        assert_eq!(
                            ctx.harness.element_count(
                                "[data-testid='validation-panel'] .validation-result-group",
                            ).await?,
                            0,
                            "warning-mode violations must not appear as errors"
                        );

                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(2))
                            .await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_validation_warning_summary_visible"
        );
    });
}
