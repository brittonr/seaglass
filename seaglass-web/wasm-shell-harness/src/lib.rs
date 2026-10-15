#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#[path = "../../src/services/browser_shell.rs"]
pub mod browser_shell;
