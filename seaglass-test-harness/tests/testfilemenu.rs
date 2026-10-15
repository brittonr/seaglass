#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Smoke tests for File menu save/load/export items.
//!
//! Verifies the new menu items are rendered and clickable without crashing.
//!
//! Run with: cargo nextest run -p seaglass-test-harness -E 'test(smoke_file_menu)' --run-ignored all

mod common;

async fn open_file_menu(
    ctx: &seaglass_test_harness::browser_test::BrowserTestContext<
        seaglass_test_harness::drivers::omp::OmpDriver,
    >,
) -> Result<(), seaglass_test_harness::harness::HarnessError> {
    ctx.step("open file menu");
    ctx.harness.click_by_test_id("file-menu").await?;
    ctx.harness
        .wait_for_no_panic(std::time::Duration::from_secs(1))
        .await?;
    Ok(())
}

// ── File menu shows save/export items ───────────────────────────

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn smoke_file_menu_has_save_items() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "smoke_file_menu_has_save_items",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        open_file_menu(ctx).await?;

                        ctx.step("check save/export buttons");
                        ctx.harness
                            .wait_for_test_id(
                                "save-pipeline-button",
                                std::time::Duration::from_secs(3),
                            )
                            .await?;
                        ctx.harness
                            .wait_for_test_id(
                                "export-nickel-button",
                                std::time::Duration::from_secs(2),
                            )
                            .await?;
                        ctx.harness
                            .wait_for_test_id(
                                "export-json-button",
                                std::time::Duration::from_secs(2),
                            )
                            .await?;

                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(1))
                            .await?;
                        Ok(())
                    })
                },
            )
            .await,
            "smoke_file_menu_has_save_items"
        );
    });
}

// ── File menu shows Open Pipeline item ──────────────────────────

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn smoke_file_menu_has_open_pipeline() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "smoke_file_menu_has_open_pipeline",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        open_file_menu(ctx).await?;

                        ctx.step("check Open Pipeline input");
                        ctx.harness
                            .wait_for_test_id(
                                "open-pipeline-input",
                                std::time::Duration::from_secs(3),
                            )
                            .await?;

                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(1))
                            .await?;
                        Ok(())
                    })
                },
            )
            .await,
            "smoke_file_menu_has_open_pipeline"
        );
    });
}
