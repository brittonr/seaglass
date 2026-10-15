#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Unit tests for `WebTestHarness` logic using `MockDriver`.
//!
//! These test the harness orchestration (coordinate parsing, text matching,
//! visual diff routing) without a real browser.

mod common;

include!("harnessunit/part01.rs");
include!("harnessunit/part02.rs");
include!("harnessunit/part03.rs");
include!("harnessunit/part04.rs");
include!("harnessunit/part05.rs");
include!("harnessunit/part06.rs");
include!("harnessunit/part07.rs");
include!("harnessunit/part08.rs");
