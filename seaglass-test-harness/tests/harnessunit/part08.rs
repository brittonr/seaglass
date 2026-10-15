#[test]
fn text_by_test_id_returns_empty_for_existing_element_with_no_text() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result(r#"{"found":true,"text":""}"#);
        let h = harness(driver).await;
        let text = must_ok(h.text_by_test_id("empty-el").await, "text by test id");
        assert_eq!(text, "", "element exists but has empty text");
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn text_by_test_id_returns_not_found_when_element_missing() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result(r#"{"found":false}"#);
        let h = harness(driver).await;
        let err = h.text_by_test_id("missing").await.unwrap_err();
        assert!(matches!(err, seaglass_test_harness::harness::HarnessError::ElementNotFound { .. }));
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn text_by_test_id_returns_literal_null_text() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result(r#"{"found":true,"text":"null"}"#);
        let h = harness(driver).await;
        let text = must_ok(h.text_by_test_id("null-text-el").await, "text by test id");
        assert_eq!(
            text, "null",
            "element with literal 'null' text should return it"
        );
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn mock_shared_session_text_by_test_id_empty() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result(r#"{"found":true,"text":""}"#);
        let s = shared_session(driver).await;
        let text = must_ok(s.text_by_test_id("empty-el").await, "text by test id");
        assert_eq!(text, "");
    });
}

#[test]
fn mock_shared_session_assert_text_in_test_id_contains() {
    common::run_async_test(async {
        let driver =
            seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result(r#"{"found":true,"text":"50 rows × 8 cols"}"#);
        let s = shared_session(driver).await;
        must_ok(
            s.assert_text_in_test_id_contains("status-bar", "50 rows")
                .await,
            "assert text in test id contains",
        );
    });
}

#[test]
fn mock_shared_session_assert_text_absent() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_text("all clear");
        let s = shared_session(driver).await;
        must_ok(
            s.assert_text_absent("RuntimeError").await,
            "assert text absent",
        );
    });
}

// ── CSS selector escaping for test IDs ──────────────────────────

#[test]
fn scroll_into_view_handles_quotes_in_test_id() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result("ok");
        let h = harness(driver).await;
        // Test ID with double-quote — the CSS selector must still be valid
        must_ok(
            h.scroll_into_view_by_test_id(r#"my"id"#).await,
            "scroll into view",
        );
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn scroll_into_view_handles_backslash_in_test_id() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result("ok");
        let h = harness(driver).await;
        must_ok(
            h.scroll_into_view_by_test_id("my\\id").await,
            "scroll into view",
        );
        must_ok(h.teardown().await, "teardown");
    });
}

#[test]
fn input_value_handles_quotes_in_test_id() {
    common::run_async_test(async {
        let driver = seaglass_test_harness::drivers::mock::MockDriver::new().with_js_result(r#"{"found":true,"value":"val"}"#);
        let h = harness(driver).await;
        let val = must_ok(
            h.input_value_by_test_id(r#"sel"ect"#).await,
            "input value by test id",
        );
        assert_eq!(val, "val");
        must_ok(h.teardown().await, "teardown");
    });
}

// ── Helpers ─────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TestPngSize {
    width: u32,
    height: u32,
}

/// Create a small solid-color PNG for screenshot tests.
fn make_test_png(size: TestPngSize) -> Vec<u8> {

    let img =
        image::RgbaImage::from_pixel(size.width, size.height, image::Rgba([128, 128, 128, 255]));
    let mut buf = Vec::new();
    must_ok(
        img.write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png),
        "encode test png",
    );
    buf
}
