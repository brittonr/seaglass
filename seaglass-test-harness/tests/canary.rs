#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Canary test — verifies the harness + OMP browser adapter works end-to-end.
//!
//! Uses SharedSession to avoid redundant WASM boots.
//! Run through `scripts/omp-browser-bridge.js` in OMP JavaScript Eval.

mod common;

#[test]
#[ignore = "requires OMP Eval browser rail"]
fn canary_app_loads() {
    common::run_async_test(async {
        let session = common::ok_or_return!(
            seaglass_test_harness::session::SharedSession::get().await,
            "shared session"
        );
        common::ok_or_return!(
            session.assert_test_id_visible("file-menu").await,
            "application file menu should be visible"
        );
    });
}
