#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Read-only smoke tests — text and DOM assertions that don't mutate app state.
//!
//! All tests share a single browser session via `SharedSession`, avoiding
//! the cost of booting WASM for each test.
//!
//! Run with: cargo nextest run -p seaglass-test-harness --run-ignored all

mod common;

async fn session() -> Result<
    &'static seaglass_test_harness::session::SharedSession,
    seaglass_test_harness::harness::HarnessError,
> {
    seaglass_test_harness::session::SharedSession::get().await
}

// ── 1. No WASM panics ──────────────────────────────────────────

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn smoke_no_wasm_panics() {
    common::run_async_test(async {
        let session = common::ok_or_return!(session().await, "shared session");
        common::ok_or_return!(session.assert_no_panic().await, "assert no wasm panic");
    });
}

// ── 2. Page title ───────────────────────────────────────────────

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn smoke_page_title() {
    common::run_async_test(async {
        let session = common::ok_or_return!(session().await, "shared session");
        common::ok_or_return!(
            session.assert_page_title_contains("seaglass").await,
            "page title contains seaglass"
        );
    });
}

// ── 3. Sample data loaded ───────────────────────────────────────

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn smoke_sample_data_rows() {
    common::run_async_test(async {
        let session = common::ok_or_return!(session().await, "shared session");
        common::ok_or_return!(
            session.assert_text_contains("50 rows").await,
            "sample data row count"
        );
    });
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn smoke_sample_data_columns() {
    common::run_async_test(async {
        let session = common::ok_or_return!(session().await, "shared session");
        common::ok_or_return!(
            session.assert_text_contains("8 cols").await,
            "sample data column count"
        );
    });
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn smoke_sample_data_first_row() {
    common::run_async_test(async {
        let session = common::ok_or_return!(session().await, "shared session");
        common::ok_or_return!(
            session.assert_text_contains("Alice Johnson").await,
            "sample data first row"
        );
    });
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn smoke_sample_data_headers() {
    common::run_async_test(async {
        let session = common::ok_or_return!(session().await, "shared session");
        common::ok_or_return!(
            session.assert_text_contains("customer_id").await,
            "sample data headers"
        );
    });
}

// ── 4. Menu bar ─────────────────────────────────────────────────

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn smoke_menu_bar_present() {
    common::run_async_test(async {
        let session = common::ok_or_return!(session().await, "shared session");
        common::ok_or_return!(
            session.assert_test_id_visible("file-menu").await,
            "file menu visible"
        );
    });
}

// ── 5. Panels present ───────────────────────────────────────────

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn smoke_panels_present() {
    common::run_async_test(async {
        let session = common::ok_or_return!(session().await, "shared session");
        common::ok_or_return!(
            session.assert_test_id_visible("validation-panel").await,
            "validation panel visible"
        );
    });
}

// ── 6. Warning-mode validation findings ─────────────────────────

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn smoke_validation_row_warnings() {
    common::run_async_test(async {
        let session = common::ok_or_return!(session().await, "shared session");
        common::ok_or_return!(
            session
                .assert_scoped_text_contains(
                    "[data-testid='validation-panel'] .validation-warning-section",
                    "Age must be between 0 and 120",
                )
                .await,
            "invalid sample ages reported as warnings"
        );
    });
}

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn smoke_validation_aggregate_warnings() {
    common::run_async_test(async {
        let session = common::ok_or_return!(session().await, "shared session");
        common::ok_or_return!(
            session
                .assert_scoped_text_contains(
                    "[data-testid='validation-panel'] .validation-warning-section",
                    "fewer than 15 employees",
                )
                .await,
            "undersized sample departments reported as warnings"
        );
    });
}

// ── 7. Apply button present ─────────────────────────────────────

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn smoke_apply_button_present() {
    common::run_async_test(async {
        let session = common::ok_or_return!(session().await, "shared session");
        common::ok_or_return!(
            session.assert_test_id_visible("apply-button").await,
            "apply button visible"
        );
    });
}

// ── 8. Console health ───────────────────────────────────────────

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn smoke_no_wasm_bindgen_errors() {
    common::run_async_test(async {
        let session = common::ok_or_return!(session().await, "shared session");
        common::ok_or_return!(
            session.assert_text_absent("wasm-bindgen").await,
            "wasm-bindgen absent"
        );
        common::ok_or_return!(
            session.assert_text_absent("RuntimeError").await,
            "RuntimeError absent"
        );
    });
}
