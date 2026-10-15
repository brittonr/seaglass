#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

const DECLARED_PLUGIN_TRANSFORM: &str = "plugin:acme.NormalizeName";
const DECLARED_CUSTOM_TRANSFORM: &str = "custom:lab.NormalizePostalCode";
const LEGACY_UNKNOWN_TRANSFORM: &str = "PluginOwned";
const TYPO_TRANSFORM: &str = "Trimm";
const CONTRACTS_DIR: &str = "seaglass-config-nickel/src/contracts";
const PREDICATE_DRIFT_SELECTED_FILES: &[&str] = &[
    "colors_config.ncl",
    "config_defaults_config.ncl",
    "dimensions_config.ncl",
    "keybindings.ncl",
    "mapping.ncl",
    "palette_config.ncl",
    "pipeline.ncl",
    "theme.ncl",
    "transformation.ncl",
];
const LOCAL_PREDICATE_COPY_MARKERS: &[&str] = &[
    "_NonEmptyString = fun label value =>",
    "NonEmptyString = fun label value =>",
    "_ColorHex = fun label value =>",
    "_RgbTriple = fun label value =>",
    "_CssLength = fun label value =>",
    "_CssLengthList = fun label value =>",
    "_KeyChord = fun label value =>",
    "_FileFormat = fun label value =>",
    "FileFormat = fun label value =>",
    "_OutputMode = fun label value =>",
    "OutputMode = fun label value =>",
    "PositiveInteger = fun label value =>",
    "NonNegativeInteger = fun label value =>",
    "UrlLike = fun label value =>",
];
const SYNTHETIC_DRIFT_FILE: &str = "synthetic.ncl";
const SYNTHETIC_LOCAL_COLOR_COPY: &str = r#"{
  _ColorHex = fun label value => value,
}"#;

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

const COMPATIBILITY_PIPELINE_WITH_LEGACY_EXTRA_FIELD: &str = r#"
{
  version = "legacy",
  pipeline = [
    {
      id = "",
      name = "Legacy",
      input_source = "original",
      validation = { legacy = true },
      transformations = [{ "type" = "Trim", column = "name", index = 1.5, extra = true }],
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

fn contract_source_path(file_name: &str) -> std::path::PathBuf {
    project_root().join(CONTRACTS_DIR).join(file_name)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambiguous_params,
        reason = "bounded fixture helper immediately constructs named request fields"
    )
)]
fn predicate_drift_violations_for_source(file_name: &str, source: &str) -> Vec<String> {
    let mut violations = Vec::with_capacity(LOCAL_PREDICATE_COPY_MARKERS.len());
    for marker in LOCAL_PREDICATE_COPY_MARKERS {
        if source.contains(marker) {
            violations.push(format!(
                "{file_name} contains local predicate copy marker {marker:?}"
            ));
        }
    }
    violations
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "aggregate oracle checks the complete fixture matrix or returned diagnostic set"
    )
)]
fn predicate_drift_violations_for_selected_contracts() -> Vec<String> {
    let violation_slots = PREDICATE_DRIFT_SELECTED_FILES
        .len()
        .saturating_mul(LOCAL_PREDICATE_COPY_MARKERS.len().saturating_add(1));
    let mut violations = Vec::with_capacity(violation_slots);
    for file_name in PREDICATE_DRIFT_SELECTED_FILES {
        let path = contract_source_path(file_name);
        let source = match std::fs::read_to_string(&path) {
            Ok(source) => source,
            Err(error) => {
                assert!(false, "failed to read {}: {error}", path.display());
                std::process::abort();
            }
        };
        if !source.contains("import \"common.ncl\"") {
            violations.push(format!("{file_name} does not import common.ncl"));
        }
        violations.extend(predicate_drift_violations_for_source(file_name, &source));
    }
    violations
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
