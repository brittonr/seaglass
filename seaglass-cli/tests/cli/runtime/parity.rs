#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#[path = "../../helpers/mod.rs"]
mod helpers;
use helpers::*;

include!("parity/part1.rs");
