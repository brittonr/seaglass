#![allow(clippy::module_name_repetitions)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

//! Compatibility facade for Seaglass Nickel crates.
//!
//! New generic evaluation code lives in `seaglass-nickel-eval`
//! (`seaglass_nickel_eval`). New Seaglass-specific contracts, stdlib, typed
//! evaluators, templates, and app config live in `seaglass-config-nickel`
//! (`seaglass_config_nickel`). The canonical `seaglass-codegen` binary and
//! golden fixtures live in `seaglass-nickel-codegen`. This crate preserves existing
//! `seaglass_nickel::*` import paths while downstream users migrate.

pub use seaglass_config_nickel::{app_config, contracts, evaluator, stdlib, stdlib_resolver};
pub use seaglass_config_nickel::{stdlib_serialize, templates};
pub use seaglass_nickel_eval::{errors, nickel_utils, serialize};

/// Owner boundary for generic Nickel evaluation and serialization.
pub mod eval_owner {
    pub use seaglass_nickel_eval::{
        evaluate_file, evaluate_file_with_contract, evaluate_file_with_contract_and_paths,
        evaluate_file_with_paths, evaluate_str, evaluate_str_with_paths, evaluate_to_json,
        evaluate_to_json_str, evaluate_with_contract, evaluate_with_contract_and_paths,
        nickel_utils, serialize, to_nickel, ContractFile, ContractFileWithPaths, ContractSource,
        ContractSourceWithPaths, NickelDiagnostic, NickelDiagnosticContext, NickelError,
        NickelErrorCategory, SourceLocation,
    };
}

/// Owner boundary for Seaglass-specific Nickel contracts and typed evaluation.
pub mod config_owner {
    pub use seaglass_config_nickel::{
        app_config, contracts, evaluate_file, evaluate_file_with_contract,
        evaluate_file_with_contract_and_paths, evaluate_keybindings_file, evaluate_keybindings_str,
        evaluate_mapping_file, evaluate_mapping_str, evaluate_mapping_strict_file,
        evaluate_mapping_strict_str, evaluate_mapping_with_mode_file,
        evaluate_mapping_with_mode_str, evaluate_pipeline_file, evaluate_pipeline_file_with_paths,
        evaluate_pipeline_str, evaluate_pipeline_strict_file, evaluate_pipeline_strict_str,
        evaluate_str, evaluate_theme_file, evaluate_theme_str, evaluate_to_json,
        evaluate_to_json_str, evaluate_with_contract, evaluator, mapping_to_nickel_with_stdlib,
        pipeline_to_nickel_with_stdlib, stdlib, stdlib_resolver, stdlib_serialize, templates,
        ContractFile, ContractFileWithPaths, ContractSource, MappingContractFile,
        MappingContractMode, MappingContractSource, NickelDiagnostic, NickelDiagnosticContext,
        NickelError, NickelErrorCategory, SourceLocation,
    };
}

/// Owner boundary for bundled stdlib and template materialization.
pub mod stdlib_owner {
    pub use seaglass_config_nickel::{stdlib, stdlib_resolver, stdlib_serialize, templates};
}

/// Owner boundary for Nickel constants code generation.
pub mod codegen_owner {
    pub use seaglass_nickel_codegen::{codegen_engine, run_from_env};
}

/// Compatibility imports retained for existing `seaglass_nickel::*` callers.
pub mod compatibility_owner {
    pub use seaglass_config_nickel::{
        evaluate_file, evaluate_file_with_contract, evaluate_file_with_contract_and_paths,
        evaluate_keybindings_file, evaluate_keybindings_str, evaluate_mapping_file,
        evaluate_mapping_str, evaluate_mapping_strict_file, evaluate_mapping_strict_str,
        evaluate_mapping_with_mode_file, evaluate_mapping_with_mode_str, evaluate_pipeline_file,
        evaluate_pipeline_file_with_paths, evaluate_pipeline_str, evaluate_pipeline_strict_file,
        evaluate_pipeline_strict_str, evaluate_str, evaluate_theme_file, evaluate_theme_str,
        evaluate_to_json, evaluate_to_json_str, evaluate_with_contract,
        mapping_to_nickel_with_stdlib, pipeline_to_nickel_with_stdlib, ContractFile,
        ContractFileWithPaths, ContractSource, MappingContractFile, MappingContractMode,
        MappingContractSource,
    };
    pub use seaglass_nickel_eval::{
        to_nickel, NickelDiagnostic, NickelDiagnosticContext, NickelError, NickelErrorCategory,
        SourceLocation,
    };
}

#[cfg(feature = "registry-contracts")]
pub mod registry_contract_owner {
    pub use seaglass_config_nickel::{
        contract_gen, contract_generation_owner, contract_validation, seaglass_registry_model,
        seaglass_types, set_provider_operation_metadata, set_transformation_metadata,
    };
}

#[cfg(feature = "registry-contracts")]
pub use seaglass_config_nickel::{contract_gen, contract_validation};
#[cfg(feature = "registry-contracts")]
pub use seaglass_config_nickel::{seaglass_registry_model, seaglass_types};

pub use seaglass_nickel_eval::{
    NickelDiagnostic, NickelDiagnosticContext, NickelError, NickelErrorCategory, SourceLocation,
};

pub use seaglass_config_nickel::{
    evaluate_file, evaluate_file_with_contract, evaluate_file_with_contract_and_paths,
    evaluate_keybindings_file, evaluate_keybindings_str, evaluate_mapping_file,
    evaluate_mapping_str, evaluate_mapping_strict_file, evaluate_mapping_strict_str,
    evaluate_mapping_with_mode_file, evaluate_mapping_with_mode_str, evaluate_pipeline_file,
    evaluate_pipeline_file_with_paths, evaluate_pipeline_str, evaluate_pipeline_strict_file,
    evaluate_pipeline_strict_str, evaluate_str, evaluate_theme_file, evaluate_theme_str,
    evaluate_to_json, evaluate_to_json_str, evaluate_with_contract, ContractFile,
    ContractFileWithPaths, ContractSource, MappingContractFile, MappingContractMode,
    MappingContractSource,
};
pub use seaglass_config_nickel::{mapping_to_nickel_with_stdlib, pipeline_to_nickel_with_stdlib};
#[cfg(feature = "registry-contracts")]
pub use seaglass_config_nickel::{set_provider_operation_metadata, set_transformation_metadata};
pub use seaglass_nickel_eval::to_nickel;

#[cfg(all(test, feature = "registry-contracts"))]
mod registry_contract_owner_tests {
    use super::registry_contract_owner::contract_generation_owner;
    use super::seaglass_registry_model::{ParameterDef, ParameterType, TransformationMetadata};

    const NODE_ID: &str = "node-a";
    const PARAM_NAME: &str = "chars";
    const TRANSFORM_NAME: &str = "Trim";

    fn metadata() -> TransformationMetadata {
        TransformationMetadata::new(
            TRANSFORM_NAME,
            vec![ParameterDef::required(PARAM_NAME, ParameterType::String)],
        )
    }

    #[test]
    fn registry_contract_owner_generates_required_param_contract() {
        let contract = contract_generation_owner::generate_params_contract(&metadata());

        assert!(contract.contains(TRANSFORM_NAME));
        assert!(contract.contains(PARAM_NAME));
    }

    #[test]
    fn registry_contract_owner_reports_missing_required_param() {
        let pipeline_json = serde_json::json!({
            "pipeline": [{
                "id": NODE_ID,
                "transformations": [{
                    "type": TRANSFORM_NAME,
                    "column": "name",
                    "params": {}
                }]
            }]
        });

        let violations =
            contract_generation_owner::validate_pipeline_contracts(&pipeline_json, &[metadata()]);

        assert_eq!(violations.len(), 1);
        assert_eq!(violations[0].node_id, NODE_ID);
        assert_eq!(violations[0].parameter, PARAM_NAME);
    }
}

#[cfg(test)]
mod owner_module_tests {
    use super::*;

    const EXPECTED_SUM: i64 = 2;
    const MALFORMED_SOURCE: &str = "{ invalid syntax !!!";
    const SERIALIZED_FIELD: &str = "name";
    const SERIALIZED_VALUE: &str = "validation";
    const VALID_GENERIC_SOURCE: &str = "{ value = 1 + 1 }";
    const VALUE_FIELD: &str = "value";

    #[test]
    fn eval_owner_evaluates_valid_source_through_owner_and_facade() {
        let owner_value = eval_owner::evaluate_to_json_str(VALID_GENERIC_SOURCE)
            .expect("valid Nickel source should evaluate through generic owner");
        let facade_value = compatibility_owner::evaluate_to_json_str(VALID_GENERIC_SOURCE)
            .expect("valid Nickel source should evaluate through compatibility facade");

        assert_eq!(owner_value[VALUE_FIELD].as_i64(), Some(EXPECTED_SUM));
        assert_eq!(facade_value, owner_value);
    }

    #[test]
    fn eval_owner_rejects_malformed_source_with_structured_error() {
        let error = eval_owner::evaluate_to_json_str(MALFORMED_SOURCE)
            .expect_err("malformed Nickel source must fail closed");

        assert_structured_evaluation_error(error);
    }

    #[test]
    fn selected_owner_paths_match_compatibility_facade() {
        let payload = selected_serialization_fixture();
        let owner_serialized = eval_owner::to_nickel(&payload)
            .expect("valid payload should serialize through generic owner");
        let facade_serialized = compatibility_owner::to_nickel(&payload)
            .expect("valid payload should serialize through compatibility facade");
        let owner_value: serde_json::Value = config_owner::evaluate_str(VALID_GENERIC_SOURCE)
            .expect("valid Nickel source should evaluate through config owner");
        let facade_value: serde_json::Value =
            compatibility_owner::evaluate_str(VALID_GENERIC_SOURCE)
                .expect("valid Nickel source should evaluate through compatibility facade");

        assert_eq!(facade_serialized, owner_serialized);
        assert!(owner_serialized.contains(SERIALIZED_FIELD));
        assert_eq!(facade_value, owner_value);
    }

    #[test]
    fn config_owner_and_facade_reject_malformed_source() {
        let owner_error = config_owner::evaluate_str::<serde_json::Value>(MALFORMED_SOURCE)
            .expect_err("config owner must reject malformed Nickel source");
        let facade_error = compatibility_owner::evaluate_str::<serde_json::Value>(MALFORMED_SOURCE)
            .expect_err("compatibility facade must reject malformed Nickel source");

        assert_structured_evaluation_error(owner_error);
        assert_structured_evaluation_error(facade_error);
    }

    fn selected_serialization_fixture() -> serde_json::Value {
        let mut object = serde_json::Map::new();
        object.insert(
            SERIALIZED_FIELD.to_owned(),
            serde_json::Value::String(SERIALIZED_VALUE.to_owned()),
        );
        serde_json::Value::Object(object)
    }

    fn assert_structured_evaluation_error(error: NickelError) {
        match error {
            NickelError::Evaluation { message, .. } => {
                assert!(
                    !message.is_empty(),
                    "evaluation diagnostics must be populated"
                );
            }
            other => panic!("expected evaluation error, got {other:?}"),
        }
    }
}
