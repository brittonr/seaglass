#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Tests for SQL AST to Polars expression translation.

include!("polarstranslator/parta.rs");
include!("polarstranslator/partb.rs");
include!("polarstranslator/partc.rs");
