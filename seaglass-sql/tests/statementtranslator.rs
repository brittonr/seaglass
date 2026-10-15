#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Tests for full SQL SELECT execution against data frames.

include!("statementtranslator/parta.rs");
include!("statementtranslator/partb.rs");
include!("statementtranslator/partc.rs");
include!("statementtranslator/partd.rs");
