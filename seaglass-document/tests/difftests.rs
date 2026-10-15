#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Tests for common::diff — pure pipeline diffing logic.

include!("difftests/first.rs");
include!("difftests/second.rs");
