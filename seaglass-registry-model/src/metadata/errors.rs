/// Errors from registry operations.
#[derive(thiserror::Error, Debug, Clone)]
pub enum RegistryError {
    #[error("Registry lock poisoned — a thread panicked while holding the lock")]
    LockPoisoned,

    #[error("Transformation '{name}' not found in registry")]
    TransformationNotFound { name: String },

    #[error("Failed to register transformation '{name}': {reason}")]
    RegistrationFailed { name: String, reason: String },
}

/// Pure metadata validation errors.
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
pub enum RegistryModelError {
    #[error("Duplicate transformation metadata name: {name}")]
    DuplicateTransformationName { name: String },

    #[error("Transformation metadata name cannot be empty")]
    EmptyTransformationName,

    #[error("Unknown transformation metadata name: {name}")]
    UnknownTransformationName { name: String },

    #[error("Missing planner capability '{capability}' for transformation metadata: {name}")]
    MissingPlannerCapability { name: String, capability: String },

    #[error("Invalid planner capability for transformation metadata '{name}': {reason}")]
    InvalidPlannerCapability { name: String, reason: String },

    #[error("Parameter definition name cannot be empty")]
    EmptyParameterName,
}

/// Validate that transformation metadata names are unique and non-empty.
pub fn validate_unique_transformation_names(
    metadata: &[TransformationMetadata],
) -> Result<(), RegistryModelError> {
    let mut seen = std::collections::HashSet::new();
    let empty_name = String::new();

    for definition in metadata {
        let name = definition.name.trim();
        if name.is_empty() {
            return Err(RegistryModelError::DuplicateTransformationName { name: empty_name });
        }
        if !seen.insert(name.to_string()) {
            return Err(RegistryModelError::DuplicateTransformationName {
                name: name.to_string(),
            });
        }
    }

    Ok(())
}

/// Validate a single parameter definition shape.
pub fn validate_parameter_def(definition: &ParameterDef) -> Result<(), RegistryModelError> {
    if definition.name.trim().is_empty() {
        return Err(RegistryModelError::EmptyParameterName);
    }

    Ok(())
}
