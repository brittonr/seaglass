#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Red-team browser tests for the web shell (2026-08-21 wave 7).
//!
//! Targets the wasm data-import path, seeded-storage corruption recovery,
//! and HTML/script-injection strings — the browser-side analogues of the
//! native findings (deep JSON = RT-2, formula cells = RT-3).
//!
//! Run with: cargo nextest run -p seaglass-test-harness -E 'test(redteam_web)' --run-ignored all

mod common;

use seaglass_test_harness::driver::BrowserDriver;

const HOSTILE_CSV_FILENAME: &str = "redteam_formula.csv";
const HOSTILE_CSV_MIME: &str = "text/csv";
const HOSTILE_CSV_CONTENT: &str = "name,value\n=HYPERLINK(\"http://evil.example\"),1\n+SUM(A1:A1000000),2\n-1+2,3\n@SUM(B1:B2),4\n\"quoted, with, commas\",5\n\"\\t=SUM(1,2)\",6\n";
const IMPORTED_CELL_TEXT: &str = "quoted, with, commas";
const DEEP_JSON_FILENAME: &str = "redteam_deep.json";
const DEEP_JSON_MIME: &str = "application/json";
const XSS_NODE_NAME: &str = "<img src=x onerror=\"window.__rtXss=1\">";
const CORRUPT_LEGACY_KEY: &str = "global_radio_data";
const CORRUPT_LEGACY_VALUE: &str = "garbage{{{not json";

fn deep_json(depth: u32) -> String {
    // Array-of-objects accepted shape with nested objects at `depth`.
    let mut out = String::from("[{\"nested\": ");
    for _ in 0..depth {
        out.push_str("{\"nested\": ");
    }
    out.push('1');
    for _ in 0..depth {
        out.push('}');
    }
    out.push_str("}]\n");
    out
}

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

async fn add_pipeline_node_with_picker(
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
        .map(|_| ())
}

/// W1: a CSV full of spreadsheet-formula leaders, quoted commas, and
/// tab-prefixed cells imports and renders without panicking the wasm shell.
#[test]
#[ignore = "requires OMP Eval browser rail"]
fn redteam_web_csv_formula_cells_import_without_panic() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "redteam_web_csv_formula_cells_import_without_panic",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshStorage,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("reset and add node with file picker");
                        reset_to_empty_pipeline(&ctx.harness).await?;
                        add_pipeline_node_with_picker(&ctx.harness).await?;

                        ctx.step("upload hostile formula CSV");
                        seaglass_test_harness::test_setup::upload_text_file_to_input(
                            &ctx.harness,
                            seaglass_test_harness::test_setup::TextFileUpload {
                                input_test_id: "file-picker-input",
                                file_name: HOSTILE_CSV_FILENAME,
                                mime_type: HOSTILE_CSV_MIME,
                                contents: HOSTILE_CSV_CONTENT,
                            },
                        )
                        .await?;
                        ctx.harness
                            .wait_for_app_idle(seaglass_test_harness::wait_profiles::FILE_IMPORT)
                            .await?;
                        ctx.harness
                            .wait_for_no_panic(seaglass_test_harness::wait_profiles::FILE_IMPORT)
                            .await?;

                        ctx.step("apply hostile CSV and assert a quoted cell renders");
                        ctx.harness.click_by_test_id("apply-button").await?;
                        ctx.harness
                            .wait_for_app_idle(seaglass_test_harness::wait_profiles::APP_IDLE)
                            .await?;
                        ctx.harness
                            .wait_for_text(
                                IMPORTED_CELL_TEXT,
                                seaglass_test_harness::wait_profiles::FILE_IMPORT,
                            )
                            .await?;
                        ctx.harness
                            .wait_for_no_panic(seaglass_test_harness::wait_profiles::SHORT_NEGATIVE)
                            .await
                    })
                },
            )
            .await,
            "redteam_web_csv_formula_cells_import_without_panic"
        );
    });
}

/// W2: deeply nested JSON (the native RT-2 crash class) imported through the
/// browser data path must not panic the wasm shell; a clean rejection or a
/// completed import are both acceptable.
#[test]
#[ignore = "requires OMP Eval browser rail"]
fn redteam_web_deep_json_import_does_not_panic() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "redteam_web_deep_json_import_does_not_panic",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshStorage,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("reset and add node with file picker");
                        reset_to_empty_pipeline(&ctx.harness).await?;
                        add_pipeline_node_with_picker(&ctx.harness).await?;

                        ctx.step("upload deeply nested JSON");
                        seaglass_test_harness::test_setup::upload_text_file_to_input(
                            &ctx.harness,
                            seaglass_test_harness::test_setup::TextFileUpload {
                                input_test_id: "file-picker-input",
                                file_name: DEEP_JSON_FILENAME,
                                mime_type: DEEP_JSON_MIME,
                                contents: &deep_json(5_000),
                            },
                        )
                        .await?;
                        ctx.harness
                            .wait_for_app_idle(seaglass_test_harness::wait_profiles::FILE_IMPORT)
                            .await?;
                        ctx.harness
                            .wait_for_no_panic(seaglass_test_harness::wait_profiles::FILE_IMPORT)
                            .await
                    })
                },
            )
            .await,
            "redteam_web_deep_json_import_does_not_panic"
        );
    });
}

/// W3: a corrupted legacy pipeline value in localStorage must not panic the
/// app at boot; the user can still start a New Pipeline.
#[test]
#[ignore = "requires OMP Eval browser rail"]
fn redteam_web_corrupt_storage_recovers_without_panic() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "redteam_web_corrupt_storage_recovers_without_panic",
                seaglass_test_harness::browser_test::TestIsolationMode::SeededStorage {
                    entries: vec![(
                        CORRUPT_LEGACY_KEY.to_string(),
                        CORRUPT_LEGACY_VALUE.to_string(),
                    )],
                },
                |ctx| {
                    Box::pin(async move {
                        ctx.step("app boots with corrupt seed and stays alive");
                        ctx.harness
                            .wait_for_no_panic(seaglass_test_harness::wait_profiles::FILE_IMPORT)
                            .await?;

                        ctx.step("a New Pipeline command still works");
                        reset_to_empty_pipeline(&ctx.harness).await?;
                        ctx.harness
                            .wait_for_no_panic(seaglass_test_harness::wait_profiles::SHORT_NEGATIVE)
                            .await
                    })
                },
            )
            .await,
            "redteam_web_corrupt_storage_recovers_without_panic"
        );
    });
}

/// W4: an HTML/img-injection node name imported through storage must render
/// as text; the onerror handler must not fire.
#[test]
#[ignore = "requires OMP Eval browser rail"]
fn redteam_web_xss_node_name_renders_as_text() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "redteam_web_xss_node_name_renders_as_text",
                seaglass_test_harness::browser_test::TestIsolationMode::SeededStorage {
                    entries: vec![(CORRUPT_LEGACY_KEY.to_string(), xss_pipeline_json())],
                },
                |ctx| {
                    Box::pin(async move {
                        ctx.step("app boots with an HTML-injection node name");
                        ctx.harness
                            .wait_for_no_panic(seaglass_test_harness::wait_profiles::FILE_IMPORT)
                            .await?;

                        ctx.step("assert no script handler fired");
                        let fired = ctx
                            .harness
                            .driver()
                            .exec_js(ctx.harness.tab(), "window.__rtXss ? 1 : 0")
                            .await
                            .map(|value| value.contains('1'))
                            .unwrap_or(false);
                        if fired {
                            common::fail_test(
                                "XSS onerror handler fired; node name was parsed as markup",
                            );
                        }
                        Ok(())
                    })
                },
            )
            .await,
            "redteam_web_xss_node_name_renders_as_text"
        );
    });
}

fn xss_pipeline_json() -> String {
    format!(
        r#"{{
  "version": "0.1",
  "metadata": {{}},
  "io": {{}},
  "execution": {{}},
  "validation": {{}},
  "pipeline": [
    {{
      "id": "xss-node",
      "name": "{name}",
      "input_source": "original",
      "transformations": []
    }}
  ]
}}"#,
        name = XSS_NODE_NAME
    )
}

/// W5: a valid pipeline JSON imported through File→Open Pipeline renders a
/// flow node with the authored name and does not panic.
#[test]
#[ignore = "requires OMP Eval browser rail"]
fn redteam_web_open_pipeline_json_import_renders_node() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "redteam_web_open_pipeline_json_import_renders_node",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshStorage,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("open File menu and reach the pipeline import input");
                        ctx.harness.click_by_test_id("file-menu").await?;
                        ctx.harness
                            .wait_for_test_id(
                                "open-pipeline-input",
                                std::time::Duration::from_secs(3),
                            )
                            .await?;

                        ctx.step("upload a valid pipeline JSON with a distinctive node");
                        seaglass_test_harness::test_setup::upload_text_file_to_input(
                            &ctx.harness,
                            seaglass_test_harness::test_setup::TextFileUpload {
                                input_test_id: "open-pipeline-input",
                                file_name: "rt_pipeline.json",
                                mime_type: "application/json",
                                contents: &valid_pipeline_json(),
                            },
                        )
                        .await?;
                        ctx.harness
                            .wait_for_app_idle(seaglass_test_harness::wait_profiles::FILE_IMPORT)
                            .await?;

                        ctx.step("assert the imported node name is rendered");
                        ctx.harness
                            .wait_for_text(
                                IMPORTED_NODE_NAME,
                                seaglass_test_harness::wait_profiles::FILE_IMPORT,
                            )
                            .await?;
                        ctx.harness
                            .wait_for_no_panic(seaglass_test_harness::wait_profiles::SHORT_NEGATIVE)
                            .await
                    })
                },
            )
            .await,
            "redteam_web_open_pipeline_json_import_renders_node"
        );
    });
}

/// W6: a deeply nested Nickel pipeline imported in the browser must not trap
/// the wasm stack (native analogue: RT-1 SIGSEGV at 500-deep).
#[test]
#[ignore = "requires OMP Eval browser rail"]
fn redteam_web_deep_ncl_import_no_panic() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "redteam_web_deep_ncl_import_no_panic",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshStorage,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("open File menu and reach the pipeline import input");
                        ctx.harness.click_by_test_id("file-menu").await?;
                        ctx.harness
                            .wait_for_test_id(
                                "open-pipeline-input",
                                std::time::Duration::from_secs(3),
                            )
                            .await?;

                        ctx.step("upload a 500-deep Nickel pipeline");
                        seaglass_test_harness::test_setup::upload_text_file_to_input(
                            &ctx.harness,
                            seaglass_test_harness::test_setup::TextFileUpload {
                                input_test_id: "open-pipeline-input",
                                file_name: "rt_deep.ncl",
                                mime_type: "text/plain",
                                contents: &deep_ncl(),
                            },
                        )
                        .await?;
                        ctx.harness
                            .wait_for_app_idle(seaglass_test_harness::wait_profiles::FILE_IMPORT)
                            .await?;
                        ctx.harness
                            .wait_for_no_panic(seaglass_test_harness::wait_profiles::FILE_IMPORT)
                            .await
                    })
                },
            )
            .await,
            "redteam_web_deep_ncl_import_no_panic"
        );
    });
}

/// W7: an HTML-injection cell imported into the data table must render as
/// text; the onerror handler must not fire.
#[test]
#[ignore = "requires OMP Eval browser rail"]
fn redteam_web_data_table_html_cell_no_xss() {
    common::run_async_test(async {
        common::ok_or_return!(
            seaglass_test_harness::browser_test::run_browser_test(
                "redteam_web_data_table_html_cell_no_xss",
                seaglass_test_harness::browser_test::TestIsolationMode::FreshStorage,
                |ctx| {
                    Box::pin(async move {
                        ctx.step("reset and add node with file picker");
                        reset_to_empty_pipeline(&ctx.harness).await?;
                        add_pipeline_node_with_picker(&ctx.harness).await?;

                        ctx.step("upload CSV whose cell is an HTML injection payload");
                        seaglass_test_harness::test_setup::upload_text_file_to_input(
                            &ctx.harness,
                            seaglass_test_harness::test_setup::TextFileUpload {
                                input_test_id: "file-picker-input",
                                file_name: "rt_html.csv",
                                mime_type: "text/csv",
                                contents: "name,value\n\"<img src=x onerror=\"\"window.__rtDataXss=1\"\">\",9\n",
                            },
                        )
                        .await?;
                        ctx.harness
                            .wait_for_app_idle(seaglass_test_harness::wait_profiles::FILE_IMPORT)
                            .await?;
                        ctx.harness.click_by_test_id("apply-button").await?;
                        ctx.harness
                            .wait_for_app_idle(seaglass_test_harness::wait_profiles::APP_IDLE)
                            .await?;

                        ctx.step("assert the data-table cell did not execute markup");
                        let fired = ctx
                            .harness
                            .driver()
                            .exec_js(ctx.harness.tab(), "window.__rtDataXss ? 1 : 0")
                            .await
                            .map(|value| value.contains('1'))
                            .unwrap_or(false);
                        if fired {
                            common::fail_test(
                                "data-table cell executed embedded HTML; expected text-only rendering",
                            );
                        }
                        ctx.harness
                            .wait_for_no_panic(seaglass_test_harness::wait_profiles::SHORT_NEGATIVE)
                            .await
                    })
                },
            )
            .await,
            "redteam_web_data_table_html_cell_no_xss"
        );
    });
}

const IMPORTED_NODE_NAME: &str = "rt-imported-node";

fn valid_pipeline_json() -> String {
    format!(
        r#"{{
  "version": "0.1",
  "metadata": {{}},
  "io": {{}},
  "execution": {{}},
  "validation": {{}},
  "pipeline": [
    {{
      "id": "imported-node",
      "name": "{name}",
      "input_source": "original",
      "transformations": []
    }}
  ]
}}"#,
        name = IMPORTED_NODE_NAME
    )
}

fn deep_ncl() -> String {
    // A valid pipeline whose open metadata carries a 500-deep array literal.
    let mut deep = String::from("deep_payload = ");
    for _ in 0..500 {
        deep.push('[');
    }
    deep.push('1');
    for _ in 0..500 {
        deep.push(']');
    }
    deep.push_str(
        ", io = { input_files = [\"a.csv\"], input_format = \"csv\", output_file = \"o.csv\", output_format = \"csv\" }, ",
    );
    deep.push_str("metadata = { description = \"deep\", ");
    deep.push_str(&deep.clone());
    deep.push_str(" }, pipeline = [], version = \"0.1.0\" }");
    deep
}
