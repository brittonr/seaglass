#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "the browser action helper propagates structured export errors while its caller asserts the downloaded evidence state"))]
async fn export_demo_pipeline(harness: &seaglass_test_harness::harness::WebTestHarness<seaglass_test_harness::drivers::omp::OmpDriver>) -> Result<(), seaglass_test_harness::harness::HarnessError> {
    seaglass_test_harness::test_setup::click_menu_item(
        harness,
        seaglass_test_harness::test_setup::MenuItemTarget {
            menu_test_id: "file-menu",
            item_test_id: "export-nickel-button",
        },
    )
    .await?;
    harness.wait_for_no_panic(NO_PANIC_WAIT).await?;

    seaglass_test_harness::test_setup::click_menu_item(
        harness,
        seaglass_test_harness::test_setup::MenuItemTarget {
            menu_test_id: "file-menu",
            item_test_id: "export-json-button",
        },
    )
    .await?;
    harness.wait_for_no_panic(NO_PANIC_WAIT).await
}

async fn reload_demo_page(harness: &seaglass_test_harness::harness::WebTestHarness<seaglass_test_harness::drivers::omp::OmpDriver>) -> Result<(), seaglass_test_harness::harness::HarnessError> {
    let demo_url = true_e2e_demo_url(&harness.config().app_url);
    harness
        .driver()
        .navigate(harness.tab(), &demo_url)
        .await
        .map_err(seaglass_test_harness::harness::HarnessError::Driver)?;
    harness.wait_for_ready().await?;
    let ready_text = demo_ready_text();
    harness.wait_for_text(&ready_text, RELOAD_WAIT).await?;
    harness
        .wait_for_text(DEMO_NORMALIZE_NODE_TEXT, RELOAD_WAIT)
        .await
}

async fn assert_execution_status(harness: &seaglass_test_harness::harness::WebTestHarness<seaglass_test_harness::drivers::omp::OmpDriver>) -> Result<(), seaglass_test_harness::harness::HarnessError> {
    harness
        .wait_for_text_in_test_id(
            EXECUTION_STATUS_TEXT_TEST_ID,
            EXECUTION_COMPLETE_TEXT,
            EXECUTION_WAIT,
        )
        .await?;
    let status_text = harness
        .text_by_test_id(EXECUTION_STATUS_TEXT_TEST_ID)
        .await?;
    assert!(
        status_text.contains(EXECUTION_COMPLETE_TEXT),
        "demo execution status should show completion: {status_text}"
    );
    let expected_rows = demo_ready_text();
    assert!(
        status_text.contains(&expected_rows),
        "demo execution status should include fixture row count {expected_rows}: {status_text}"
    );
    Ok(())
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "the browser oracle returns structured selector failures while its caller asserts the complete operator evidence journey"))]
async fn assert_demo_operator_evidence(
    harness: &seaglass_test_harness::harness::WebTestHarness<seaglass_test_harness::drivers::omp::OmpDriver>,
) -> Result<(), seaglass_test_harness::harness::HarnessError> {
    harness
        .wait_for_test_id(DEMO_EVIDENCE_TEST_ID, EXECUTION_WAIT)
        .await?;
    assert_test_id_contains(harness, DEMO_EVIDENCE_TITLE_TEST_ID, seaglass_sample_data_provider::TRUE_E2E_DEMO_TITLE).await?;
    assert_test_id_contains(
        harness,
        DEMO_EVIDENCE_COMPLETION_TEST_ID,
        EXECUTION_COMPLETE_TEXT,
    )
    .await?;
    let processed_rows_text = demo_processed_rows_text();
    assert_test_id_contains(harness, DEMO_EVIDENCE_ROWS_TEST_ID, &processed_rows_text).await?;
    let validation_issues_text = demo_validation_issues_text();
    assert_test_id_contains(
        harness,
        DEMO_EVIDENCE_VALIDATION_TEST_ID,
        &validation_issues_text,
    )
    .await?;
    assert_test_id_contains(
        harness,
        DEMO_EVIDENCE_OUTPUT_TEST_ID,
        EVIDENCE_AVAILABLE_TEXT,
    )
    .await?;
    assert_test_id_contains(
        harness,
        DEMO_EVIDENCE_EXPORT_TEST_ID,
        EVIDENCE_AVAILABLE_TEXT,
    )
    .await?;
    assert_test_id_contains(
        harness,
        DEMO_EVIDENCE_REPORT_TEST_ID,
        REPORT_NOT_PRODUCED_TEXT,
    )
    .await?;
    assert_test_id_contains(
        harness,
        DEMO_EVIDENCE_BOUNDARY_TEST_ID,
        LOCAL_FIXTURE_BOUNDARY_TEXT,
    )
    .await
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "the browser oracle returns structured selector failures while its caller asserts the complete guide journey"))]
async fn assert_demo_guide(harness: &seaglass_test_harness::harness::WebTestHarness<seaglass_test_harness::drivers::omp::OmpDriver>) -> Result<(), seaglass_test_harness::harness::HarnessError> {
    harness
        .wait_for_test_id(DEMO_GUIDE_TEST_ID, EXECUTION_WAIT)
        .await?;
    assert_test_id_contains(
        harness,
        DEMO_GUIDE_RUN_STEP_TEST_ID,
        DEMO_BUNDLE_COMPLETE_STATE,
    )
    .await?;
    assert_test_id_contains(
        harness,
        DEMO_GUIDE_VALIDATION_STEP_TEST_ID,
        DEMO_BUNDLE_COMPLETE_STATE,
    )
    .await?;
    assert_test_id_contains(
        harness,
        DEMO_GUIDE_EXPORT_STEP_TEST_ID,
        DEMO_BUNDLE_COMPLETE_STATE,
    )
    .await
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "the browser oracle returns structured selector failures while its caller asserts the complete data-story journey"))]
async fn assert_demo_data_story(harness: &seaglass_test_harness::harness::WebTestHarness<seaglass_test_harness::drivers::omp::OmpDriver>) -> Result<(), seaglass_test_harness::harness::HarnessError> {
    harness
        .wait_for_test_id(DEMO_DATA_STORY_TEST_ID, EXECUTION_WAIT)
        .await?;
    assert_test_id_contains(harness, DEMO_DATA_STORY_STATE_TEST_ID, "Available").await?;
    assert_test_id_contains(
        harness,
        DEMO_DATA_STORY_HIGHLIGHT_NAME_TEST_ID,
        DEMO_NAME_FIELD,
    )
    .await?;
    assert_test_id_contains(
        harness,
        DEMO_DATA_STORY_VALIDATION_TEST_ID,
        DEMO_STATUS_FIELD,
    )
    .await?;
    assert_test_id_contains(
        harness,
        "demo-data-story-boundary",
        LOCAL_FIXTURE_BOUNDARY_TEXT,
    )
    .await
}

async fn assert_demo_evidence_bundle_action(
    harness: &seaglass_test_harness::harness::WebTestHarness<seaglass_test_harness::drivers::omp::OmpDriver>,
) -> Result<(), seaglass_test_harness::harness::HarnessError> {
    harness
        .wait_for_test_id(DEMO_BUNDLE_DOWNLOAD_TEST_ID, EXECUTION_WAIT)
        .await?;
    harness.click_by_test_id(DEMO_BUNDLE_COPY_TEST_ID).await?;
    let bundle_json = harness
        .element_attribute(DEMO_BUNDLE_DOWNLOAD_TEST_ID, DEMO_BUNDLE_JSON_ATTR)
        .await?
        .ok_or_else(|| demo_evidence_error("demo evidence bundle action should expose parseable JSON"))?;
    let fingerprint = harness
        .element_attribute(DEMO_BUNDLE_DOWNLOAD_TEST_ID, DEMO_BUNDLE_FINGERPRINT_ATTR)
        .await?
        .ok_or_else(|| demo_evidence_error("demo evidence bundle action should expose fingerprint"))?;
    let share_url = harness
        .element_attribute(DEMO_SHARE_URL_TEST_ID, DEMO_SHARE_URL_ATTR)
        .await?
        .ok_or_else(|| demo_evidence_error("demo share URL action should expose canonical URL"))?;
    let parsed: serde_json::Value = serde_json::from_str(&bundle_json)
        .map_err(|error| demo_evidence_error(format!("demo bundle action should expose valid JSON: {error}")))?;

    assert_eq!(
        parsed[DEMO_BUNDLE_MANIFEST_FIELD][DEMO_BUNDLE_FIXTURE_FIELD],
        "true-e2e-demo"
    );
    assert_eq!(
        parsed[DEMO_BUNDLE_MANIFEST_FIELD][DEMO_BUNDLE_RUN_STATE_FIELD],
        DEMO_BUNDLE_COMPLETE_STATE
    );
    assert_eq!(parsed[DEMO_BUNDLE_FINGERPRINT_FIELD], fingerprint);
    assert!(share_url.contains(DEMO_QUERY_PARAM));
    Ok(())
}

async fn add_demo_file_picker_node(
    harness: &seaglass_test_harness::harness::WebTestHarness<seaglass_test_harness::drivers::omp::OmpDriver>,
) -> Result<(), seaglass_test_harness::harness::HarnessError> {
    seaglass_test_harness::test_setup::click_menu_item(
        harness,
        seaglass_test_harness::test_setup::MenuItemTarget {
            menu_test_id: "pipeline-menu",
            item_test_id: "pipeline-add-node-button",
        },
    )
    .await?;
    harness
        .wait_for_test_id("file-picker-input", seaglass_test_harness::wait_profiles::FILE_PICKER)
        .await
}
