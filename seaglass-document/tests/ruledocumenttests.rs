#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![allow(unknown_lints)]
//! Tests for RuleDocument — round-trips, mutations, merge, persistence.

include!("ruledocumenttests/first.rs");
include!("ruledocumenttests/second.rs");
include!("ruledocumenttests/third.rs");
include!("ruledocumenttests/fourth.rs");
include!("ruledocumenttests/fifth.rs");
include!("ruledocumenttests/sixth.rs");
