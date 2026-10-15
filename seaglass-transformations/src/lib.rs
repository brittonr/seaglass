#![allow(clippy::module_name_repetitions)]
//! Transformation implementations and registry for Seaglass.
//!
//! Contains all transformation logic: string ops, numeric ops, datetime ops,
//! data ops, regex ops, type ops, and conditional ops. The global registry
//! stores registered transformations for lookup by name.

#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![allow(clippy::module_inception)]
#![allow(clippy::too_many_arguments)]
#![allow(clippy::type_complexity)]

pub mod builtin_inventory;
pub mod catalog_owner;
pub mod error_utils;
pub mod execution;
pub mod factory;
pub mod factory_owner;
pub mod implementations;
pub mod init;
pub mod parameter_validator;
pub mod registry;
pub mod wasm_init;
pub mod wasm_registry;
#[macro_use]
pub mod transformation_macro;

// Registry categories
pub mod data_registry;
pub mod numeric_macro_registry;

/// Metadata and parameter-contract owner imports for transformation catalogs.
pub mod metadata_owner {
    pub use seaglass_registry_model::{
        Example, MemoryHints, MemoryPressure, ParameterDef, ParameterType, ParameterValidation,
        PerformanceHints, RegistryColumnType, RegistryOutputMode, TransformationArgs,
        TransformationCategory, TransformationMetadata, UiHint, ValidationRule,
    };
}

/// Result of registering a batch of transformations.
#[derive(Debug, Clone)]
pub struct RegistrationResult {
    pub registered: Vec<String>,
    pub failed: Vec<(String, String)>,
}

// Re-export commonly used types
pub use metadata_owner::{
    MemoryHints, PerformanceHints, RegistryOutputMode, TransformationArgs, TransformationCategory,
    TransformationMetadata,
};
pub use registry::{OutputMode, ParamValidationError, RegistryError};

#[cfg(test)]
mod planner_capability_inventory_tests {
    use seaglass_registry_model::{
        planner_capabilities_for_metadata, RegistryModelError, TransformationMetadata,
    };

    const UNKNOWN_TRANSFORMATION: &str = "PluginOnlyPlannerGap";

    #[test]
    fn every_named_shared_builtin_is_registered_identically_on_native_and_wasm() {
        use std::collections::BTreeSet;
        use seaglass_types::parsed::TransformationType;

        crate::init::try_init_builtin_transformations().expect("native built-ins initialize");
        let native: BTreeSet<_> = crate::registry::list_transformations()
            .expect("native registry lists")
            .into_iter().map(|metadata| metadata.name).collect();
        let wasm: BTreeSet<_> = crate::wasm_registry::WasmTransformationRegistry::try_with_defaults()
            .expect("WASM built-ins initialize")
            .list().into_iter().map(|metadata| metadata.name).collect();
        let expected: BTreeSet<_> = TransformationType::BUILTINS.iter()
            .filter(|kind| !kind.is_executor_managed() && !kind.is_external())
            .map(|kind| kind.as_str().to_string()).collect();

        assert_eq!(native, expected, "native registry and enum inventory drifted");
        assert_eq!(wasm, expected, "WASM registry and enum inventory drifted");
    }

    #[test]
    fn every_named_builtin_round_trips_through_type_parser() {
        for kind in seaglass_types::parsed::TransformationType::BUILTINS {
            assert_eq!(kind.as_str().parse::<seaglass_types::parsed::TransformationType>().unwrap(), *kind);
        }
    }

    #[test]
    fn planner_capabilities_cover_every_named_type_including_separate_owners() {
        for kind in seaglass_types::parsed::TransformationType::BUILTINS {
            seaglass_registry_model::builtin_planner_capabilities_for_name(kind.as_str())
                .unwrap_or_else(|error| panic!("{} lacks planner capabilities: {error}", kind.as_str()));
        }
    }

    #[test]
    fn missing_capability_fixture_reports_structured_diagnostic() {
        let error = planner_capabilities_for_metadata(&TransformationMetadata::new(
            UNKNOWN_TRANSFORMATION,
            Vec::new(),
        ))
        .expect_err("unknown metadata should fail closed");

        assert!(matches!(
            error,
            RegistryModelError::MissingPlannerCapability { .. }
        ));
        assert!(error.to_string().contains(UNKNOWN_TRANSFORMATION));
    }
}
