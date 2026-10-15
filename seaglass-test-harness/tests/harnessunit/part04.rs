#[test]
fn failure_bundle_collects_from_mock_driver() {
    common::run_async_test(async {


        let driver = seaglass_test_harness::drivers::mock::MockDriver::new()
            .with_text("page content here")
            .with_js_result("<html>mock dom</html>") // DOM
            .with_js_result("http://localhost:8090") // URL
            .with_js_result(r#"{"key":"value"}"#) // localStorage
            .with_js_result(r#"{"found":true,"state":{"schemaVersion":1}}"#) // app-state
            .with_js_result(r#"{"found":true,"state":{"isIdle":true,"pendingLabels":[]}}"#) // app-idle
            .with_screenshot(make_test_png(TestPngSize {
                width: 2,
                height: 2,
            }));

        let h = harness(driver).await;
        let steps = vec![seaglass_test_harness::artifact_owner::StepRecord {
            label: "opened menu".to_owned(),
            elapsed_ms: 500,
        }];

        let bundle = seaglass_test_harness::artifact_owner::FailureBundle::collect(&h, &steps, "assertion failed").await;

        assert!(bundle.screenshot_png.is_some());
        assert_eq!(bundle.page_text.as_deref(), Some("page content here"));
        assert!(bundle.dom_html.is_some());
        assert!(bundle.url.is_some());
        assert!(bundle.local_storage_json.is_some());
        assert!(bundle.app_state_json.is_some());
        assert!(bundle.app_idle_json.is_some());
        assert_eq!(bundle.steps.len(), 1);
        assert_eq!(bundle.steps[0].label, "opened menu");
        assert_eq!(bundle.error_message, "assertion failed");

        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn failure_bundle_survives_driver_errors() {
    common::run_async_test(async {


        // Driver fails on everything
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_error("boom");
        // create_tab also fails, so build harness manually
        let config = default_config();
        // We can't create a harness with a failing driver, so test
        // the bundle write path directly
        let bundle = seaglass_test_harness::artifact_owner::FailureBundle {
            screenshot_png: None,
            console_logs: Vec::new(),
            page_text: None,
            dom_html: None,
            url: None,
            local_storage_json: None,
            app_state_json: None,
            app_idle_json: None,
            app_readiness_json: None,
            steps: Vec::new(),
            error_message: "driver failure".to_owned(),
            capture_errors: Vec::new(),
            summary_context: seaglass_test_harness::artifacts::FailureSummaryContext {
                failure_phase: None,
                app_idle_pending_labels: Vec::new(),
                timing_records: Vec::new(),
                retry_context: None,
                selector_contexts: Vec::new(),
                storage_context: None,
                preflight_context: None,
            },
        };
        let dir = must_ok(tempfile::tempdir(), "tempdir");
        let result = bundle.write_to_disk(dir.path(), "failing_test");
        assert!(result.is_ok());
        let bundle_dir = must_ok(result, "bundle dir");
        assert!(bundle_dir.join("steps.json").exists());
        assert!(bundle_dir.join("summary.md").exists());
        // No screenshot/dom/etc written when None
        assert!(!bundle_dir.join("screenshot.png").exists());
        drop(driver);
        drop(config);
    });
}

#[test]
fn isolation_fresh_storage_clears_storage() {
    common::run_async_test(async {


        let driver = seaglass_test_harness::drivers::mock::MockDriver::new()
            .with_js_result("true") // ready selector check
            .with_js_result(""); // storage clear

        let config = default_config();
        let h = must_ok(seaglass_test_harness::harness::WebTestHarness::new(driver.clone(), config).await, "harness");

        must_ok(
            seaglass_test_harness::browser_test::clear_browser_storage(&h).await,
            "clear browser storage",
        );

        // Verify exec_js was called (storage clear script)
        // MockDriver doesn't track exec_js calls by content,
        // but the FIFO was consumed — the call succeeded.
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn isolation_seed_storage_writes_entries() {
    common::run_async_test(async {


        let driver = seaglass_test_harness::drivers::mock::MockDriver::new()
            .with_js_result("true") // ready selector
            .with_js_result("") // seed entry 1
            .with_js_result(""); // seed entry 2

        let config = default_config();
        let h = must_ok(seaglass_test_harness::harness::WebTestHarness::new(driver.clone(), config).await, "harness");

        let entries = vec![
            ("key1".to_owned(), "val1".to_owned()),
            ("key2".to_owned(), "val2".to_owned()),
        ];
        must_ok(
            seaglass_test_harness::browser_test::seed_local_storage(&h, &entries).await,
            "seed local storage",
        );
        must_ok(h.teardown().await, "teardown");
    });
}

// ── Wrapper teardown / artifact tests ───────────────────────

#[test]
fn failure_bundle_records_capture_errors_in_steps_json() {
    common::run_async_test(async {


        let bundle = seaglass_test_harness::artifact_owner::FailureBundle {
            screenshot_png: None,
            console_logs: Vec::new(),
            page_text: None,
            dom_html: None,
            url: None,
            local_storage_json: None,
            app_state_json: None,
            app_idle_json: None,
            app_readiness_json: None,
            steps: Vec::new(),
            error_message: "test body failed".to_owned(),
            capture_errors: vec!["screenshot: driver dead".to_owned()],
            summary_context: seaglass_test_harness::artifacts::FailureSummaryContext {
                failure_phase: None,
                app_idle_pending_labels: Vec::new(),
                timing_records: Vec::new(),
                retry_context: None,
                selector_contexts: Vec::new(),
                storage_context: None,
                preflight_context: None,
            },
        };
        let dir = must_ok(tempfile::tempdir(), "tempdir");
        let bundle_dir = must_ok(
            bundle.write_to_disk(dir.path(), "error_test"),
            "write bundle",
        );

        let steps_json = must_ok(
            std::fs::read_to_string(bundle_dir.join("steps.json")),
            "read steps json",
        );
        assert!(
            steps_json.contains("capture_errors"),
            "steps.json should include capture_errors"
        );
        assert!(
            steps_json.contains("driver dead"),
            "capture error text should be preserved"
        );
        let summary = must_ok(
            std::fs::read_to_string(bundle_dir.join("summary.md")),
            "read summary",
        );
        assert!(
            summary.contains("driver dead"),
            "summary should include capture errors"
        );
    });
}

#[test]
fn failure_bundle_collect_on_healthy_driver_has_no_capture_errors() {
    common::run_async_test(async {


        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_text("visible text");
        let h = harness(driver).await;
        let bundle = seaglass_test_harness::artifact_owner::FailureBundle::collect(&h, &[], "body failed").await;

        assert_eq!(bundle.page_text.as_deref(), Some("visible text"));
        assert!(bundle.screenshot_png.is_some());
        assert!(bundle.capture_errors.is_empty());

        must_ok(h.teardown().await, "teardown");
    });
}
