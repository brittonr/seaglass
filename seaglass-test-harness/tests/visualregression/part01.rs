use seaglass_test_harness::driver::BrowserDriver;

const VISUAL_NODE_WAIT: std::time::Duration = std::time::Duration::from_secs(5);
const VISUAL_EDGE_WAIT: std::time::Duration = std::time::Duration::from_secs(5);
const VISUAL_EDITOR_WAIT: std::time::Duration = std::time::Duration::from_secs(10);
const CONNECTED_PIPELINE_PIXEL_THRESHOLD: u32 = 35_000;
const FLOW_NODE_SELECTOR: &str = "[data-testid^=\"flow-node-\"]";
const FLOW_EDGE_SELECTOR: &str = "[data-testid^=\"flow-edge-\"]";
const LEGACY_STORAGE_KEY: &str = "global_radio_data";
const BROWSER_PROJECT_AUTOSAVE_ENABLED_KEY: &str = "seaglass_project_autosave_enabled";
const TRUE_JSON: &str = "true";
const SQL_PIPELINE_NODE_NAME: &str = "SQL Visual";
const SQL_QUERY_EDITOR_TEST_ID: &str = "sql-query-editor";
const DATA_TABLE_REGION_TEST_ID: &str = "data-table";
const STATUS_BAR_REGION_TEST_ID: &str = "status-bar";
const TRANSFORMATION_CONTROLS_REGION_TEST_ID: &str = "transformation-controls";
const CONNECTED_PIPELINE_JSON: &str = r#"{
  "version": "0.1",
  "metadata": {},
  "io": {},
  "execution": {},
  "validation": {},
  "pipeline": [
    {
      "id": "visual-source-node",
      "name": "Visual Source",
      "input_source": "original",
      "transformations": []
    },
    {
      "id": "visual-target-node",
      "name": "Visual Target",
      "input_source": "visual-source-node",
      "transformations": []
    }
  ]
}"#;
const SQL_PIPELINE_JSON: &str = r#"{
  "version": "0.1",
  "metadata": {
    "description": "Visual SQL editor fixture",
    "created_at": "2026-04-29T00:00:00Z",
    "author": "seaglass-test-harness"
  },
  "io": {
    "input_files": [],
    "input_format": "csv",
    "output_format": "csv",
    "delimiter": ","
  },
  "execution": {},
  "validation": {},
  "pipeline": [
    {
      "id": "sql-visual-node",
      "name": "SQL Visual",
      "input_source": "original",
      "transformations": [
        {
          "type": "SqlQuery",
          "column": "",
          "description": "Open SQL editor for visual coverage",
          "enabled": true,
          "params": {
            "query": "SELECT * FROM input",
            "table_name": "input"
          },
          "index": 0
        }
      ]
    }
  ]
}"#;
const EMPTY_NODE_COUNT: u32 = 0;
const TWO_NODE_COUNT: u32 = 2;
const ONE_EDGE_COUNT: u32 = 1;

async fn reset_to_empty_flow(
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
    .await?;
    seaglass_test_harness::test_setup::switch_to_flow_view(harness).await?;
    seaglass_test_harness::test_setup::wait_for_selector_count_at_most(
        harness,
        FLOW_NODE_SELECTOR,
        EMPTY_NODE_COUNT,
        VISUAL_NODE_WAIT,
    )
    .await
}

async fn clear_visual_hover_state(
    harness: &seaglass_test_harness::harness::WebTestHarness<
        seaglass_test_harness::drivers::omp::OmpDriver,
    >,
) -> Result<(), seaglass_test_harness::harness::HarnessError> {
    harness.driver().mouse_move(harness.tab(), 1, 1).await?;
    harness.wait_for_idle(VISUAL_EDGE_WAIT).await.unwrap_or(());
    Ok(())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "the setup helper propagates exact node and edge count failures before the caller asserts the visual oracle"
    )
)]
async fn wait_for_seeded_connected_flow(
    harness: &seaglass_test_harness::harness::WebTestHarness<
        seaglass_test_harness::drivers::omp::OmpDriver,
    >,
) -> Result<(), seaglass_test_harness::harness::HarnessError> {
    seaglass_test_harness::test_setup::switch_to_flow_view(harness).await?;
    seaglass_test_harness::test_setup::wait_for_selector_count_at_least(
        harness,
        FLOW_NODE_SELECTOR,
        TWO_NODE_COUNT,
        VISUAL_NODE_WAIT,
    )
    .await?;
    seaglass_test_harness::test_setup::wait_for_selector_count_at_most(
        harness,
        FLOW_NODE_SELECTOR,
        TWO_NODE_COUNT,
        VISUAL_NODE_WAIT,
    )
    .await?;
    seaglass_test_harness::test_setup::wait_for_selector_count_at_least(
        harness,
        FLOW_EDGE_SELECTOR,
        ONE_EDGE_COUNT,
        VISUAL_EDGE_WAIT,
    )
    .await?;
    seaglass_test_harness::test_setup::wait_for_selector_count_at_most(
        harness,
        FLOW_EDGE_SELECTOR,
        ONE_EDGE_COUNT,
        VISUAL_EDGE_WAIT,
    )
    .await?;
    clear_visual_hover_state(harness).await
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "the visual setup helper propagates structured browser errors while its callers assert the resulting editor capture"
    )
)]
async fn open_sql_editor(
    harness: &seaglass_test_harness::harness::WebTestHarness<
        seaglass_test_harness::drivers::omp::OmpDriver,
    >,
) -> Result<(), seaglass_test_harness::harness::HarnessError> {
    harness
        .wait_for_text(SQL_PIPELINE_NODE_NAME, VISUAL_EDITOR_WAIT)
        .await?;
    harness
        .wait_for_test_id("node-card-0", VISUAL_NODE_WAIT)
        .await?;
    harness.click_by_test_id("node-card-0").await?;
    harness
        .wait_for_test_id(SQL_QUERY_EDITOR_TEST_ID, VISUAL_EDITOR_WAIT)
        .await
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn visual_pipeline_editor() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "visual_pipeline_editor",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshStorage,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("wait for data");
                        ctx.harness
                            .wait_for_text("customer_id", std::time::Duration::from_secs(5))
                            .await?;
                        ctx.step("prepare and capture");
                        ctx.harness.prepare_visual_capture().await?;
                        ctx.harness.assert_visual_match("pipeline_editor").await?;

                        Ok(())
                    })
                },
            )
            .await,
            "visual_pipeline_editor"
        );
    });
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn visual_flow_view() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "visual_flow_view",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshStorage,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("switch to flow view");
                        ctx.harness.click_by_test_id("flow-view-tab").await?;
                        ctx.harness
                            .wait_for_no_panic(std::time::Duration::from_secs(5))
                            .await?;

                        ctx.step("prepare and capture");
                        ctx.harness.prepare_visual_capture().await?;
                        ctx.harness.assert_visual_match("flow_view").await?;

                        Ok(())
                    })
                }
            )
            .await,
            "visual_flow_view"
        );
    });
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn visual_empty_pipeline() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "visual_empty_pipeline",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshStorage,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("switch to empty flow view");
                        reset_to_empty_flow(&ctx.harness).await?;
                        ctx.harness.wait_for_no_panic(VISUAL_NODE_WAIT).await?;

                        ctx.step("prepare and capture");
                        ctx.harness.prepare_visual_capture().await?;
                        ctx.harness
                            .assert_visual_match("visual_empty_pipeline")
                            .await?;

                        Ok(())
                    })
                },
            )
            .await,
            "visual_empty_pipeline"
        );
    });
}
