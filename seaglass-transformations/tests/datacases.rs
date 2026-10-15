#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#[path = "data/agg.rs"]
mod agg;
#[path = "data/fail.rs"]
mod fail;
#[path = "data/meta.rs"]
mod meta;
#[path = "data/ops.rs"]
mod ops;
#[path = "data/support.rs"]
mod support;
