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
        tigerstyle::excessive_file_length,
        tigerstyle::path_segment_repetition,
        tigerstyle::function_length,
        tigerstyle::too_many_parameters,
        tigerstyle::assertion_density,
        tigerstyle::renamed_imports,
        tigerstyle::unbounded_collection_growth,
        tigerstyle::ambiguous_params,
        tigerstyle::numeric_units,
        tigerstyle::borrowed_argument_types,
        tigerstyle::fallible_int_fallback,
        tigerstyle::sentinel_fallback,
        tigerstyle::catch_all_on_enum,
        tigerstyle::no_panic,
        tigerstyle::no_unwrap,
        tigerstyle::usize_in_public_api,
        tigerstyle::bool_naming,
        tigerstyle::multi_lock_ordering,
        tigerstyle::raw_arithmetic_overflow,
        tigerstyle::explicit_defaults,
        tigerstyle::compound_assertion,
        tigerstyle::unbounded_loop,
        tigerstyle::drop_must_use,
        tigerstyle::unchecked_division,
        tigerstyle::no_recursion,
        tigerstyle::ignored_result,
        tigerstyle::ambient_clock,
        tigerstyle::unchecked_narrowing,
        tigerstyle::magic_number,
        tigerstyle::module_file_count,
        tigerstyle::clone_then_borrow,
        tigerstyle::compound_condition,
        tigerstyle::platform_dependent_cast,
        reason = "runtime facade API checker intentionally scans source text as a compatibility guard"
    )
)]

use seaglass_runtime::executor_compat::{AuditDigest, ExecutionReceipt, NodeSinkDecision};
use seaglass_runtime::steel_compat::{
    RuntimeSteelDeclaredSchemaIdentity, RuntimeSteelTransformationIdentity,
};
use seaglass_runtime::{
    ExecutionOptions, InMemoryRuntimeRequest, InputSource, NodeSpec, OutputMode, PipelineSpec,
    RuntimeColumn, RuntimeTable, TransformationSpec,
};

const RUNTIME_LIB_SOURCE: &str = include_str!("../src/lib.rs");
const COMPATIBILITY_MARKER: &str = "/// Explicit compatibility exports";
const FORBIDDEN_EXECUTOR_ROOT_EXPORT: &str = "pub use seaglass_pipeline::executor::";
const FORBIDDEN_STEEL_ROOT_EXPORT: &str =
    "pub use seaglass_pipeline::runtime::steel_runtime_adapter::";
const FORBIDDEN_POLARS_ROOT_EXPORT: &str = "pub use polars::";
const ROOT_API_EMPTY_MESSAGE: &str = "runtime root API checker should find no backend leaks";
const TYPE_NAME_EMPTY_MESSAGE: &str = "type name should prove the import path compiles";

#[test]
fn root_runtime_owned_imports_compile_without_backend_types() {
    assert_type_available::<ExecutionOptions>();
    assert_type_available::<InMemoryRuntimeRequest>();
    assert_type_available::<InputSource>();
    assert_type_available::<NodeSpec>();
    assert_type_available::<OutputMode>();
    assert_type_available::<PipelineSpec>();
    assert_type_available::<RuntimeColumn>();
    assert_type_available::<RuntimeTable>();
    assert_type_available::<TransformationSpec>();
}

#[test]
fn explicit_compatibility_imports_compile() {
    assert_type_available::<AuditDigest>();
    assert_type_available::<ExecutionReceipt>();
    assert_type_available::<NodeSinkDecision>();
    assert_type_available::<RuntimeSteelDeclaredSchemaIdentity>();
    assert_type_available::<RuntimeSteelTransformationIdentity>();
}

#[test]
fn crate_root_rejects_executor_steel_and_backend_reexports() {
    let leaks = forbidden_root_exports(RUNTIME_LIB_SOURCE);

    assert_eq!(leaks.len(), 0, "{ROOT_API_EMPTY_MESSAGE}: {leaks:?}");
}

#[test]
fn checker_accepts_compatibility_section_exports() {
    let source = format!(
        "pub use crate::execution::ExecutionOptions;\n{COMPATIBILITY_MARKER}\npub mod executor_compat {{\n    {FORBIDDEN_EXECUTOR_ROOT_EXPORT}{{ExecutionReceipt}};\n}}\n"
    );

    let leaks = forbidden_root_exports(&source);

    assert_eq!(
        leaks.len(),
        0,
        "compat exports should be allowed: {leaks:?}"
    );
}

#[test]
fn checker_rejects_broad_executor_reexport_fixture() {
    let source = format!(
        "pub use crate::execution::ExecutionOptions;\n{FORBIDDEN_EXECUTOR_ROOT_EXPORT}{{ExecutionReceipt}};\n{COMPATIBILITY_MARKER}\npub mod executor_compat {{}}\n"
    );

    let leaks = forbidden_root_exports(&source);

    assert_eq!(leaks, vec![FORBIDDEN_EXECUTOR_ROOT_EXPORT.to_string()]);
}

fn assert_type_available<T>() {
    let type_name = std::any::type_name::<T>();

    assert_ne!(type_name, "", "{TYPE_NAME_EMPTY_MESSAGE}");
}

fn forbidden_root_exports(source: &str) -> Vec<String> {
    let root = root_export_section(source);
    forbidden_patterns()
        .iter()
        .filter(|pattern| root.contains(**pattern))
        .map(|pattern| (*pattern).to_string())
        .collect()
}

fn root_export_section(source: &str) -> &str {
    match source.split_once(COMPATIBILITY_MARKER) {
        Some((root, _compatibility)) => root,
        None => source,
    }
}

fn forbidden_patterns() -> &'static [&'static str] {
    &[
        FORBIDDEN_EXECUTOR_ROOT_EXPORT,
        FORBIDDEN_STEEL_ROOT_EXPORT,
        FORBIDDEN_POLARS_ROOT_EXPORT,
    ]
}
