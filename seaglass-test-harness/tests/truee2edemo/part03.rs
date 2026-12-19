#[test]
#[ignore = "requires OMP Eval browser rail"]
fn true_e2e_demo_browser_spine_runs_exports_and_reloads() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "true_e2e_demo_browser_spine_runs_exports_and_reloads",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshStorage,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("load clean true E2E demo fixture");
                        load_true_e2e_demo(&ctx.harness).await?;

                        ctx.step(
                            "run pipeline through Pipeline menu and prove table output updates",
                        );
                        seaglass_test_harness::test_setup::click_menu_item(
                            &ctx.harness,
                            seaglass_test_harness::test_setup::MenuItemTarget {
                                menu_test_id: "pipeline-menu",
                                item_test_id: "pipeline-run-pipeline-button",
                            },
                        )
                        .await?;
                        assert_demo_data_table_contains_processed_rows(&ctx.harness).await?;

                        ctx.step("refresh operator evidence through visible flow control");
                        seaglass_test_harness::test_setup::switch_to_flow_view(&ctx.harness).await?;
                        ctx.harness.click_by_test_id("flow-run-pipeline").await?;
                        assert_execution_status(&ctx.harness).await?;
                        assert_demo_operator_evidence(&ctx.harness).await?;
                        assert_demo_guide(&ctx.harness).await?;
                        assert_demo_data_story(&ctx.harness).await?;
                        assert_demo_evidence_bundle_action(&ctx.harness).await?;

                        ctx.step("export demo pipeline through File menu");
                        export_demo_pipeline(&ctx.harness).await?;

                        ctx.step("capture operator-confidence screenshot");
                        let screenshot = ctx
                            .harness
                            .capture_screenshot(SUCCESS_SCREENSHOT_NAME)
                            .await?;
                        assert!(
                            screenshot.exists(),
                            "success screenshot should be written for operator evidence"
                        );

                        ctx.step("reload and prove demo state remains usable");
                        reload_demo_page(&ctx.harness).await?;
                        ctx.harness.wait_for_no_panic(NO_PANIC_WAIT).await?;
                        Ok(())
                    })
                },
            )
            .await,
            "true_e2e_demo_browser_spine_runs_exports_and_reloads"
        );
    });
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn true_e2e_demo_bad_import_surfaces_visible_error() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "true_e2e_demo_bad_import_surfaces_visible_error",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshStorage,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("open demo file picker from clean state");
                        add_demo_file_picker_node(&ctx.harness).await?;

                        ctx.step("upload unsupported workbook for visible failure");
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
                            .wait_for_text(UNSUPPORTED_ERROR_TEXT, seaglass_test_harness::wait_profiles::FILE_IMPORT)
                            .await?;
                        ctx.harness.wait_for_no_panic(NO_PANIC_WAIT).await?;
                        Ok(())
                    })
                },
            )
            .await,
            "true_e2e_demo_bad_import_surfaces_visible_error"
        );
    });
}
