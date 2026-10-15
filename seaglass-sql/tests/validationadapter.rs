#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Tests for row validation with optional context.

include!("validationadapter/parta.rs");
include!("validationadapter/partb.rs");
include!("validationadapter/partc.rs");
