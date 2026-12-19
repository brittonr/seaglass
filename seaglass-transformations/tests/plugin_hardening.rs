#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Architectural guard tests for plugin hardening surfaces.

#[test]
fn javascript_template_rejects_oversized_chain_outputs() {
    let source = include_str!("../../plugin-templates/javascript/src/index.js");
    assert!(source.contains("const MAX_CHAIN_LENGTH = 256"));
    assert!(source.contains("commands.length > MAX_CHAIN_LENGTH"));
    assert!(source.contains("status: \"error\""));
}

#[test]
fn python_template_rejects_oversized_chain_outputs() {
    let source = include_str!("../../plugin-templates/python/plugin.py");
    assert!(source.contains("MAX_CHAIN_LENGTH = 256"));
    assert!(source.contains("len(commands) > MAX_CHAIN_LENGTH"));
    assert!(source.contains("\"status\": \"error\""));
}

#[test]
fn nickel_template_documents_and_guards_chain_limit() {
    let source = include_str!("../../plugin-templates/transform_command_schema.ncl");
    assert!(source.contains("let MAX_CHAIN_LENGTH = 256 in"));
    assert!(source.contains("validate_chain = fun commands =>"));
    assert!(source.contains("std.array.length commands <= MAX_CHAIN_LENGTH"));
    assert!(source.contains("build_chain_response = fun commands =>"));
}
