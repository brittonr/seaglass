#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Pipeline persistence E2E tests — save, load roundtrip, and export.
//!
//! Exercises the File→Save/Export download path and the localStorage
//! persistence + load roundtrip through the browser UI.
//!
//! All tests use `run_browser_test` for managed lifecycle — no manual
//! teardown calls, automatic failure artifacts, and explicit storage isolation.

mod common;

const DATA_LOAD_WAIT: std::time::Duration = std::time::Duration::from_secs(5);
const ACTIVE_TRANSFORM_WAIT: std::time::Duration = std::time::Duration::from_secs(5);
const ACTIVE_TRANSFORM_AFTER_ADD_WAIT: std::time::Duration = std::time::Duration::from_secs(3);
const SEEDED_PIPELINE_LOAD_WAIT: std::time::Duration = std::time::Duration::from_secs(30);
const NO_PANIC_WAIT: std::time::Duration = std::time::Duration::from_secs(2);

/// The legacy localStorage key for Pipeline JSON.
const LEGACY_STORAGE_KEY: &str = "global_radio_data";
const BROWSER_PROJECT_AUTOSAVE_ENABLED_KEY: &str = "seaglass_project_autosave_enabled";
const TRUE_JSON: &str = "true";

/// Minimal valid Pipeline JSON with a distinctive node name and one
/// UpperCase transformation. Used to seed localStorage for the load test.
const TEST_PIPELINE_JSON: &str = r#"{
    "version": "0.1",
    "metadata": {},
    "io": {},
    "execution": {},
    "validation": {},
    "pipeline": [
        {
            "id": "persistence-test-node",
            "name": "Persistence Test",
            "input_source": "original",
            "transformations": [
                {
                    "type": "UpperCase",
                    "column": "name",
                    "description": "Uppercase name for persistence test",
                    "enabled": true,
                    "params": null,
                    "output_mode": "replace",
                    "index": 0
                }
            ]
        }
    ]
}"#;

// ── Save pipeline ───────────────────────────────────────────────

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_save_pipeline() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_save_pipeline",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("wait for data");
                        ctx.harness.wait_for_text("50 rows", DATA_LOAD_WAIT).await?;

                        ctx.step("add transformation");
                        seaglass_test_harness::test_setup::select_transformation(
                            &ctx.harness,
                            "UpperCase",
                        )
                        .await?;
                        seaglass_test_harness::test_setup::select_column(&ctx.harness, "name")
                            .await?;
                        seaglass_test_harness::test_setup::click_add_transform(&ctx.harness)
                            .await?;

                        ctx.harness
                            .wait_for_text("Active (1)", ACTIVE_TRANSFORM_AFTER_ADD_WAIT)
                            .await?;

                        ctx.step("save pipeline via File menu");
                        seaglass_test_harness::test_setup::click_menu_item(
                            &ctx.harness,
                            seaglass_test_harness::test_setup::MenuItemTarget {
                                menu_test_id: "file-menu",
                                item_test_id: "save-pipeline-button",
                            },
                        )
                        .await?;

                        ctx.harness.wait_for_no_panic(NO_PANIC_WAIT).await?;

                        Ok(())
                    })
                },
            )
            .await,
            "interaction_save_pipeline"
        );
    });
}

// ── Load pipeline roundtrip ─────────────────────────────────────

// On a `Persistence Test` timeout, check the failure's local-storage.json for a missing
// `global_radio_data` seed or an unexpected default `sg_doc_project_document` (boot autosave race).
#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_load_pipeline_roundtrip() {
    common::run_async_test(async {
        let entries = vec![
            (
                BROWSER_PROJECT_AUTOSAVE_ENABLED_KEY.to_owned(),
                TRUE_JSON.to_owned(),
            ),
            (LEGACY_STORAGE_KEY.to_owned(), TEST_PIPELINE_JSON.to_owned()),
        ];

        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_load_pipeline_roundtrip",
                seaglass_test_harness::browser_test::TestIsolationMode::SeededStorage { entries },
                |ctx| {
                    Box::pin(async move {
                        ctx.step("verify seeded pipeline loaded");
                        ctx.harness
                            .wait_for_text("Persistence Test", SEEDED_PIPELINE_LOAD_WAIT)
                            .await?;

                        ctx.step("select node to see transformations");
                        ctx.harness.click_by_test_id("node-card-0").await?;

                        ctx.harness
                            .wait_for_text("Active (1)", ACTIVE_TRANSFORM_WAIT)
                            .await?;

                        ctx.harness.assert_no_panic().await?;

                        Ok(())
                    })
                },
            )
            .await,
            "interaction_load_pipeline_roundtrip"
        );
    });
}

// ── Export pipeline ─────────────────────────────────────────────

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn interaction_export_pipeline() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "interaction_export_pipeline",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshTab,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("wait for data");
                        ctx.harness.wait_for_text("50 rows", DATA_LOAD_WAIT).await?;

                        ctx.step("export as Nickel");
                        seaglass_test_harness::test_setup::click_menu_item(
                            &ctx.harness,
                            seaglass_test_harness::test_setup::MenuItemTarget {
                                menu_test_id: "file-menu",
                                item_test_id: "export-nickel-button",
                            },
                        )
                        .await?;
                        ctx.harness.wait_for_no_panic(NO_PANIC_WAIT).await?;

                        ctx.step("export as JSON");
                        seaglass_test_harness::test_setup::click_menu_item(
                            &ctx.harness,
                            seaglass_test_harness::test_setup::MenuItemTarget {
                                menu_test_id: "file-menu",
                                item_test_id: "export-json-button",
                            },
                        )
                        .await?;
                        ctx.harness.wait_for_no_panic(NO_PANIC_WAIT).await?;

                        Ok(())
                    })
                },
            )
            .await,
            "interaction_export_pipeline"
        );
    });
}
