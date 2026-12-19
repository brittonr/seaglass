#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Property tests for Nickel contract generation.
//!
//! These test the pure `Metadata → String` contract generation functions.
//! The contract_gen module requires the "registry-contracts" feature.
#![cfg(feature = "registry-contracts")]

use hegel::generators::*;
use hegel::TestCase;
use seaglass_config_nickel::contract_gen::{
    build_dynamic_pipeline_contract_from_operations, generate_all_contracts,
    generate_operation_contracts, generate_operation_params_contract, generate_params_contract,
    generate_plugin_contract, generate_provider_contracts, operation_contract_source,
    transformation_contract_source,
};
use seaglass_registry_model::{
    AbiValue, OperationMetadata, ParameterDef, ParameterField, ParameterSchema, ParameterType,
    ParameterValueType, PluginManifest, ProviderAdapterKind, ProviderCapability, ProviderMetadata,
    TableSchemaRef, TransformationMetadata, UiHint,
};

const MAX_PARAM_COUNT: usize = 5;
const MAX_METADATA_COUNT: usize = 5;
const MAX_STRUCT_PARAM_COUNT: usize = 4;

// ── Generators ──────────────────────────────────────────────────────

fn param_type_gen() -> impl hegel::Generator<ParameterType> {
    sampled_from(vec![
        ParameterType::String,
        ParameterType::Boolean,
        ParameterType::Column,
        ParameterType::Regex,
        ParameterType::DateFormat,
        ParameterType::Number {
            min: None,
            max: None,
        },
        ParameterType::Integer {
            min: None,
            max: None,
        },
    ])
}

fn make_param(name: &str, ptype: ParameterType, required: bool) -> ParameterDef {
    ParameterDef {
        name: name.to_string(),
        param_type: ptype,
        description: format!("The {name} parameter"),
        required,
        default_value: None,
        validation: None,
        ui_hint: UiHint::TextField,
    }
}

fn make_metadata(name: &str, params: Vec<ParameterDef>) -> TransformationMetadata {
    let mut meta = TransformationMetadata::new(name, params);
    meta.description = format!("{name} transformation");
    meta
}

fn abi_operation(name: &str) -> OperationMetadata {
    OperationMetadata {
        name: name.to_string(),
        display_name: name.to_string(),
        description: format!("{name} ABI operation"),
        parameter_schema: ParameterSchema {
            fields: vec![
                ParameterField {
                    name: "pattern".to_string(),
                    value_type: ParameterValueType::Regex,
                    required: true,
                    description: "regex pattern".to_string(),
                    default_value: None,
                },
                ParameterField {
                    name: "replacement".to_string(),
                    value_type: ParameterValueType::String,
                    required: false,
                    description: "replacement value".to_string(),
                    default_value: Some(AbiValue::String("x".to_string())),
                },
            ],
            allow_extra: false,
        },
        input_schema: TableSchemaRef::Any,
        output_schema: TableSchemaRef::SameAsInput,
        capabilities: vec![ProviderCapability::PureTransformPlan],
        deterministic: true,
    }
}

fn abi_manifest(operation: OperationMetadata) -> PluginManifest {
    PluginManifest {
        abi_version: seaglass_registry_model::PLUGIN_ABI_VERSION.to_string(),
        provider: ProviderMetadata {
            name: "fixture_provider".to_string(),
            version: "1.0.0".to_string(),
            display_name: "Fixture Provider".to_string(),
            description: "ABI fixture provider".to_string(),
            adapter: ProviderAdapterKind::StaticNative,
            capabilities: vec![ProviderCapability::PureTransformPlan],
        },
        operations: vec![operation],
        source_endpoints: Vec::new(),
        sink_endpoints: Vec::new(),
        transform_endpoints: Vec::new(),
    }
}

// ── Property Tests ──────────────────────────────────────────────────

#[hegel::test]
fn contract_contains_param_names(tc: TestCase) {
    let n = tc.draw(integers::<usize>().min_value(1).max_value(MAX_PARAM_COUNT));
    let mut params = Vec::with_capacity(MAX_PARAM_COUNT);
    for i in 0..n {
        let name = format!("param_{i}");
        let ptype = tc.draw(param_type_gen());
        params.push(make_param(&name, ptype, true));
    }

    let meta = make_metadata("TestTransform", params.clone());
    let contract = generate_params_contract(&meta);

    for param in &params {
        assert!(
            contract.contains(&param.name),
            "contract should contain param name '{}'\ncontract: {contract}",
            param.name
        );
    }
}

#[hegel::test]
fn empty_params_generates_open_record(_tc: TestCase) {
    let meta = make_metadata("EmptyTransform", Vec::new());
    let contract = generate_params_contract(&meta);

    let has_open_record_literal = contract.contains("{ .. }");
    let has_open_record_tail = contract.contains("..");
    if has_open_record_literal {
        assert!(has_open_record_literal);
    } else {
        assert!(
            has_open_record_tail,
            "empty params should produce open record: {contract}"
        );
    }
}

#[hegel::test]
fn all_contracts_contains_all_names(tc: TestCase) {
    let n = tc.draw(
        integers::<usize>()
            .min_value(1)
            .max_value(MAX_METADATA_COUNT),
    );
    let mut metas = Vec::with_capacity(MAX_METADATA_COUNT);
    for i in 0..n {
        let name = format!("Transform{i}");
        let ptype = tc.draw(param_type_gen());
        let params = vec![make_param("value", ptype, true)];
        metas.push(make_metadata(&name, params));
    }

    let combined = generate_all_contracts(&metas);

    for meta in &metas {
        assert!(
            combined.contains(&meta.name),
            "combined contract should contain '{}'",
            meta.name
        );
    }
}

#[hegel::test]
fn empty_metadata_list_produces_empty_record(_tc: TestCase) {
    let combined = generate_all_contracts(&[]);
    assert_eq!(combined, "{}", "empty list should produce empty record");
}

#[hegel::test]
fn lookup_existing_returns_some(tc: TestCase) {
    let ptype = tc.draw(param_type_gen());
    let params = vec![make_param("value", ptype, true)];
    let meta = make_metadata("MyTransform", params);

    let result = transformation_contract_source("MyTransform", &[meta]);
    assert!(
        result.is_some(),
        "existing transform name should return Some"
    );
}

#[hegel::test]
fn lookup_missing_returns_none(tc: TestCase) {
    let name = tc.draw(text().min_size(5).max_size(20));
    let result = transformation_contract_source(&name, &[]);
    assert!(result.is_none(), "missing name should return None");
}

#[hegel::test]
fn optional_param_marked_optional(tc: TestCase) {
    let ptype = tc.draw(param_type_gen());
    let params = vec![make_param("opt_param", ptype, false)];
    let meta = make_metadata("OptTest", params);

    let contract = generate_params_contract(&meta);
    assert!(
        contract.contains("optional"),
        "optional param should have 'optional' annotation: {contract}"
    );
}

#[hegel::test]
fn required_param_not_marked_optional(tc: TestCase) {
    let ptype = tc.draw(param_type_gen());
    let params = vec![make_param("req_param", ptype, true)];
    let meta = make_metadata("ReqTest", params);

    let contract = generate_params_contract(&meta);
    // The word "optional" should not appear for a required-only contract
    // (it may appear in the outer "params | optional" wrapper for empty params,
    // but not for a non-empty params block)
    assert!(
        !contract.contains("optional"),
        "required-only param should not have 'optional': {contract}"
    );
}

#[hegel::test]
fn plugin_contract_contains_plugin_name(tc: TestCase) {
    let plugin_name = tc.draw(sampled_from(vec![
        "my_plugin",
        "data_cleaner",
        "format_converter",
    ]));
    let ptype = tc.draw(param_type_gen());
    let params = vec![make_param("config", ptype, true)];

    let contract = generate_plugin_contract(plugin_name, &params);
    assert!(
        contract.contains(plugin_name),
        "plugin contract should reference plugin name '{plugin_name}'"
    );
}

#[hegel::test]
fn contract_output_is_valid_nickel_structure(tc: TestCase) {
    let n_params = tc.draw(
        integers::<usize>()
            .min_value(0)
            .max_value(MAX_STRUCT_PARAM_COUNT),
    );
    let mut params = Vec::with_capacity(MAX_STRUCT_PARAM_COUNT);
    for i in 0..n_params {
        let ptype = tc.draw(param_type_gen());
        params.push(make_param(&format!("p{i}"), ptype, tc.draw(booleans())));
    }

    let meta = make_metadata("StructTest", params);
    let contract = generate_params_contract(&meta);

    // Basic structural check: braces must balance
    let opens = contract.chars().filter(|&c| c == '{').count();
    let closes = contract.chars().filter(|&c| c == '}').count();
    assert_eq!(
        opens, closes,
        "braces should balance in contract: {contract}"
    );
}

#[test]
fn abi_operation_metadata_drives_nickel_contract_generation() {
    let operation = abi_operation("RegexReplace");
    let manifest = abi_manifest(operation.clone());

    let operation_contract = generate_operation_params_contract(&operation);
    assert!(operation_contract.contains("# Contract for RegexReplace"));
    assert!(operation_contract.contains("pattern | String"));
    assert!(operation_contract.contains("replacement | String | optional"));
    assert!(operation_contract.contains("default = \"x\""));

    let all_contracts = generate_operation_contracts(std::slice::from_ref(&operation));
    assert!(all_contracts.contains("RegexReplace"));
    assert_eq!(all_contracts, generate_provider_contracts(&manifest));

    let looked_up = operation_contract_source("RegexReplace", std::slice::from_ref(&operation));
    assert_eq!(looked_up.as_deref(), Some(operation_contract.as_str()));

    let dynamic = build_dynamic_pipeline_contract_from_operations(
        seaglass_config_nickel::contracts::PIPELINE,
        &[operation],
    );
    assert!(dynamic.contains("RegexReplace"));
    assert!(dynamic.contains("pattern | String | optional"));
}
