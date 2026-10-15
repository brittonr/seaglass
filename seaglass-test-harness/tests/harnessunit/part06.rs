#[test]
fn seeded_storage_timeout_before_origin_ready_does_not_clear_or_seed_storage() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new();
        let mut config = default_config();
        config.wasm_init_timeout_secs = NO_READY_TIMEOUT_SECS;
        let h = must_ok(seaglass_test_harness::harness::WebTestHarness::new(driver.clone(), config).await, "harness");
        let entries = vec![(TEST_STORAGE_KEY.to_owned(), TEST_STORAGE_VALUE.to_owned())];

        let result = seaglass_test_harness::browser_test::run_test_with_harness(
            "seeded_storage_no_ready",
            seaglass_test_harness::browser_test::TestIsolationMode::SeededStorage { entries },
            h,
            |_ctx| Box::pin(async move { Ok(()) }),
        )
        .await;

        assert!(
            matches!(result, Err(seaglass_test_harness::harness::HarnessError::Timeout(_))),
            "missing origin readiness should timeout before mutation: {result:?}"
        );
        let scripts = driver.executed_scripts();
        assert!(
            scripts
                .iter()
                .all(|script| !script.contains(CLEAR_STORAGE_SCRIPT_FRAGMENT)),
            "storage clear must not run after origin readiness timeout: {scripts:?}"
        );
        assert!(
            scripts
                .iter()
                .all(|script| !script.contains(SET_STORAGE_SCRIPT_FRAGMENT)),
            "storage seed must not run after origin readiness timeout: {scripts:?}"
        );
        assert!(
            driver.navigations().is_empty(),
            "reload must not run after origin readiness timeout"
        );
        assert_eq!(
            driver.created_tab_urls(),
            vec![default_config().app_url, SEEDED_STORAGE_APP_URL.to_owned()],
            "seeded storage timeout should only open initial and isolated seed tabs"
        );
        assert_eq!(
            driver.tabs_closed(),
            vec!["mock-1".to_owned(), "mock-2".to_owned()],
            "initial and isolated seed tabs should still be closed"
        );
    });
}

fn script_position(scripts: &[String], fragment: &str) -> usize {
    match scripts.iter().position(|script| script.contains(fragment)) {
        Some(position) => position,
        None => common::fail_test(format!("missing script fragment {fragment}: {scripts:?}")),
    }
}

// ── Helpers ─────────────────────────────────────────────────────

// ── page_title ──────────────────────────────────────────────────

#[test]
fn page_title_returns_document_title() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result("Seaglass");
        let h = harness(driver).await;
        let title = must_ok(h.page_title().await, "page title");
        assert_eq!(title, "Seaglass");
        must_ok(h.teardown().await, "teardown");
    });
}

// ── active_element_tag ──────────────────────────────────────────

#[test]
fn active_element_tag_returns_tag_name() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result("INPUT");
        let h = harness(driver).await;
        let tag = must_ok(h.active_element_tag().await, "active element tag");
        assert_eq!(tag, "INPUT");
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn active_element_tag_returns_null_when_no_focus() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result("null");
        let h = harness(driver).await;
        let tag = must_ok(h.active_element_tag().await, "active element tag");
        assert_eq!(tag, "null");
        must_ok(h.teardown().await, "teardown");
    });
}

// ── app idle state ──────────────────────────────────────────────

#[test]
fn app_idle_state_returns_structured_snapshot() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result(
        r#"{"found":true,"state":{"isIdle":false,"pendingTotal":2,"pendingPipelineExecution":1,"pendingFileImport":0,"pendingCommandApplication":1,"pendingRenderSettle":0,"pendingLabels":["command_application","pipeline_execution"]}}"#,
    );
        let h = harness(driver).await;
        let state = must_ok(h.app_idle_state().await, "app idle state");

        assert!(!state.is_idle);
        assert_eq!(state.pending_total, 2);
        assert_eq!(state.pending_pipeline_execution, 1);
        assert_eq!(state.pending_command_application, 1);
        assert_eq!(
            state.pending_labels,
            vec![
                "command_application".to_owned(),
                "pipeline_execution".to_owned()
            ]
        );
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn wait_for_app_idle_passes_when_idle() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result(
        r#"{"found":true,"state":{"isIdle":true,"pendingTotal":0,"pendingPipelineExecution":0,"pendingFileImport":0,"pendingCommandApplication":0,"pendingRenderSettle":0,"pendingLabels":[]}}"#,
    );
        let h = harness(driver).await;

        must_ok(
            h.wait_for_app_idle(std::time::Duration::from_millis(20))
                .await,
            "wait for app idle",
        );
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn wait_for_app_idle_reports_pending_labels_on_timeout() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result(
        r#"{"found":true,"state":{"isIdle":false,"pendingTotal":1,"pendingPipelineExecution":1,"pendingFileImport":0,"pendingCommandApplication":0,"pendingRenderSettle":0,"pendingLabels":["pipeline_execution"]}}"#,
    );
        let h = harness(driver).await;

        let err = h
            .wait_for_app_idle(std::time::Duration::from_millis(20))
            .await
            .unwrap_err();
        assert!(
            matches!(
                err,
                seaglass_test_harness::harness::HarnessError::AppIdleTimeout {
                    pending_total: 1,
                    ..
                }
            ),
            "expected app idle timeout, got {err}"
        );
        assert!(err.to_string().contains("pipeline_execution"));
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn app_idle_state_reports_missing_hook() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new()
            .with_js_result(r#"{"found":false,"error":"missing app idle test hook"}"#);
        let h = harness(driver).await;

        let err = h.app_idle_state().await.unwrap_err();
        assert!(
            matches!(err, seaglass_test_harness::harness::HarnessError::AppIdleUnavailable { .. }),
            "expected unavailable hook, got {err}"
        );
        must_ok(h.teardown().await, "teardown");
    });
}

// ── app state snapshot ──────────────────────────────────────────

#[test]
fn app_state_snapshot_returns_structured_snapshot() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result(
        r#"{"found":true,"state":{"schemaVersion":1,"nodeCount":2,"transformationCount":3,"selectedNodeId":"node_b","commandPaletteOpen":true,"flow":{"available":true,"edgeCount":1},"table":{"available":true,"ready":false,"nodeId":"node_b","rowCount":null,"columnCount":null},"pending":{"total":1,"labels":["pipeline_execution"]}}}"#,
    );
        let h = harness(driver).await;
        let state = must_ok(h.app_state_snapshot().await, "app state snapshot");

        assert_eq!(state.schema_version, 1);
        assert_eq!(state.node_count, 2);
        assert_eq!(state.transformation_count, 3);
        assert_eq!(state.selected_node_id.as_deref(), Some("node_b"));
        assert!(state.command_palette_open);
        assert!(state.flow.available);
        assert_eq!(state.flow.edge_count, 1);
        assert!(state.table.available);
        assert!(!state.table.ready);
        assert_eq!(state.pending.labels, vec!["pipeline_execution".to_owned()]);
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn wait_for_command_palette_open_uses_app_state_snapshot() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result(
        r#"{"found":true,"state":{"schemaVersion":1,"nodeCount":0,"transformationCount":0,"selectedNodeId":null,"commandPaletteOpen":true,"flow":{"available":true,"edgeCount":0},"table":{"available":false,"ready":false,"nodeId":null,"rowCount":null,"columnCount":null},"pending":{"total":0,"labels":[]}}}"#,
    );
        let h = harness(driver).await;
        let state = must_ok(
            h.wait_for_command_palette_open(true, std::time::Duration::from_millis(20))
                .await,
            "wait for command palette",
        );

        assert!(state.command_palette_open);
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn app_state_snapshot_reports_missing_hook() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new()
            .with_js_result(r#"{"found":false,"error":"missing app state test hook"}"#);
        let h = harness(driver).await;

        let err = h.app_state_snapshot().await.unwrap_err();
        assert!(
            matches!(err, seaglass_test_harness::harness::HarnessError::AppStateUnavailable { .. }),
            "expected unavailable hook, got {err}"
        );
        assert!(err.to_string().contains("missing app state"));
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn app_state_snapshot_reports_malformed_json() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result("not json");
        let h = harness(driver).await;

        let err = h.app_state_snapshot().await.unwrap_err();
        assert!(
            matches!(err, seaglass_test_harness::harness::HarnessError::AppStateUnavailable { .. }),
            "expected malformed hook response, got {err}"
        );
        assert!(err.to_string().contains("parse failed"));
        must_ok(h.teardown().await, "teardown");
    });
}
