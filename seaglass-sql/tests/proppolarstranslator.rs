#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

include!("proppolarstranslator/parta.rs");
include!("proppolarstranslator/partb.rs");
