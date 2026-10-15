#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::non_trait_imports,
        tigerstyle::underscore_in_module_filename,
        reason = "kernel boundary integration test imports concrete no-std contract types"
    )
)]
use seaglass_kernel::pipeline::input::InputSource;

const INPUT_SOURCE_BOUNDARY: &str = include_str!("../src/pipeline/input.rs");
const FORBIDDEN_DEPENDENCIES: &[&str] = &[
    "std::",
    "std::fs",
    "std::process",
    "polars",
    "web_sys",
    "wasm_bindgen",
    "seaglass_runtime",
    "seaglass_document",
    "seaglass_viewmodel",
    "seaglass_web",
];
const VALID_NODE_ID: &str = "node_valid";
const INVALID_NODE_ID: &str = "legacy";
const FORBIDDEN_FIXTURE: &str = "use std::fs;\nuse polars::prelude::*;\n";

#[test]
fn input_source_boundary_has_no_shell_or_backend_imports() {
    let violations = forbidden_dependency_violations(INPUT_SOURCE_BOUNDARY);

    assert!(
        violations.is_empty(),
        "input source boundary imported forbidden dependencies: {violations:?}"
    );
}

#[test]
fn input_source_boundary_preserves_valid_and_invalid_node_facts() {
    let valid = InputSource::Node(VALID_NODE_ID.to_string());
    let invalid = InputSource::Node(INVALID_NODE_ID.to_string());

    assert!(valid.is_valid_node_ref());
    assert!(!invalid.is_valid_node_ref());
}

#[test]
fn forbidden_dependency_guard_rejects_shell_and_backend_fixture() {
    let violations = forbidden_dependency_violations(FORBIDDEN_FIXTURE);

    assert!(violations.contains(&"std::"));
    assert!(violations.contains(&"std::fs"));
    assert!(violations.contains(&"polars"));
}

fn forbidden_dependency_violations(source: &str) -> Vec<&'static str> {
    FORBIDDEN_DEPENDENCIES
        .iter()
        .copied()
        .filter(|needle| source.contains(needle))
        .collect()
}
