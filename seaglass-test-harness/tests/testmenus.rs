#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Menu bar tests — verify menus open, expose stable items, and dismiss cleanly.
//!
//! Run with: cargo nextest run -p seaglass-test-harness -E 'test(interaction_menu_)' --run-ignored all

mod common;

include!("testmenus/part01.rs");
include!("testmenus/part02.rs");
