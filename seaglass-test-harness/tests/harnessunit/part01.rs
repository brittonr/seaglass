





#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "the pinned compiler rejects const evaluation because the generic test helper formats structured failures and drops Result values"))]
fn must_ok<T, E: std::fmt::Display>(result: Result<T, E>, context: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => common::fail_test(format!("{context}: {error}")),
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "the pinned compiler rejects const evaluation because the generic test helper calls the non-const failure reporter and drops Option values"))]
fn must_some<T>(value: Option<T>, context: &str) -> T {
    match value {
        Some(inner) => inner,
        None => common::fail_test(context),
    }
}

fn default_config() -> seaglass_test_harness::config::TestConfig {
    must_ok(seaglass_test_harness::config::load_test_config(None), "default config")
}

async fn shared_session(driver: seaglass_test_harness::drivers::mock::MockDriver) -> seaglass_test_harness::session::MockSharedSession {
    must_ok(
        seaglass_test_harness::session::MockSharedSession::new(driver, default_config()).await,
        "mock shared session",
    )
}

/// Build a harness with a pre-configured mock driver.
async fn harness(driver: seaglass_test_harness::drivers::mock::MockDriver) -> seaglass_test_harness::harness::WebTestHarness<seaglass_test_harness::drivers::mock::MockDriver> {
    must_ok(
        seaglass_test_harness::harness::WebTestHarness::new(driver, default_config()).await,
        "harness creation",
    )
}

// ── click_by_text ───────────────────────────────────────────────

#[test]
fn click_by_text_parses_coords_and_clicks() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result(r#"{"x":100,"y":200}"#);

        let h = harness(driver.clone()).await;
        common::ok_or_return!(h.click_by_text("button", "Save").await, "click by text");

        assert_eq!(driver.clicks(), vec![(100, 200)]);
        common::ok_or_return!(h.teardown().await, "teardown");
    });
}

#[test]
fn click_by_text_returns_element_not_found_on_null() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result("null");

        let h = harness(driver).await;
        let err = h.click_by_text("button", "Save").await.unwrap_err();

        assert!(
            matches!(err, seaglass_test_harness::harness::HarnessError::ElementNotFound { .. }),
            "expected ElementNotFound, got: {err}"
        );
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn click_by_text_returns_element_not_found_on_empty() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result("");

        let h = harness(driver).await;
        let err = h.click_by_text("*", "Missing").await.unwrap_err();

        assert!(matches!(err, seaglass_test_harness::harness::HarnessError::ElementNotFound { .. }));
        must_ok(h.teardown().await, "teardown");
    });
}

// ── click_by_test_id ────────────────────────────────────────────

#[test]
fn click_by_test_id_parses_coords() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result(r#"{"x":50,"y":75}"#);

        let h = harness(driver.clone()).await;
        must_ok(h.click_by_test_id("apply-button").await, "click by test id");

        assert_eq!(driver.clicks(), vec![(50, 75)]);
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn click_by_test_id_not_found() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result("null");

        let h = harness(driver).await;
        let err = h.click_by_test_id("missing-id").await.unwrap_err();

        assert!(matches!(err, seaglass_test_harness::harness::HarnessError::ElementNotFound { .. }));
        must_ok(h.teardown().await, "teardown");
    });
}

// ── assert_text_contains ────────────────────────────────────────

#[test]
fn assert_text_contains_passes_when_present() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_text("Seaglass Pipeline Editor — 50 rows, 8 cols");

        let h = harness(driver).await;
        must_ok(
            h.assert_text_contains("50 rows").await,
            "assert text contains",
        );
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn assert_text_contains_fails_when_absent() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_text("Seaglass Pipeline Editor — 50 rows, 8 cols");

        let h = harness(driver).await;
        let err = h.assert_text_contains("100 rows").await.unwrap_err();

        assert!(
            matches!(err, seaglass_test_harness::harness::HarnessError::TextNotFound { .. }),
            "expected TextNotFound, got: {err}"
        );
        must_ok(h.teardown().await, "teardown");
    });
}

// ── scoped_text / assert_scoped_text_contains ──────────────────

#[test]
fn scoped_text_returns_selector_text() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new()
            .with_text("full page text")
            .with_selector_text("[data-testid='panel']", "panel-only content");

        let h = harness(driver).await;
        let text = must_ok(h.scoped_text("[data-testid='panel']").await, "scoped text");
        assert_eq!(text, "panel-only content");
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn assert_scoped_text_contains_passes_when_present() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new()
            .with_text("full page with Rows: 4")
            .with_selector_text(
                "[data-testid='validation-panel']",
                "(15 mixed errors) GROUP BY department",
            );

        let h = harness(driver).await;
        must_ok(
            h.assert_scoped_text_contains("[data-testid='validation-panel']", "mixed errors")
                .await,
            "assert scoped text contains",
        );
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn assert_scoped_text_contains_fails_when_absent() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new()
            .with_text("full page with mixed errors")
            .with_selector_text("[data-testid='validation-panel']", "empty panel");

        let h = harness(driver).await;
        let err = h
            .assert_scoped_text_contains("[data-testid='validation-panel']", "mixed errors")
            .await
            .unwrap_err();
        assert!(
            matches!(err, seaglass_test_harness::harness::HarnessError::TextNotFound { .. }),
            "expected TextNotFound, got: {err}"
        );
        must_ok(h.teardown().await, "teardown");
    });
}

// ── assert_no_panic ─────────────────────────────────────────────

#[test]
fn assert_no_panic_detects_panic() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_text("thread 'main' panicked at 'index out of bounds'");

        let h = harness(driver).await;
        let err = h.assert_no_panic().await.unwrap_err();

        assert!(
            matches!(err, seaglass_test_harness::harness::HarnessError::PanicDetected(_)),
            "expected PanicDetected, got: {err}"
        );
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn assert_no_panic_passes_on_clean_text() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_text("Seaglass Pipeline Editor — 50 rows, 8 cols");

        let h = harness(driver).await;
        must_ok(h.assert_no_panic().await, "assert no panic");
        must_ok(h.teardown().await, "teardown");
    });
}

// ── assert_visual_match ─────────────────────────────────────────

#[test]
fn assert_visual_match_returns_baseline_not_found() {
    common::run_async_test(async {
        // MockDriver returns empty screenshot bytes, but the baseline won't exist
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_screenshot(make_test_png(TestPngSize {
            width: 2,
            height: 2,
        }));

        let h = harness(driver).await;
        let err = h
            .assert_visual_match("nonexistent_baseline")
            .await
            .unwrap_err();

        assert!(
            matches!(err, seaglass_test_harness::harness::HarnessError::BaselineNotFound(_)),
            "expected BaselineNotFound, got: {err}"
        );
        must_ok(h.teardown().await, "teardown");
    });
}

// ── teardown ────────────────────────────────────────────────────
