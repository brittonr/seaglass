#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::function_length, reason = "the end-to-end failure-bundle oracle keeps ordered artifact and redaction assertions visible in one transactional test"))]
fn failure_bundle_self_test_proves_diagnostic_artifacts_are_useful_and_redacted() {
    common::run_async_test(async {



        let driver = seaglass_test_harness::drivers::mock::MockDriver::new()
        .with_text("visible failure clue token=page-secret")
        .with_js_result("<html><body>diagnostic dom password=dom-secret</body></html>")
        .with_js_result("http://localhost:8090/?api_key=url-secret")
        .with_js_result(r#"{"token":"storage-secret","safe":"visible"}"#)
        .with_js_result(r#"{"found":true,"state":{"schemaVersion":1,"pending":{"labels":["render_settle"]}}}"#)
        .with_js_result(r#"{"found":true,"state":{"isIdle":false,"pendingLabels":["render_settle"]}}"#)
        .with_console_logs(vec![seaglass_test_harness::driver::ConsoleEntry {
            level: seaglass_test_harness::driver::ConsoleLevel::Error,
            text: "console Authorization=Bearer-secret useful-stack-frame".to_owned(),
        }])
        .with_screenshot(make_test_png(TestPngSize {
            width: 2,
            height: 2,
        }));
        let h = harness(driver).await;
        let steps = vec![seaglass_test_harness::artifact_owner::StepRecord {
            label: "clicked Run".to_owned(),
            elapsed_ms: 25,
        }];

        let bundle =
            seaglass_test_harness::artifact_owner::FailureBundle::collect(&h, &steps, "assertion failed secret=error-secret").await;
        assert!(bundle
            .screenshot_png
            .as_ref()
            .is_some_and(|png| !png.is_empty()));
        assert_eq!(bundle.steps.len(), 1);
        assert!(bundle.capture_errors.is_empty());

        let dir = must_ok(tempfile::tempdir(), "tempdir");
        let bundle_dir = must_ok(
            bundle.write_to_disk(dir.path(), "failure_bundle_self_test"),
            "write bundle",
        );
        let required_artifacts = [
            "screenshot.png",
            "console.json",
            "page-text.txt",
            "dom.html",
            "url.txt",
            "local-storage.json",
            "app-state.json",
            "app-idle.json",
            "steps.json",
            "summary.md",
        ];
        for artifact in required_artifacts {
            assert!(
                bundle_dir.join(artifact).exists(),
                "expected failure bundle artifact {artifact}"
            );
        }

        let diagnostic_text = required_artifacts
            .iter()
            .filter(|artifact| !artifact.ends_with(".png"))
            .map(|artifact| must_ok(std::fs::read_to_string(bundle_dir.join(artifact)), artifact))
            .collect::<Vec<_>>()
            .join("\n");
        for expected in ["clicked Run", "useful-stack-frame", "[REDACTED]"] {
            assert!(
                diagnostic_text.contains(expected),
                "missing diagnostic marker {expected}"
            );
        }
        for secret in [
            "page-secret",
            "dom-secret",
            "url-secret",
            "storage-secret",
            "Bearer-secret",
            "error-secret",
        ] {
            assert!(
                !diagnostic_text.contains(secret),
                "leaked secret marker {secret}"
            );
        }

        must_ok(h.teardown().await, "teardown");
    });
}

// ── run_test_with_harness (MockDriver) ──────────────────────



const READY_SELECTOR_SCRIPT: &str = "document.querySelectorAll(\".dock-tab\").length > 0";
const CLEAR_STORAGE_SCRIPT_FRAGMENT: &str = "localStorage.clear();";
const SET_STORAGE_SCRIPT_FRAGMENT: &str = "localStorage.setItem";
const TEST_STORAGE_KEY: &str = "seed-key";
const TEST_STORAGE_VALUE: &str = "seed-value";
const SEEDED_STORAGE_APP_URL: &str = "http://127.0.0.1:8090";
const NO_READY_TIMEOUT_SECS: u64 = 0;

/// Build a mock harness that passes wait_for_ready (ready selector returns "true").
async fn mock_harness_ready() -> (seaglass_test_harness::drivers::mock::MockDriver, seaglass_test_harness::harness::WebTestHarness<seaglass_test_harness::drivers::mock::MockDriver>) {
    let driver = seaglass_test_harness::drivers::mock::MockDriver::new()
        .with_text("ready page")
        .with_script_result(READY_SELECTOR_SCRIPT, "true");
    let config = default_config();
    let h = must_ok(seaglass_test_harness::harness::WebTestHarness::new(driver.clone(), config).await, "harness");
    (driver, h)
}

#[test]
fn wrapper_body_success_teardown_closes_tab() {
    common::run_async_test(async {
        let (driver, h) = mock_harness_ready().await;

        let result =
            seaglass_test_harness::browser_test::run_test_with_harness("wrapper_body_ok", seaglass_test_harness::browser_test::TestIsolationMode::FreshTab, h, |ctx| {
                Box::pin(async move {
                    ctx.step("do nothing");
                    Ok(())
                })
            })
            .await;

        assert!(result.is_ok(), "body succeeded so wrapper should succeed");
        assert_eq!(driver.tabs_closed().len(), 1, "tab should be closed");
    });
}

#[test]
fn wrapper_body_error_still_tears_down() {
    common::run_async_test(async {
        let (driver, h) = mock_harness_ready().await;

        let result =
            seaglass_test_harness::browser_test::run_test_with_harness("wrapper_body_err", seaglass_test_harness::browser_test::TestIsolationMode::FreshTab, h, |_ctx| {
                Box::pin(async move {
                    Err(seaglass_test_harness::harness::HarnessError::TextNotFound {
                        expected: "missing".to_owned(),
                    })
                })
            })
            .await;

        assert!(result.is_err(), "body error should propagate");
        assert_eq!(
            driver.tabs_closed().len(),
            1,
            "tab should be closed after error"
        );
    });
}

#[test]
fn wrapper_records_steps_in_context() {
    common::run_async_test(async {
        let (_driver, h) = mock_harness_ready().await;

        let result =
            seaglass_test_harness::browser_test::run_test_with_harness("wrapper_steps", seaglass_test_harness::browser_test::TestIsolationMode::FreshTab, h, |ctx| {
                Box::pin(async move {
                    ctx.step("first step");
                    ctx.step("second step");
                    Ok(())
                })
            })
            .await;

        assert!(result.is_ok());
    });
}

#[test]
fn seeded_storage_waits_for_origin_ready_before_mutating_storage() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_script_result(READY_SELECTOR_SCRIPT, "true");
        let h = must_ok(
            seaglass_test_harness::harness::WebTestHarness::new(driver.clone(), default_config()).await,
            "harness",
        );
        let entries = vec![(TEST_STORAGE_KEY.to_owned(), TEST_STORAGE_VALUE.to_owned())];

        let result = seaglass_test_harness::browser_test::run_test_with_harness(
            "seeded_storage_order",
            seaglass_test_harness::browser_test::TestIsolationMode::SeededStorage { entries },
            h,
            |_ctx| Box::pin(async move { Ok(()) }),
        )
        .await;

        assert!(
            result.is_ok(),
            "seeded storage setup should pass: {result:?}"
        );
        let scripts = driver.executed_scripts();
        let ready_position = script_position(&scripts, READY_SELECTOR_SCRIPT);
        let clear_position = script_position(&scripts, CLEAR_STORAGE_SCRIPT_FRAGMENT);
        let seed_position = script_position(&scripts, SET_STORAGE_SCRIPT_FRAGMENT);

        assert!(
            ready_position < clear_position,
            "origin readiness must happen before clearing storage: {scripts:?}"
        );
        assert!(
            clear_position < seed_position,
            "storage must be cleared before seeding: {scripts:?}"
        );
        assert!(
            driver.navigations().is_empty(),
            "seeded storage should open fresh app tabs instead of reusing stale app DOM"
        );
        assert_eq!(
            driver.created_tab_urls(),
            vec![
                default_config().app_url,
                SEEDED_STORAGE_APP_URL.to_owned(),
                SEEDED_STORAGE_APP_URL.to_owned(),
            ],
            "seeded storage should move onto a loopback-isolated origin before seeding"
        );
        assert_eq!(
            driver.tabs_closed(),
            vec![
                "mock-1".to_owned(),
                "mock-2".to_owned(),
                "mock-3".to_owned()
            ],
            "seeded storage should close the initial, seed, and final app tabs"
        );
    });
}
