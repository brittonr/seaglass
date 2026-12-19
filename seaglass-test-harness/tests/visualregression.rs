#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Visual regression tests — screenshot capture + pixel diff against baselines.
//!
//! Each test gets its own harness since it navigates to different views.
//! Baselines live in `tests/visual/baselines/`.
//!
//! Uses `run_browser_test` for managed lifecycle and `prepare_visual_capture()`
//! for deterministic capture (no fixed sleeps).
//!
//! Run with: cargo nextest run -p seaglass-test-harness -E 'test(visual_)' --run-ignored all

#![allow(unknown_lints)]

mod common;

include!("visualregression/part01.rs");
include!("visualregression/part02.rs");
include!("visualregression/part03.rs");
