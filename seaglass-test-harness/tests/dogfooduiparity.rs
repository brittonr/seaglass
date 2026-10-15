#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

mod common;

include!("dogfooduiparity/part01.rs");
include!("dogfooduiparity/part02.rs");
include!("dogfooduiparity/part03.rs");
