#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! File import interaction coverage — successful CSV import and rejected unsupported import.
//!
//! Run with: cargo nextest run -p seaglass-test-harness -E 'test(interaction_file_)' --run-ignored all

mod common;

const VALID_CSV_FILENAME: &str = "interaction_customers.csv";
const VALID_CSV_MIME: &str = "text/csv";
const VALID_CSV_CONTENT: &str = "customer,value\nAlpha,7\nBeta,9\n";
const VALID_IMPORTED_CELL: &str = "Alpha";
const UNSUPPORTED_FILENAME: &str = "interaction_workbook.xlsx";
const UNSUPPORTED_MIME: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
const UNSUPPORTED_CONTENT: &str = "not a workbook";
const UNSUPPORTED_ERROR_TEXT: &str = "unsupported format";

async fn reset_to_empty_pipeline(
    harness: &seaglass_test_harness::harness::WebTestHarness<
        seaglass_test_harness::drivers::omp::OmpDriver,
    >,
) -> Result<(), seaglass_test_harness::harness::HarnessError> {
    seaglass_test_harness::test_setup::run_command_palette_command(
        harness,
        seaglass_test_harness::test_setup::CommandPaletteCommand {
            query: "New Pipeline",
            item_test_id: "command-palette-item-new_pipeline",
        },
    )
    .await
}

async fn add_pipeline_node(
    harness: &seaglass_test_harness::harness::WebTestHarness<
        seaglass_test_harness::drivers::omp::OmpDriver,
    >,
) -> Result<(), seaglass_test_harness::harness::HarnessError> {
    seaglass_test_harness::test_setup::click_menu_item(
        harness,
        seaglass_test_harness::test_setup::MenuItemTarget {
            menu_test_id: "pipeline-menu",
            item_test_id: "pipeline-add-node-button",
        },
    )
    .await?;
    harness.wait_for_test_id("node-card-0", seaglass_test_harness::wait_profiles::FLOW_NODE_CREATE).await?;
    harness.click_by_test_id("node-card-0").await?;
    harness
        .wait_for_test_id(
            "file-picker-input",
            seaglass_test_harness::wait_profiles::FILE_PICKER,
        )
        .await
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_file_import() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_file_import",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshStorage,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("create empty node with file picker");
                        reset_to_empty_pipeline(&ctx.harness).await?;
                        add_pipeline_node(&ctx.harness).await?;

                        ctx.step("upload csv through file picker");
                        seaglass_test_harness::test_setup::upload_text_file_to_input(
                            &ctx.harness,
                            seaglass_test_harness::test_setup::TextFileUpload {
                                input_test_id: "file-picker-input",
                                file_name: VALID_CSV_FILENAME,
                                mime_type: VALID_CSV_MIME,
                                contents: VALID_CSV_CONTENT,
                            },
                        )
                        .await?;

                        ctx.harness
                            .wait_for_app_idle(seaglass_test_harness::wait_profiles::FILE_IMPORT)
                            .await?;
                        ctx.harness
                            .wait_for_text(
                                VALID_CSV_FILENAME,
                                seaglass_test_harness::wait_profiles::FILE_IMPORT,
                            )
                            .await?;
                        ctx.step("apply imported file to selected node");
                        ctx.harness.click_by_test_id("apply-button").await?;
                        ctx.harness
                            .wait_for_app_idle(seaglass_test_harness::wait_profiles::APP_IDLE)
                            .await?;
                        ctx.harness
                            .wait_for_text(
                                VALID_IMPORTED_CELL,
                                seaglass_test_harness::wait_profiles::FILE_IMPORT,
                            )
                            .await?;
                        ctx.harness
                            .wait_for_no_panic(seaglass_test_harness::wait_profiles::SHORT_NEGATIVE)
                            .await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_file_import"
        );
    });
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_file_import_rejects_unsupported_workbook() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_file_import_rejects_unsupported_workbook",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshStorage,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("wait for existing file picker");
                        ctx.harness
                            .wait_for_test_id(
                                "file-picker-input",
                                seaglass_test_harness::wait_profiles::FILE_PICKER,
                            )
                            .await?;

                        ctx.step("upload unsupported workbook content");
                        seaglass_test_harness::test_setup::upload_text_file_to_input(
                            &ctx.harness,
                            seaglass_test_harness::test_setup::TextFileUpload {
                                input_test_id: "file-picker-input",
                                file_name: UNSUPPORTED_FILENAME,
                                mime_type: UNSUPPORTED_MIME,
                                contents: UNSUPPORTED_CONTENT,
                            },
                        )
                        .await?;

                        ctx.harness
                            .wait_for_text(
                                UNSUPPORTED_ERROR_TEXT,
                                seaglass_test_harness::wait_profiles::FILE_IMPORT,
                            )
                            .await?;
                        ctx.harness
                            .wait_for_no_panic(seaglass_test_harness::wait_profiles::SHORT_NEGATIVE)
                            .await?;
                        Ok(())
                    })
                },
            )
            .await,
            "interaction_file_import_rejects_unsupported_workbook"
        );
    });
}
