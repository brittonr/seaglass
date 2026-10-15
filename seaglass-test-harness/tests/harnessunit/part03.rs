#[test]
fn mock_shared_session_assert_text_contains() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_text("Seaglass Pipeline Editor — 50 rows");
        let s = shared_session(driver).await;
        must_ok(
            s.assert_text_contains("50 rows").await,
            "assert text contains",
        );
        assert!(s.boot_duration().is_none()); // mock doesn't boot
    });
}

// ── boot_duration + assert_boot_time ────────────────────────

#[test]
fn boot_duration_returns_none_before_wait_for_ready() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new();
        let h = harness(driver).await;
        assert!(h.boot_duration().is_none());
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn assert_boot_time_passes_when_ceiling_is_zero() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new();
        let h = harness(driver).await;
        // Default config has boot_time_ceiling_secs = 0 (no limit)
        must_ok(h.assert_boot_time(), "assert boot time");
        must_ok(h.teardown().await, "teardown");
    });
}

// ── console_logs + assert_no_panic with console ────────────────

#[test]
fn assert_no_panic_detects_panic_in_console_logs() {
    common::run_async_test(async {

        let driver = seaglass_test_harness::drivers::mock::MockDriver::new()
            .with_text("clean page text")
            .with_console_logs(vec![seaglass_test_harness::driver::ConsoleEntry {
                level: seaglass_test_harness::driver::ConsoleLevel::Error,
                text: "panicked at 'index out of bounds'".into(),
            }]);
        let h = harness(driver).await;
        let err = h.assert_no_panic().await.unwrap_err();
        assert!(matches!(err, seaglass_test_harness::harness::HarnessError::PanicDetected(_)));
        must_ok(h.teardown().await, "teardown");
    });
}

// ── drag ───────────────────────────────────────────────────────────

#[test]
fn drag_coords_records_mouse_sequence() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new();
        let h = harness(driver.clone()).await;
        must_ok(h.drag_coords(10, 20, 110, 120).await, "drag coords");
        assert_eq!(driver.mouse_downs(), vec![(10, 20)]);
        assert_eq!(driver.mouse_ups(), vec![(110, 120)]);
        // 5 interpolated move steps
        assert_eq!(driver.mouse_moves().len(), 5);
        // Last move should be at the target
        assert_eq!(
            *must_some(driver.mouse_moves().last(), "mouse move"),
            (110, 120)
        );
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn drag_by_test_id_records_sequence() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result(r#"{"x":50,"y":50}"#);
        let h = harness(driver.clone()).await;
        must_ok(h.drag("my-node", 100, 0).await, "drag by test id");
        assert_eq!(driver.mouse_downs(), vec![(50, 50)]);
        assert_eq!(driver.mouse_ups(), vec![(150, 50)]);
        assert_eq!(driver.mouse_moves().len(), 5);
        must_ok(h.teardown().await, "teardown");
    });
}

// ── element_count ────────────────────────────────────────────────

#[test]
fn element_count_returns_count() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result("5");
        let h = harness(driver).await;
        let count = must_ok(h.element_count(".some-class").await, "element count");
        assert_eq!(count, 5);
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn element_count_returns_zero_for_no_matches() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result("0");
        let h = harness(driver).await;
        let count = must_ok(h.element_count(".missing").await, "element count");
        assert_eq!(count, 0);
        must_ok(h.teardown().await, "teardown");
    });
}

// ── element_attribute ───────────────────────────────────────────

#[test]
fn element_attribute_returns_value() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result(r#"{"found":true,"value":"desc"}"#);
        let h = harness(driver).await;
        let val = must_ok(
            h.element_attribute("my-el", "aria-label").await,
            "element attribute",
        );
        assert_eq!(val, Some("desc".to_owned()));
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn element_attribute_returns_none_when_attr_absent() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result(r#"{"found":true,"value":null}"#);
        let h = harness(driver).await;
        let val = must_ok(
            h.element_attribute("my-el", "missing-attr").await,
            "element attribute",
        );
        assert_eq!(val, None);
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn element_attribute_returns_not_found() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result(r#"{"found":false}"#);
        let h = harness(driver).await;
        let err = h.element_attribute("missing", "class").await.unwrap_err();
        assert!(matches!(err, seaglass_test_harness::harness::HarnessError::ElementNotFound { .. }));
        must_ok(h.teardown().await, "teardown");
    });
}

// ── has_class ────────────────────────────────────────────────────

#[test]
fn has_class_returns_true() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result(r#"{"found":true,"has":true}"#);
        let h = harness(driver).await;
        assert!(must_ok(h.has_class("my-el", "active").await, "has class"));
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn has_class_returns_false() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result(r#"{"found":true,"has":false}"#);
        let h = harness(driver).await;
        assert!(!must_ok(h.has_class("my-el", "active").await, "has class"));
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn has_class_returns_not_found() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result(r#"{"found":false}"#);
        let h = harness(driver).await;
        let err = h.has_class("missing", "x").await.unwrap_err();
        assert!(matches!(err, seaglass_test_harness::harness::HarnessError::ElementNotFound { .. }));
        must_ok(h.teardown().await, "teardown");
    });
}

// ── JS escaping adversarial inputs ─────────────────────────────

#[test]
fn click_by_test_id_handles_backticks() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result(r#"{"x":10,"y":20}"#);
        let h = harness(driver.clone()).await;
        must_ok(
            h.click_by_test_id("test`id").await,
            "click by escaped test id",
        );
        assert_eq!(driver.clicks(), vec![(10, 20)]);
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn click_by_test_id_handles_double_quotes() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result(r#"{"x":5,"y":5}"#);
        let h = harness(driver.clone()).await;
        must_ok(
            h.click_by_test_id(r#"test"id"#).await,
            "click by escaped test id",
        );
        assert_eq!(driver.clicks(), vec![(5, 5)]);
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn click_by_test_id_handles_backslashes() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result(r#"{"x":1,"y":2}"#);
        let h = harness(driver.clone()).await;
        must_ok(
            h.click_by_test_id("test\\id").await,
            "click by escaped test id",
        );
        assert_eq!(driver.clicks(), vec![(1, 2)]);
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn click_by_text_handles_injection_attempt() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result(r#"{"x":3,"y":4}"#);
        let h = harness(driver.clone()).await;
        must_ok(
            h.click_by_text("*", r#""}]); alert("xss"#).await,
            "click by escaped text",
        );
        assert_eq!(driver.clicks(), vec![(3, 4)]);
        must_ok(h.teardown().await, "teardown");
    });
}

// ── BrowserTestContext / artifacts ─────────────────────────────
