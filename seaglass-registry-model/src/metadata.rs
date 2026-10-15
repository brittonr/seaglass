//! Transformation registry types — metadata, parameters, hints.
//!
//! Pure data definitions. The global registry lives in `seaglass-transformations`,
//! while the shared transformation-definition trait lives here.

mod parts {
    include!("metadata/errors.rs");
    include!("metadata/transform.rs");
    include!("metadata/planner/capabilities.rs");
    include!("metadata/parameters.rs");
    include!("metadata/hints.rs");
    include!("metadata/args.rs");
}

/// Metadata error owner module.
pub mod errors {
    pub use super::parts::{
        validate_parameter_def, validate_unique_transformation_names, RegistryError,
        RegistryModelError,
    };
}

/// Transformation metadata owner module.
pub mod transform {
    pub use super::parts::{
        lookup_transformation_metadata, prepare_transformation_catalog_request,
        sorted_transformation_metadata, sorted_transformation_metadata_by_category,
        validated_transformation_metadata_inventory, ParameterDef, TransformationCatalogRequest,
        TransformationCategory, TransformationMetadata,
    };
}

/// Planner capability metadata owner module.
pub mod planner_capabilities {
    pub use super::parts::{
        builtin_planner_capabilities_for_name, missing_additional_tables_capability_error,
        missing_planner_capability_error, planner_capabilities_for_metadata,
        CrossNodeDependencyCapability, PlannerCapabilities, PlannerStreamingCapability,
        TransformationCapabilityRecord, TransformationCapabilitySnapshot,
    };
}

/// Parameter and validation vocabulary owner module.
pub mod parameters {
    pub use super::parts::{
        Example, ParameterType, ParameterValidation, RegistryColumnType, RegistryOutputMode,
        UiHint, ValidationRule,
    };
}

/// Performance and memory hint owner module.
pub mod hints {
    pub use super::parts::{
        ComputationalComplexity, ExecutionTimeCategory, MemoryHints, MemoryPressure,
        PerformanceHints,
    };
}

/// Transformation argument owner module.
pub mod args {
    pub use super::parts::TransformationArgs;
}

pub use parts::*;

#[cfg(test)]
mod owner_module_tests {
    use super::{parameters, ParameterType};

    #[test]
    fn parameter_owner_module_preserves_compatibility_export() {
        let owner_parameter = parameters::ParameterType::String;
        let compatibility_parameter = ParameterType::String;

        assert_eq!(owner_parameter, compatibility_parameter);
    }

    #[test]
    fn parameter_owner_module_rejects_invalid_ui_hint_json() {
        let parsed = serde_json::from_str::<parameters::UiHint>("\"InvalidHint\"");

        assert!(parsed.is_err());
    }
}
