#[test]
fn app_state_snapshot_reports_missing_required_field() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result(
        r#"{"found":true,"state":{"schemaVersion":1,"nodeCount":0,"selectedNodeId":null,"commandPaletteOpen":false,"flow":{"available":true,"edgeCount":0},"table":{"available":false,"ready":false,"nodeId":null,"rowCount":null,"columnCount":null},"pending":{"total":0,"labels":[]}}}"#,
    );
        let h = harness(driver).await;

        let err = h.app_state_snapshot().await.unwrap_err();
        assert!(
            matches!(err, seaglass_test_harness::harness::HarnessError::AppStateUnavailable { .. }),
            "expected missing field error, got {err}"
        );
        assert!(err.to_string().contains("transformationCount"));
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn app_state_snapshot_reports_unsupported_version() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result(
        r#"{"found":true,"state":{"schemaVersion":2,"nodeCount":0,"transformationCount":0,"selectedNodeId":null,"commandPaletteOpen":false,"flow":{"available":true,"edgeCount":0},"table":{"available":false,"ready":false,"nodeId":null,"rowCount":null,"columnCount":null},"pending":{"total":0,"labels":[]}}}"#,
    );
        let h = harness(driver).await;

        let err = h.app_state_snapshot().await.unwrap_err();
        assert!(
            matches!(err, seaglass_test_harness::harness::HarnessError::AppStateUnsupportedVersion { version: 2 }),
            "expected unsupported version, got {err}"
        );
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn wait_for_app_state_reports_pending_labels_on_timeout() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result(
        r#"{"found":true,"state":{"schemaVersion":1,"nodeCount":0,"transformationCount":0,"selectedNodeId":null,"commandPaletteOpen":false,"flow":{"available":true,"edgeCount":0},"table":{"available":false,"ready":false,"nodeId":null,"rowCount":null,"columnCount":null},"pending":{"total":1,"labels":["render_settle"]}}}"#,
    );
        let h = harness(driver).await;

        let err = h
            .wait_for_command_palette_open(true, std::time::Duration::from_millis(1))
            .await
            .unwrap_err();
        assert!(
            matches!(err, seaglass_test_harness::harness::HarnessError::AppStateTimeout { .. }),
            "expected app state timeout, got {err}"
        );
        assert!(err.to_string().contains("render_settle"));
        must_ok(h.teardown().await, "teardown");
    });
}

// ── input_value_by_test_id ──────────────────────────────────────

#[test]
fn input_value_returns_value() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result(r#"{"found":true,"value":"UpperCase"}"#);
        let h = harness(driver).await;
        let val = must_ok(
            h.input_value_by_test_id("transform-type-select").await,
            "input value by test id",
        );
        assert_eq!(val, "UpperCase");
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn input_value_returns_empty_when_no_input() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result(r#"{"found":true,"value":null}"#);
        let h = harness(driver).await;
        let val = must_ok(
            h.input_value_by_test_id("wrapper-without-input").await,
            "input value by test id",
        );
        assert_eq!(val, "");
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn input_value_returns_not_found_when_wrapper_missing() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result(r#"{"found":false}"#);
        let h = harness(driver).await;
        let err = h.input_value_by_test_id("missing").await.unwrap_err();
        assert!(matches!(err, seaglass_test_harness::harness::HarnessError::ElementNotFound { .. }));
        must_ok(h.teardown().await, "teardown");
    });
}

// ── scroll_into_view_by_test_id ─────────────────────────────────

#[test]
fn scroll_into_view_succeeds_when_element_exists() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result("ok");
        let h = harness(driver).await;
        must_ok(
            h.scroll_into_view_by_test_id("my-element").await,
            "scroll into view",
        );
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn scroll_into_view_returns_not_found_when_missing() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result("missing");
        let h = harness(driver).await;
        let err = h.scroll_into_view_by_test_id("absent").await.unwrap_err();
        assert!(matches!(err, seaglass_test_harness::harness::HarnessError::ElementNotFound { .. }));
        must_ok(h.teardown().await, "teardown");
    });
}

// ── click_by_first_matching ─────────────────────────────────────

#[test]
fn click_by_first_matching_clicks_center() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result(r#"{"x":60,"y":30}"#);
        let h = harness(driver.clone()).await;
        must_ok(
            h.click_by_first_matching("[data-testid^=\"table-header-\"]")
                .await,
            "click by first matching",
        );
        assert_eq!(driver.clicks(), vec![(60, 30)]);
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn click_by_first_matching_returns_not_found() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result("null");
        let h = harness(driver).await;
        let err = h.click_by_first_matching(".nonexistent").await.unwrap_err();
        assert!(matches!(err, seaglass_test_harness::harness::HarnessError::ElementNotFound { .. }));
        must_ok(h.teardown().await, "teardown");
    });
}

// ── has_stylesheet ──────────────────────────────────────────────

#[test]
fn has_stylesheet_returns_true_when_loaded() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result("true");
        let h = harness(driver).await;
        assert!(must_ok(
            h.has_stylesheet("visual-mapping-editor").await,
            "has stylesheet"
        ));
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn has_stylesheet_returns_false_when_missing() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result("false");
        let h = harness(driver).await;
        assert!(!must_ok(
            h.has_stylesheet("nonexistent.css").await,
            "has stylesheet"
        ));
        must_ok(h.teardown().await, "teardown");
    });
}

// ── MockSharedSession read-only helpers ─────────────────────────

#[test]
fn mock_shared_session_page_title() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result("My App Title");
        let s = shared_session(driver).await;
        let title = must_ok(s.page_title().await, "page title");
        assert_eq!(title, "My App Title");
    });
}

#[test]
fn mock_shared_session_assert_page_title_contains() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result("Seaglass Pipeline Editor");
        let s = shared_session(driver).await;
        must_ok(
            s.assert_page_title_contains("seaglass").await,
            "assert page title contains",
        );
    });
}

#[test]
fn mock_shared_session_text_by_test_id() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result(r#"{"found":true,"text":"50 rows"}"#);
        let s = shared_session(driver).await;
        let text = must_ok(
            s.text_by_test_id("row-count-display").await,
            "text by test id",
        );
        assert_eq!(text, "50 rows");
    });
}

#[test]
fn mock_shared_session_text_by_test_id_not_found() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result(r#"{"found":false}"#);
        let s = shared_session(driver).await;
        let err = s.text_by_test_id("missing").await.unwrap_err();
        assert!(matches!(err, seaglass_test_harness::harness::HarnessError::ElementNotFound { .. }));
    });
}

#[test]
fn mock_shared_session_is_visible_true() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result("true");
        let s = shared_session(driver).await;
        assert!(must_ok(s.is_visible("my-panel").await, "is visible"));
    });
}

#[test]
fn mock_shared_session_assert_test_id_visible() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result("true");
        let s = shared_session(driver).await;
        must_ok(
            s.assert_test_id_visible("my-panel").await,
            "assert test id visible",
        );
    });
}

#[test]
fn mock_shared_session_is_visible_false() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result("false");
        let s = shared_session(driver).await;
        assert!(!must_ok(s.is_visible("hidden-panel").await, "is visible"));
    });
}

// ── text_by_test_id empty-text edge case ──────────────────────
