#[test]
#[ignore = "requires OMP Eval browser rail"]
fn visual_connected_pipeline() {
    common::run_async_test(async {
        let entries = vec![
            (
                BROWSER_PROJECT_AUTOSAVE_ENABLED_KEY.to_owned(),
                TRUE_JSON.to_owned(),
            ),
            (
                LEGACY_STORAGE_KEY.to_owned(),
                CONNECTED_PIPELINE_JSON.to_owned(),
            ),
        ];
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "visual_connected_pipeline",
                seaglass_test_harness::browser_test::TestIsolationMode::SeededStorage { entries },
                |ctx| {
                    Box::pin(async move {
                        ctx.step("load two connected flow nodes");
                        wait_for_seeded_connected_flow(&ctx.harness).await?;
                        ctx.harness.wait_for_no_panic(VISUAL_EDGE_WAIT).await?;

                        ctx.step("prepare and capture");
                        ctx.harness.prepare_visual_capture().await?;
                        ctx.harness
                            .assert_visual_match_with_threshold(
                                "visual_connected_pipeline",
                                CONNECTED_PIPELINE_PIXEL_THRESHOLD,
                            )
                            .await?;

                        Ok(())
                    })
                },
            )
            .await,
            "visual_connected_pipeline"
        );
    });
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn visual_sql_editor_open() {
    common::run_async_test(async {
        let entries = vec![
            (
                BROWSER_PROJECT_AUTOSAVE_ENABLED_KEY.to_owned(),
                TRUE_JSON.to_owned(),
            ),
            (LEGACY_STORAGE_KEY.to_owned(), SQL_PIPELINE_JSON.to_owned()),
        ];
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "visual_sql_editor_open",
                seaglass_test_harness::browser_test::TestIsolationMode::SeededStorage { entries },
                |ctx| {
                    Box::pin(async move {
                        ctx.step("open SQL query editor");
                        open_sql_editor(&ctx.harness).await?;
                        ctx.harness.wait_for_no_panic(VISUAL_EDITOR_WAIT).await?;

                        ctx.step("prepare and capture");
                        ctx.harness.prepare_visual_capture().await?;
                        ctx.harness
                            .assert_visual_match("visual_sql_editor_open")
                            .await?;

                        Ok(())
                    })
                },
            )
            .await,
            "visual_sql_editor_open"
        );
    });
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn visual_columns_tab() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "visual_columns_tab",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshStorage,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("switch to columns view");
                        ctx.harness.click_by_test_id("columns-tab").await?;
                        ctx.harness
                            .wait_for_test_id(
                                "column-management-tab",
                                std::time::Duration::from_secs(5),
                            )
                            .await?;
                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(5))
                            .await?;

                        ctx.step("prepare and capture");
                        ctx.harness.prepare_visual_capture().await?;
                        ctx.harness.assert_visual_match("columns_tab").await?;

                        Ok(())
                    })
                },
            )
            .await,
            "visual_columns_tab"
        );
    });
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn visual_validation_panel() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "visual_validation_panel",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshStorage,
                |ctx| {
                    Box::pin(async move {
                        ctx.harness
                            .wait_for_text("50 rows", std::time::Duration::from_secs(5))
                            .await?;
                        ctx.step("apply sample validation rules");
                        ctx.harness
                            .click_by_test_id("validation-apply-button")
                            .await?;
                        ctx.harness
                            .wait_for_text_in_test_id(
                                "validation-panel",
                                "Warnings (15)",
                                std::time::Duration::from_secs(10),
                            )
                            .await?;

                        ctx.step("prepare and capture");
                        ctx.harness.prepare_visual_capture().await?;
                        ctx.harness
                            .assert_visual_region("validation_panel", "validation-panel")
                            .await?;

                        Ok(())
                    })
                },
            )
            .await,
            "visual_validation_panel"
        );
    });
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn visual_data_table_region() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "visual_data_table_region",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshStorage,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("wait for data table");
                        ctx.harness
                            .wait_for_test_id(
                                DATA_TABLE_REGION_TEST_ID,
                                std::time::Duration::from_secs(5),
                            )
                            .await?;
                        ctx.harness.wait_for_no_panic(VISUAL_NODE_WAIT).await?;

                        ctx.step("prepare and capture region");
                        ctx.harness.prepare_visual_capture().await?;
                        ctx.harness
                            .assert_visual_region("region_data_table", DATA_TABLE_REGION_TEST_ID)
                            .await?;

                        Ok(())
                    })
                },
            )
            .await,
            "visual_data_table_region"
        );
    });
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn visual_status_bar_region() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "visual_status_bar_region",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshStorage,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("wait for status bar");
                        ctx.harness
                            .wait_for_test_id(
                                STATUS_BAR_REGION_TEST_ID,
                                std::time::Duration::from_secs(5),
                            )
                            .await?;
                        ctx.harness.wait_for_no_panic(VISUAL_NODE_WAIT).await?;

                        ctx.step("prepare and capture region");
                        ctx.harness.prepare_visual_capture().await?;
                        ctx.harness
                            .assert_visual_region("region_status_bar", STATUS_BAR_REGION_TEST_ID)
                            .await?;

                        Ok(())
                    })
                },
            )
            .await,
            "visual_status_bar_region"
        );
    });
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn visual_transformation_controls_region() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "visual_transformation_controls_region",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshStorage,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("wait for transformation controls");
                        ctx.harness
                            .wait_for_test_id(
                                TRANSFORMATION_CONTROLS_REGION_TEST_ID,
                                std::time::Duration::from_secs(5),
                            )
                            .await?;
                        ctx.harness.wait_for_no_panic(VISUAL_NODE_WAIT).await?;

                        ctx.step("prepare and capture region");
                        ctx.harness.prepare_visual_capture().await?;
                        ctx.harness
                            .assert_visual_region(
                                "region_transformation_controls",
                                TRANSFORMATION_CONTROLS_REGION_TEST_ID,
                            )
                            .await?;

                        Ok(())
                    })
                },
            )
            .await,
            "visual_transformation_controls_region"
        );
    });
}
