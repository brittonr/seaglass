#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Compatibility `seaglass-codegen-compat` entrypoint for the canonical Nickel codegen implementation.

fn main() {
    seaglass_nickel_codegen::run_from_env();
}
