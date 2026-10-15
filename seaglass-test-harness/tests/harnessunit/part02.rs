#[test]
fn teardown_closes_tab() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new();

        let h = harness(driver.clone()).await;
        let tab_id = h.tab().0.clone();
        must_ok(h.teardown().await, "teardown");

        assert!(driver.tabs_closed().contains(&tab_id));
    });
}

// ── fill_input ──────────────────────────────────────────────────

#[test]
fn fill_input_uses_driver_fast_path_when_available() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_fast_fill_support();

        let h = harness(driver.clone()).await;
        must_ok(h.fill_input("search-box", "hello").await, "fill input");

        assert_eq!(
            driver.fast_fills(),
            vec![("search-box".to_owned(), "hello".to_owned())]
        );
        assert!(driver.clicks().is_empty());
        assert!(driver.keys_pressed().is_empty());
        assert!(driver.text_typed().is_empty());
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn fill_input_falls_back_to_click_select_and_type() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result(r#"{"x":10,"y":20}"#);

        let h = harness(driver.clone()).await;
        must_ok(h.fill_input("search-box", "hello").await, "fill input");

        assert!(driver.fast_fills().is_empty());
        assert_eq!(driver.clicks(), vec![(10, 20)]);
        assert_eq!(driver.keys_pressed(), vec!["ctrl+a"]);
        assert_eq!(driver.text_typed(), vec!["hello"]);
        must_ok(h.teardown().await, "teardown");
    });
}

// ── screenshot on failure ──────────────────────────────────────

#[test]
fn assert_text_contains_captures_screenshot_on_failure() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new()
            .with_text("hello world")
            .with_screenshot(make_test_png(TestPngSize {
                width: 2,
                height: 2,
            }));

        let h = harness(driver).await;
        let err = h.assert_text_contains("not here").await.unwrap_err();
        assert!(matches!(err, seaglass_test_harness::harness::HarnessError::TextNotFound { .. }));

        // Check that a failure screenshot was written to the captures dir
        let captures_dir = std::path::Path::new(&h.config().captures_dir);
        if captures_dir.exists() {
            let has_failure =
                must_ok(std::fs::read_dir(captures_dir), "read captures dir").any(|e| {
                    e.ok()
                        .and_then(|e| e.file_name().into_string().ok())
                        .is_some_and(|name| name.starts_with("failure_assert_text_contains"))
                });
            assert!(has_failure, "expected failure screenshot in captures dir");
        }
        must_ok(h.teardown().await, "teardown");
    });
}

// ── wait_for_text_absent ────────────────────────────────────────

#[test]
fn wait_for_text_absent_passes_when_text_missing() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_text("Seaglass Pipeline Editor — 50 rows, 8 cols");

        let h = harness(driver).await;
        must_ok(
            h.wait_for_text_absent("100 rows", std::time::Duration::from_millis(100))
                .await,
            "wait for text absent",
        );
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn wait_for_text_absent_times_out_when_text_present() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_text("Loading... please wait");

        let h = harness(driver).await;
        let err = h
            .wait_for_text_absent("Loading", std::time::Duration::from_millis(100))
            .await
            .unwrap_err();

        assert!(
            matches!(err, seaglass_test_harness::harness::HarnessError::Timeout(_)),
            "expected Timeout, got: {err}"
        );
        must_ok(h.teardown().await, "teardown");
    });
}

// ── wait_for_selector_absent ────────────────────────────────────

#[test]
fn wait_for_selector_absent_passes_when_selector_gone() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result("true"); // querySelectorAll().length === 0 returns true

        let h = harness(driver).await;
        must_ok(
            h.wait_for_selector_absent(".spinner", std::time::Duration::from_millis(100))
                .await,
            "wait for selector absent",
        );
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn wait_for_selector_absent_times_out_when_selector_present() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result("false"); // querySelectorAll().length === 0 returns false

        let h = harness(driver).await;
        let err = h
            .wait_for_selector_absent(".spinner", std::time::Duration::from_millis(100))
            .await
            .unwrap_err();

        assert!(
            matches!(err, seaglass_test_harness::harness::HarnessError::Timeout(_)),
            "expected Timeout, got: {err}"
        );
        must_ok(h.teardown().await, "teardown");
    });
}

// ── Helpers ─────────────────────────────────────────────────────

// ── run_with_retry ──────────────────────────────────────────────

#[test]
fn retry_zero_runs_once() {
    common::run_async_test(async {




        let call_count = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let cc = call_count.clone();

        let mut config = default_config();
        config.retry_count = 0;

        let result = seaglass_test_harness::harness::run_with_retry(
            || {
                seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result("true") // for wait_for_ready
            },
            &config,
            |harness| {
                let cc = cc.clone();
                async move {
                    cc.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    harness.teardown().await
                }
            },
        )
        .await;
        assert!(result.is_ok());
        assert_eq!(call_count.load(std::sync::atomic::Ordering::SeqCst), 1);
    });
}

#[test]
fn retry_succeeds_on_second_attempt() {
    common::run_async_test(async {




        let call_count = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let cc = call_count.clone();

        let mut config = default_config();
        config.retry_count = 1;

        let result = seaglass_test_harness::harness::run_with_retry(
            || {
                seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result("true") // for wait_for_ready
            },
            &config,
            |harness| {
                let cc = cc.clone();
                async move {
                    let n = cc.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    if n == 0 {
                        must_ok(harness.teardown().await, "teardown");
                        Err(seaglass_test_harness::harness::HarnessError::TextNotFound {
                            expected: "oops".into(),
                        })
                    } else {
                        harness.teardown().await
                    }
                }
            },
        )
        .await;
        assert!(result.is_ok());
        assert_eq!(call_count.load(std::sync::atomic::Ordering::SeqCst), 2);
    });
}

#[test]
fn retry_all_fail_returns_last_error() {
    common::run_async_test(async {


        let mut config = default_config();
        config.retry_count = 1;

        let result = seaglass_test_harness::harness::run_with_retry(
            || {
                seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result("true") // for wait_for_ready
            },
            &config,
            |harness| async move {
                must_ok(harness.teardown().await, "teardown");
                Err(seaglass_test_harness::harness::HarnessError::TextNotFound {
                    expected: "always fails".into(),
                })
            },
        )
        .await;
        assert!(result.is_err());
    });
}

// ── MockSharedSession ──────────────────────────────────────────
