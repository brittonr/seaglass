#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

include!("browser-preflight-doctor/part01.rs");
include!("browser-preflight-doctor/part02.rs");
