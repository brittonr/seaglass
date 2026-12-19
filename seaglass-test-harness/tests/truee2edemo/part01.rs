use seaglass_test_harness::driver::BrowserDriver;













const DEMO_QUERY_PARAM: &str = "seaglass_demo=true";
const DEMO_NORMALIZE_NODE_TEXT: &str = "Normalize customer records";
const DEMO_VALIDATE_NODE_CARD_TEST_ID: &str = "node-card-1";
const DATA_TABLE_TAB_TEST_ID: &str = "main-content-tab";
const DATA_TABLE_TEST_ID: &str = "data-table";
const DATA_TABLE_QUERY_SCRIPT: &str = r#"
(() => {
    const table = document.querySelector('[data-testid="data-table"]');
    if (!table) {
        return JSON.stringify({found: false, rows: []});
    }
    const rows = Array.from(table.querySelectorAll('tbody tr')).map((row) =>
        Array.from(row.querySelectorAll('td')).map((cell) => cell.textContent ?? '')
    );
    return JSON.stringify({found: true, rows});
})()
"#;
const FIRST_DEMO_TABLE_ROW_INDEX: usize = 0;
const NAME_COLUMN_INDEX: usize = 1;
const EXPECTED_DEMO_TABLE_ROWS: &[&[&str]] = &[
    &[
        "1001",
        "ADA LOVELACE",
        "ada@example.com",
        "active",
        "north",
        "prefers email",
    ],
    &[
        "1002",
        "GRACE HOPPER",
        "grace@example.com",
        "active",
        "west",
        "navy account",
    ],
    &[
        "1003",
        "KATHERINE JOHNSON",
        "katherine@example.com",
        "inactive",
        "east",
        "archive candidate",
    ],
];
const DEMO_EVIDENCE_TEST_ID: &str = "demo-operator-evidence";
const DEMO_EVIDENCE_TITLE_TEST_ID: &str = "demo-evidence-title";
const DEMO_EVIDENCE_COMPLETION_TEST_ID: &str = "demo-evidence-completion";
const DEMO_EVIDENCE_ROWS_TEST_ID: &str = "demo-evidence-rows";
const DEMO_EVIDENCE_VALIDATION_TEST_ID: &str = "demo-evidence-validation";
const DEMO_EVIDENCE_OUTPUT_TEST_ID: &str = "demo-evidence-output";
const DEMO_EVIDENCE_EXPORT_TEST_ID: &str = "demo-evidence-export";
const DEMO_EVIDENCE_REPORT_TEST_ID: &str = "demo-evidence-report";
const DEMO_EVIDENCE_BOUNDARY_TEST_ID: &str = "demo-evidence-boundary";
const DEMO_GUIDE_TEST_ID: &str = "demo-guide";
const DEMO_GUIDE_RUN_STEP_TEST_ID: &str = "demo-guide-step-run";
const DEMO_GUIDE_VALIDATION_STEP_TEST_ID: &str = "demo-guide-step-validation";
const DEMO_GUIDE_EXPORT_STEP_TEST_ID: &str = "demo-guide-step-export";
const DEMO_DATA_STORY_TEST_ID: &str = "demo-data-story";
const DEMO_DATA_STORY_STATE_TEST_ID: &str = "demo-data-story-state";
const DEMO_DATA_STORY_HIGHLIGHT_NAME_TEST_ID: &str = "demo-data-story-highlight-name";
const DEMO_DATA_STORY_VALIDATION_TEST_ID: &str = "demo-data-story-validation-callout";
const DEMO_BUNDLE_DOWNLOAD_TEST_ID: &str = "demo-evidence-bundle-download";
const DEMO_BUNDLE_COPY_TEST_ID: &str = "demo-evidence-bundle-copy";
const DEMO_SHARE_URL_TEST_ID: &str = "demo-share-url-copy";
const DEMO_BUNDLE_JSON_ATTR: &str = "data-demo-bundle-json";
const DEMO_BUNDLE_FINGERPRINT_ATTR: &str = "data-demo-bundle-fingerprint";
const DEMO_SHARE_URL_ATTR: &str = "data-demo-share-url";
const EXECUTION_STATUS_TEXT_TEST_ID: &str = "execution-status-text";
const EXECUTION_COMPLETE_TEXT: &str = "Complete";
const EVIDENCE_AVAILABLE_TEXT: &str = "available";
const REPORT_NOT_PRODUCED_TEXT: &str = "not produced in browser";
const LOCAL_FIXTURE_BOUNDARY_TEXT: &str = "Local fixture only";
const DEMO_BUNDLE_FIXTURE_FIELD: &str = "fixture_id";
const DEMO_BUNDLE_MANIFEST_FIELD: &str = "manifest";
const DEMO_BUNDLE_FINGERPRINT_FIELD: &str = "fingerprint";
const DEMO_BUNDLE_RUN_STATE_FIELD: &str = "run_state";
const DEMO_BUNDLE_COMPLETE_STATE: &str = "complete";
const DEMO_NAME_FIELD: &str = "name";
const DEMO_STATUS_FIELD: &str = "status";
const SUCCESS_SCREENSHOT_NAME: &str = "true_e2e_demo_success";
const UNSUPPORTED_FILENAME: &str = "true-e2e-demo-bad-workbook.xlsx";
const UNSUPPORTED_MIME: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
const UNSUPPORTED_CONTENT: &str = "not a workbook";
const UNSUPPORTED_ERROR_TEXT: &str = "unsupported format";
const DATA_LOAD_WAIT: std::time::Duration = std::time::Duration::from_secs(30);
const EXECUTION_WAIT: std::time::Duration = std::time::Duration::from_secs(10);
const RELOAD_WAIT: std::time::Duration = std::time::Duration::from_secs(30);
const NO_PANIC_WAIT: std::time::Duration = std::time::Duration::from_secs(3);

#[derive(Debug, serde::Deserialize)]
struct DataTableSnapshot {
    found: bool,
    rows: Vec<Vec<String>>,
}

fn demo_ready_text() -> String {
    format!(
        "{} rows",
        seaglass_sample_data_provider::TRUE_E2E_DEMO_ROW_COUNT
    )
}

fn demo_processed_rows_text() -> String {
    format!(
        "{} processed rows",
        seaglass_sample_data_provider::TRUE_E2E_DEMO_ROW_COUNT
    )
}

fn demo_validation_issues_text() -> String {
    format!(
        "{} validation issues",
        seaglass_sample_data_provider::TRUE_E2E_DEMO_EXPECTED_VALIDATION_ISSUES
    )
}

fn true_e2e_demo_url(app_url: &str) -> String {
    let separator = if app_url.contains('?') { '&' } else { '?' };
    format!("{app_url}{separator}{DEMO_QUERY_PARAM}")
}

async fn load_true_e2e_demo(harness: &seaglass_test_harness::harness::WebTestHarness<seaglass_test_harness::drivers::omp::OmpDriver>) -> Result<(), seaglass_test_harness::harness::HarnessError> {
    let demo_url = true_e2e_demo_url(&harness.config().app_url);
    harness
        .driver()
        .navigate(harness.tab(), &demo_url)
        .await
        .map_err(seaglass_test_harness::harness::HarnessError::Driver)?;
    harness.wait_for_ready().await?;
    let ready_text = demo_ready_text();
    harness.wait_for_text(&ready_text, DATA_LOAD_WAIT).await?;
    harness
        .wait_for_text(DEMO_NORMALIZE_NODE_TEXT, DATA_LOAD_WAIT)
        .await
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "the private browser oracle fixes test-id and expected-text roles and reports both values on every mismatch"))]
async fn assert_test_id_contains(
    harness: &seaglass_test_harness::harness::WebTestHarness<seaglass_test_harness::drivers::omp::OmpDriver>,
    test_id: &str,
    expected: &str,
) -> Result<(), seaglass_test_harness::harness::HarnessError> {
    let text = harness.text_by_test_id(test_id).await?;
    assert!(
        text.contains(expected),
        "expected {test_id} to contain {expected:?}, got {text:?}"
    );
    Ok(())
}

async fn switch_to_data_table_view(
    harness: &seaglass_test_harness::harness::WebTestHarness<seaglass_test_harness::drivers::omp::OmpDriver>,
) -> Result<(), seaglass_test_harness::harness::HarnessError> {
    if harness
        .click_by_test_id(DATA_TABLE_TAB_TEST_ID)
        .await
        .is_err()
    {
        harness.click_by_text("*", "Data Table").await?;
    }
    harness
        .wait_for_table_rendered_with_visible_backstop(EXECUTION_WAIT)
        .await?;
    Ok(())
}

async fn data_table_rows(
    harness: &seaglass_test_harness::harness::WebTestHarness<seaglass_test_harness::drivers::omp::OmpDriver>,
) -> Result<Vec<Vec<String>>, seaglass_test_harness::harness::HarnessError> {
    let result = harness
        .driver()
        .exec_js(harness.tab(), DATA_TABLE_QUERY_SCRIPT)
        .await?;
    let snapshot: DataTableSnapshot = serde_json::from_str(&result).map_err(|error| {
        seaglass_test_harness::harness::HarnessError::Driver(seaglass_test_harness::driver::DriverError::Other(format!(
            "data table snapshot parse failed: {error}"
        )))
    })?;
    if !snapshot.found {
        return Err(seaglass_test_harness::harness::HarnessError::ElementNotFound {
            selector: "[data-testid]".to_owned(),
            text: DATA_TABLE_TEST_ID.to_owned(),
        });
    }
    Ok(snapshot.rows)
}

fn demo_evidence_error(message: impl Into<String>) -> seaglass_test_harness::harness::HarnessError {
    seaglass_test_harness::harness::HarnessError::Driver(
        seaglass_test_harness::driver::DriverError::Other(message.into()),
    )
}

fn unquoted_table_cell(cell: &str) -> &str {
    let Some(cell) = cell.strip_prefix('"') else {
        return cell;
    };
    cell.strip_suffix('"').unwrap_or(cell)
}

async fn assert_demo_data_table_contains_processed_rows(
    harness: &seaglass_test_harness::harness::WebTestHarness<seaglass_test_harness::drivers::omp::OmpDriver>,
) -> Result<(), seaglass_test_harness::harness::HarnessError> {
    harness
        .click_by_test_id(DEMO_VALIDATE_NODE_CARD_TEST_ID)
        .await?;
    switch_to_data_table_view(harness).await?;
    harness
        .wait_for_text_in_test_id(
            DATA_TABLE_TEST_ID,
            EXPECTED_DEMO_TABLE_ROWS[FIRST_DEMO_TABLE_ROW_INDEX][NAME_COLUMN_INDEX],
            EXECUTION_WAIT,
        )
        .await?;

    let rows = data_table_rows(harness).await?;
    assert_eq!(
        rows.len(),
        EXPECTED_DEMO_TABLE_ROWS.len(),
        "demo table row count should match fixture output: {rows:?}"
    );
    for (row_index, expected_row) in EXPECTED_DEMO_TABLE_ROWS.iter().enumerate() {
        let actual_row: Vec<&str> = rows[row_index]
            .iter()
            .map(|cell| unquoted_table_cell(cell))
            .collect();
        assert_eq!(
            actual_row.as_slice(),
            *expected_row,
            "demo data table row {row_index} should show processed output, not raw input"
        );
    }
    Ok(())
}
