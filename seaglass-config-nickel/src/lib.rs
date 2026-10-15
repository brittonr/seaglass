#![allow(clippy::module_name_repetitions)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

//! Seaglass-specific Nickel contracts, stdlib, typed evaluators, and config.
//!
//! Generic Nickel evaluation lives in `seaglass-nickel-eval`. This crate owns
//! Seaglass contracts, bundled stdlib imports, typed pipeline/mapping/theme
//! wrappers, app configuration, and optional registry-backed dynamic contracts.

mod admission;
#[cfg(feature = "registry-contracts")]
pub mod checking;
pub mod configuration;
pub mod contracts;
pub mod derivation;
pub mod encoding;
#[cfg(feature = "registry-contracts")]
pub mod generation;
pub mod graphpolicy;
pub mod intake;
pub mod inventory;
pub mod publication;
pub mod recordpolicy;
pub mod resolution;
pub mod runtime;
pub mod scaffolds;
pub mod stdlib;

pub mod templates {
    pub use crate::scaffolds::*;
}

pub mod app_config {
    pub use crate::configuration::*;
}
#[cfg(feature = "registry-contracts")]
pub mod contract_gen {
    pub use crate::generation::*;
}
#[cfg(feature = "registry-contracts")]
pub mod contract_validation {
    pub use crate::checking::*;
}
pub mod evaluator {
    pub use crate::runtime::*;
}
pub mod mapping_contract_invariants {
    pub use crate::recordpolicy::*;
}
pub mod nickel_artifact_customs {
    pub use crate::intake::*;
}
pub mod nickel_export_artifacts {
    pub use crate::publication::*;
}
pub mod pipeline_contract_invariants {
    pub use crate::graphpolicy::*;
}
pub mod rust_derived_contracts {
    pub use crate::derivation::*;
}
pub mod schema_contract_catalog {
    pub use crate::inventory::*;
}
pub mod stdlib_resolver {
    pub use crate::resolution::*;
}
pub mod stdlib_serialize {
    pub use crate::encoding::*;
}

pub use seaglass_nickel_eval::{
    NickelDiagnostic, NickelDiagnosticContext, NickelError, NickelErrorCategory, SourceLocation,
};
#[cfg(feature = "registry-contracts")]
pub use seaglass_registry_model;
#[cfg(feature = "registry-contracts")]
pub use seaglass_types;

pub use evaluator::{
    ContractFile, ContractFileWithPaths, ContractSource, MappingContractFile, MappingContractMode,
    MappingContractSource, PipelineContractFile, PipelineContractMode, PipelineContractSource,
    evaluate_file, evaluate_file_with_contract, evaluate_file_with_contract_and_paths,
    evaluate_keybindings_file, evaluate_keybindings_str, evaluate_mapping_file,
    evaluate_mapping_str, evaluate_mapping_strict_file, evaluate_mapping_strict_str,
    evaluate_mapping_with_mode_file, evaluate_mapping_with_mode_str, evaluate_pipeline_file,
    evaluate_pipeline_file_with_paths, evaluate_pipeline_str, evaluate_pipeline_strict_file,
    evaluate_pipeline_strict_str, evaluate_pipeline_with_mode_file,
    evaluate_pipeline_with_mode_str, evaluate_str, evaluate_theme_file, evaluate_theme_str,
    evaluate_to_json, evaluate_to_json_str, evaluate_with_contract,
    mapping_contract_mode_diagnostic, pipeline_contract_mode_diagnostic,
};
#[cfg(feature = "registry-contracts")]
pub use evaluator::{set_provider_operation_metadata, set_transformation_metadata};
/// Owner boundary for application configuration.
pub mod app_config_owner {
    pub use crate::app_config::{AppConfig, ThemeOverrides, load_app_config};
}

/// Owner boundary for bundled Nickel contract sources.
pub mod contract_owner {
    pub use crate::contracts::{
        APP_CONFIG, COLORS_CONFIG, COMMON, CONFIG_DEFAULTS_CONFIG, DATA_CONSTANTS_CONFIG,
        DIMENSIONS_CONFIG, ERROR_MESSAGES_CONFIG, IO_CONFIG, KEYBINDINGS, MAPPING, PALETTE_CONFIG,
        PIPELINE, REGEX_PATTERNS_CONFIG, SPACING_CONFIG, THEME,
        TRANSFORMATION, UI_CONSTANTS_CONFIG,
    };
    pub use crate::mapping_contract_invariants::{
        MappingContractFacts, MappingContractValidation, MappingContractViolation,
        MappingContractViolationKind, MappingFact, ValidationRuleFact,
        format_mapping_contract_violations, mapping_contract_facts_from_value,
        validate_mapping_contract_facts, validate_mapping_contract_value,
    };
    pub use crate::pipeline_contract_invariants::{
        NodeGraphFact, OrderingIndexFact, PipelineGraphFacts, PipelineGraphValidation,
        PipelineGraphViolation, PipelineGraphViolationKind, TransformNamePolicy,
        format_pipeline_graph_violations, pipeline_graph_facts_from_value,
        validate_pipeline_graph_facts, validate_pipeline_graph_facts_with_policy,
        validate_pipeline_graph_value, validate_pipeline_graph_value_with_policy,
    };
}

/// Owner boundary for Seaglass-specific Nickel evaluation.
pub mod evaluation_owner {
    pub use crate::evaluator::{
        ContractFile, ContractFileWithPaths, ContractSource, MappingContractFile,
        MappingContractMode, MappingContractSource, PipelineContractFile, PipelineContractMode,
        PipelineContractSource, evaluate_file, evaluate_file_with_contract,
        evaluate_file_with_contract_and_paths, evaluate_keybindings_file, evaluate_keybindings_str,
        evaluate_mapping_file, evaluate_mapping_str, evaluate_mapping_strict_file,
        evaluate_mapping_strict_str, evaluate_mapping_with_mode_file,
        evaluate_mapping_with_mode_str, evaluate_pipeline_file, evaluate_pipeline_file_with_paths,
        evaluate_pipeline_str, evaluate_pipeline_strict_file, evaluate_pipeline_strict_str,
        evaluate_pipeline_with_mode_file, evaluate_pipeline_with_mode_str, evaluate_str,
        evaluate_theme_file, evaluate_theme_str, evaluate_to_json, evaluate_to_json_str,
        evaluate_with_contract, mapping_contract_mode_diagnostic,
        pipeline_contract_mode_diagnostic,
    };
    pub use seaglass_nickel_eval::{
        NickelDiagnostic, NickelDiagnosticContext, NickelError, NickelErrorCategory, SourceLocation,
    };
}

/// Owner boundary for bundled stdlib, templates, and import resolution.
pub mod stdlib_template_owner {
    pub use crate::templates::{
        TemplateInfo, TemplateKind, generate_template, list_templates, parse_template_name,
    };
    pub use crate::{stdlib, stdlib_resolver, templates};
}

/// Owner boundary for Nickel serialization.
pub mod serialization_owner {
    pub use crate::stdlib_serialize::{
        mapping_to_nickel_with_stdlib, pipeline_to_nickel_with_stdlib,
    };
    pub use seaglass_nickel_eval::{NickelError, nickel_utils, serialize, to_nickel};
}

/// Owner boundary for Rust-derived Nickel contract code generation.
pub mod codegen_owner {
    pub use crate::rust_derived_contracts::{
        CONTRACT_FAMILIES, ContractDef, ContractFamily, ContractField, DynFieldException,
        FieldContract, NON_CANDIDATE_SURFACES, NonCandidateSurface, contract_family,
        dyn_field_budgets, dyn_field_exception_inventory, generate_contract_family,
        generate_registry_manifest, generated_contract_artifact_path, generated_contract_artifacts,
        non_candidate_surface, validate_dyn_field_budget, validate_dyn_field_exception_inventory,
    };
}

/// Owner boundary for registry-backed metadata setup.
#[cfg(feature = "registry-contracts")]
pub mod registry_metadata_owner {
    pub use crate::evaluator::{set_provider_operation_metadata, set_transformation_metadata};
    pub use seaglass_registry_model::{OperationMetadata, TransformationMetadata};
}

#[cfg(feature = "registry-contracts")]
pub mod contract_generation_owner {
    pub use crate::contract_gen::{
        build_dynamic_pipeline_contract, build_dynamic_pipeline_contract_from_operations,
        generate_all_contracts, generate_operation_contracts, generate_operation_params_contract,
        generate_params_contract, generate_plugin_contract, generate_provider_contracts,
        generate_transformation_validator, operation_contract_source,
        transformation_contract_source,
    };
    pub use crate::contract_validation::{
        ContractViolation, validate_pipeline_contracts, validate_pipeline_contracts_from_operations,
    };
}

pub use admission::{DEFAULT_MAX_NICKEL_SOURCE_DEPTH, validate_nickel_source_depth};
pub use seaglass_nickel_eval::{nickel_utils, serialize, to_nickel};
pub use stdlib_serialize::{mapping_to_nickel_with_stdlib, pipeline_to_nickel_with_stdlib};

#[cfg(test)]
mod owner_surface_tests {
    const EXPECTED_SUM: i64 = 2;
    const MALFORMED_SOURCE: &str = "{ invalid syntax !!!";
    const VALID_GENERIC_SOURCE: &str = "{ value = 1 + 1 }";
    const VALUE_FIELD: &str = "value";

    #[test]
    fn evaluation_owner_matches_root_compatibility_for_valid_source() {
        let owner_value = crate::evaluation_owner::evaluate_to_json_str(VALID_GENERIC_SOURCE)
            .expect("valid Nickel source should evaluate through evaluation owner");
        let root_value = crate::evaluate_to_json_str(VALID_GENERIC_SOURCE)
            .expect("valid Nickel source should evaluate through compatibility root");

        assert_eq!(owner_value[VALUE_FIELD].as_i64(), Some(EXPECTED_SUM));
        assert_eq!(root_value, owner_value);
    }

    #[test]
    fn rejects_malformed_source_with_structured_error() {
        let error = crate::evaluation_owner::evaluate_to_json_str(MALFORMED_SOURCE)
            .expect_err("malformed Nickel source must fail closed");

        assert_structured_evaluation_error(error);
    }

    fn assert_structured_evaluation_error(error: seaglass_nickel_eval::NickelError) {
        match error {
            seaglass_nickel_eval::NickelError::Evaluation { message, .. } => {
                assert!(
                    !message.is_empty(),
                    "evaluation diagnostics must be populated"
                );
            }
            other => {
                assert!(false, "expected evaluation error, got {other:?}");
                std::process::abort();
            }
        }
    }
}
