#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Error state tests.
//!
//! Tests that the app handles edge cases gracefully — empty pipeline
//! apply, and (if possible) error recovery after bad transforms.
//!
//! Run with: cargo nextest run -p seaglass-test-harness -E 'test(interaction_.*error|interaction_empty)' --run-ignored all

mod common;

use std::future::Future;

fn run_async_test<F>(future: F)
where
    F: Future<Output = ()>,
{
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            assert!(false, "tokio runtime build failed: {error}");
            std::process::abort();
        }
    };
    runtime.block_on(future);
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_empty_pipeline_apply() {
    run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_empty_pipeline_apply",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        common::import_workflow_data(&ctx.harness).await?;
                        ctx.step("wait for data");
                        ctx.harness
                            .wait_for_text("3 rows", std::time::Duration::from_secs(5))
                            .await?;

                        ctx.step("click Apply with no transforms");
                        ctx.harness.click_by_test_id("apply-button").await?;

                        ctx.step("verify data intact");
                        ctx.harness
                            .wait_for_text("3 rows", std::time::Duration::from_secs(5))
                            .await?;
                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(3))
                            .await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_empty_pipeline_apply"
        );
    });
}

/// Apply twice in a row without changes — verifies idempotency and that
/// the app doesn't corrupt state on repeated applies.
#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_double_apply_idempotent() {
    run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_double_apply_idempotent",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        common::import_workflow_data(&ctx.harness).await?;
                        ctx.step("wait for data");
                        ctx.harness
                            .wait_for_text("3 rows", std::time::Duration::from_secs(5))
                            .await?;

                        ctx.step("first apply");
                        ctx.harness.click_by_test_id("apply-button").await?;
                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(3))
                            .await?;

                        ctx.step("second apply");
                        ctx.harness.click_by_test_id("apply-button").await?;
                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(3))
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
            "interaction_double_apply_idempotent"
        );
    });
}
