#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! True E2E demo browser spine.
//!
//! Run with:
//!   cargo nextest run -p seaglass-test-harness --test true_e2e_demo --run-ignored all --build-jobs 1

mod common;

include!("truee2edemo/part01.rs");
include!("truee2edemo/part02.rs");
include!("truee2edemo/part03.rs");
