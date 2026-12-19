#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#[path = "../../helpers/mod.rs"]
mod helpers;
use helpers::*;

include!("acceptance/part1.rs");
include!("acceptance/part2.rs");
include!("acceptance/part3.rs");
include!("acceptance/part4.rs");
include!("acceptance/part5.rs");
