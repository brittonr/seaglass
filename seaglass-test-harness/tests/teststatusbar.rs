#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Status bar tests — verify row/column count displays show correct values.
//!
//! Run with: cargo nextest run -p seaglass-test-harness -E 'test(smoke_status_)' --run-ignored all

mod common;

async fn session() -> Result<
    &'static seaglass_test_harness::session::SharedSession,
    seaglass_test_harness::harness::HarnessError,
> {
    seaglass_test_harness::session::SharedSession::get().await
}

// ── Row count display ───────────────────────────────────────────

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn smoke_status_row_count() {
    common::run_async_test(async {
        let session = common::ok_or_return!(session().await, "shared session");
        common::ok_or_return!(
            session.assert_test_id_visible("row-count-display").await,
            "row-count display visible"
        );
        common::ok_or_return!(
            session
                .assert_text_in_test_id_contains("row-count-display", "50")
                .await,
            "row-count display contains 50"
        );
    });
}

// ── Column count display ────────────────────────────────────────

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn smoke_status_col_count() {
    common::run_async_test(async {
        let session = common::ok_or_return!(session().await, "shared session");
        common::ok_or_return!(
            session.assert_test_id_visible("col-count-display").await,
            "col-count display visible"
        );

        let result = common::ok_or_return!(
            session.text_by_test_id("col-count-display").await,
            "read col-count display"
        );
        let has_number = result.chars().any(|character| character.is_ascii_digit());
        assert!(
            has_number,
            "col-count-display should show a number, got: {result}"
        );
    });
}
