#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

const DECLARED_PLUGIN_TRANSFORM: &str = "plugin:acme.NormalizeName";
const DECLARED_CUSTOM_TRANSFORM: &str = "custom:lab.NormalizePostalCode";
const LEGACY_UNKNOWN_TRANSFORM: &str = "PluginOwned";
const TYPO_TRANSFORM: &str = "Trimm";

const VALID_STRICT_PIPELINE: &str = r#"
{
  version = "0.1.0",
  pipeline = [
    {
      id = "node-a",
      name = "Source",
      input_source = "original",
      transformations = [
        { "type" = "Trim", column = "name", index = 0 },
        { "type" = "LowerCase", column = "name", index = 2 },
      ],
      validations = [
        { name = "required", error_message = "required", index = 0 },
      ],
    },
    {
      id = "node-b",
      name = "Derived",
      input_source = "node-a",
      transformations = [{ "type" = "UpperCase", column = "name", index = 0 }],
    },
  ],
}
"#;

fn project_root() -> std::path::PathBuf {
    let mut dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    dir.pop();
    dir
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambiguous_params,
        reason = "bounded fixture helper immediately constructs named request fields"
    )
)]
fn contract_rejects(
    source: &str,
    contract: &str,
    type_name: &str,
) -> seaglass_config_nickel::NickelError {
    match seaglass_config_nickel::evaluator::evaluate_with_contract::<serde_json::Value>(
        seaglass_config_nickel::evaluator::ContractSource {
            source,
            contract,
            type_name,
        },
    ) {
        Ok(value) => {
            assert!(false, "{type_name} should fail but returned {value:?}");
            std::process::abort();
        }
        Err(error) => error,
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambiguous_params,
        reason = "bounded fixture helper immediately constructs named request fields"
    )
)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test fixture construction depends on non-const external or harness APIs"
    )
)]
fn contract_accepts(source: &str, contract: &str, type_name: &str) -> serde_json::Value {
    match seaglass_config_nickel::evaluator::evaluate_with_contract::<serde_json::Value>(
        seaglass_config_nickel::evaluator::ContractSource {
            source,
            contract,
            type_name,
        },
    ) {
        Ok(value) => value,
        Err(error) => {
            assert!(false, "{type_name} should pass: {error}");
            std::process::abort();
        }
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambiguous_params,
        reason = "bounded fixture helper immediately constructs named request fields"
    )
)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test fixture construction depends on non-const external or harness APIs"
    )
)]
fn contract_file_accepts(
    path: &std::path::Path,
    contract: &str,
    type_name: &str,
) -> serde_json::Value {
    match seaglass_config_nickel::evaluator::evaluate_file_with_contract::<serde_json::Value>(
        seaglass_config_nickel::evaluator::ContractFile {
            path,
            contract,
            type_name,
        },
    ) {
        Ok(value) => value,
        Err(error) => {
            assert!(false, "{} should pass {type_name}: {error}", path.display());
            std::process::abort();
        }
    }
}

fn assert_contract_error_mentions(error: seaglass_config_nickel::NickelError, needle: &str) {
    let text = error.to_string();
    assert!(
        text.contains(needle),
        "expected error to contain {needle:?}; got {text}"
    );
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambiguous_params,
        reason = "bounded fixture helper immediately constructs named request fields"
    )
)]
fn strict_pipeline_error(source: &str, context: &str) -> seaglass_config_nickel::NickelError {
    seaglass_config_nickel::evaluator::evaluate_pipeline_strict_str::<serde_json::Value>(source)
        .must_err(context)
}

fn cyclic_pipeline_source() -> &'static str {
    r#"{ version = "0.1.0", pipeline = [
      { id = "node-a", name = "A", input_source = "node-b" },
      { id = "node-b", name = "B", input_source = "node-a" },
    ] }"#
}

struct StrictNegativeFixture {
    family: &'static str,
    source: &'static str,
    expected_diagnostic: &'static str,
}

include!("support/mod.rs");
include!("contractsemantics/first.rs");
include!("contractsemantics/second.rs");
include!("contractsemantics/third.rs");
include!("contractsemantics/fourth.rs");
include!("contractsemantics/fifth.rs");
include!("contractsemantics/sixth.rs");
include!("contractsemantics/seventh.rs");
include!("contractsemantics/eighth.rs");
include!("contractsemantics/ninth.rs");
include!("contractsemantics/tenth.rs");
include!("contractsemantics/eleventh.rs");
