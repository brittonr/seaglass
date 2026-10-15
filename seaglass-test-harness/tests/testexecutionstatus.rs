#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! E2E tests for pipeline execution status feedback.
//!
//! Run with:
//!   cargo nextest run -p seaglass-test-harness -E 'test(interaction_execution)' --run-ignored all

mod common;

/// Run the pipeline and verify the execution status bar appears with a
/// success message after importing caller-owned test data.
#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_execution_status_shows_success() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_execution_status_shows_success",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        common::import_workflow_data(&ctx.harness).await?;
                        ctx.step("switch to Flow View");
                        ctx.harness.click_by_test_id("flow-view-tab").await?;
                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(3))
                            .await?;

                        ctx.step("click Run Pipeline");
                        ctx.harness.click_by_test_id("flow-run-pipeline").await?;
                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(5))
                            .await?;

                        ctx.step("verify status text");
                        let status_text =
                            ctx.harness.text_by_test_id("execution-status-text").await?;
                        assert!(
                            status_text.contains("Complete in"),
                            "Status should contain 'Complete in', got: {status_text}"
                        );
                        assert!(
                            status_text.contains("rows"),
                            "Status should contain 'rows', got: {status_text}"
                        );
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_execution_status_shows_success"
        );
    });
}
