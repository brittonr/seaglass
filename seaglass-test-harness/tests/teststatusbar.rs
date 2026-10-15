#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Status counts reflect caller-imported data, not a startup dataset.

mod common;

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn smoke_status_row_count() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "smoke_status_row_count",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshStorage,
                |ctx| Box::pin(async move {
                    common::import_workflow_data(&ctx.harness).await?;
                    ctx.harness
                        .wait_for_text_in_test_id(
                            "row-count-display", "3",
                            seaglass_test_harness::wait_profiles::FILE_IMPORT,
                        )
                        .await?;
                    Ok(())
                }),
            )
            .await,
            "row count reflects the three imported rows"
        );
    });
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn smoke_status_col_count() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "smoke_status_col_count",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshStorage,
                |ctx| Box::pin(async move {
                    common::import_workflow_data(&ctx.harness).await?;
                    ctx.harness
                        .wait_for_text_in_test_id(
                            "col-count-display", "3",
                            seaglass_test_harness::wait_profiles::FILE_IMPORT,
                        )
                        .await?;
                    Ok(())
                }),
            )
            .await,
            "column count reflects the three imported columns"
        );
    });
}
