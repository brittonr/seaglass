//! Polars transformation registry compatibility types.
//!
//! Metadata types come from `seaglass-registry-model`; execution traits remain
//! in `seaglass-types` while Polars implementations migrate.

pub type OutputMode = seaglass_registry_model::RegistryOutputMode;
pub use seaglass_registry_model::{
    ComputationalComplexity, Example, ExecutionTimeCategory, MemoryHints, MemoryPressure,
    ParameterDef, ParameterType, ParameterValidation, PerformanceHints, RegistryColumnType,
    RegistryError, RegistryOutputMode, TransformationArgs, TransformationCategory,
    TransformationMetadata, UiHint, ValidationRule,
};
pub use seaglass_types::errors::{ParamValidationError, SchemaError};
pub use seaglass_types::registry::{
    ArcTransformation, BoxedTransformation, TransformationDefinition, TransformationRegistry,
};

/// Lookup function installed by compatibility shells that own global registry state.
pub type TransformationLookup = fn(&str) -> Result<Option<ArcTransformation>, RegistryError>;

static TRANSFORMATION_LOOKUP: std::sync::OnceLock<TransformationLookup> =
    std::sync::OnceLock::new();

/// Install the global transformation lookup used by legacy conditional transforms.
pub fn set_transformation_lookup(lookup: TransformationLookup) {
    match TRANSFORMATION_LOOKUP.set(lookup) {
        Ok(()) => {}
        Err(_existing_lookup) => {
            tracing::debug!("transformation lookup already configured; keeping first registrar");
        }
    }
}

/// Look up a transformation through the installed compatibility registry.
pub fn get_transformation(name: &str) -> Result<Option<ArcTransformation>, RegistryError> {
    let Some(lookup) = TRANSFORMATION_LOOKUP.get() else {
        return Err(RegistryError::RegistrationFailed {
            name: name.to_string(),
            reason: "transformation lookup is not configured".to_string(),
        });
    };

    lookup(name)
}
