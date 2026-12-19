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

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn all_transformations() -> Vec<(String, BoxedTransformation)> {
        crate::implementations::text::string_transformations()
            .into_iter()
            .chain(crate::implementations::patterns::regex_transformations())
            .chain(crate::implementations::conversion::type_transformations())
            .chain(crate::implementations::rows::data_transformations())
            .chain(crate::implementations::temporal::datetime_transformations())
            .chain(crate::implementations::numbers::numeric_transformations())
            .chain(crate::implementations::branches::conditional_transformations())
            .map(|(name, transformation)| (name.to_string(), transformation))
            .collect()
    }

    fn sample_parameter_value(parameter: &ParameterType) -> String {
        match parameter {
            ParameterType::String => "1".to_string(),
            ParameterType::Number { .. } => "1".to_string(),
            ParameterType::Integer { .. } => "1".to_string(),
            ParameterType::Boolean => "true".to_string(),
            ParameterType::Column => "a".to_string(),
            ParameterType::Regex => "a".to_string(),
            ParameterType::DateFormat => "%Y-%m-%d".to_string(),
            ParameterType::Enum { options } => {
                options.first().cloned().unwrap_or_else(|| "1".to_string())
            }
        }
    }

    #[test]
    fn every_metadata_example_validates() {
        let transformations = all_transformations();

        let mut rejected = Vec::new();
        for (name, transformation) in transformations {
            let metadata = transformation.metadata();
            for (index, example) in metadata.examples.iter().enumerate() {
                if let Err(error) = transformation.validate_params(&example.params) {
                    rejected.push(format!("{name} example {index}: {error}"));
                }
            }
        }

        assert!(
            rejected.is_empty(),
            "metadata examples failed validate_params:\n{}",
            rejected.join("\n")
        );
    }

    #[test]
    fn every_declared_parameter_is_accepted_by_validate_params() {
        let transformations = all_transformations();

        let mut rejected = Vec::new();
        for (name, transformation) in transformations {
            let metadata = transformation.metadata();
            for parameter in metadata.parameters {
                let params = HashMap::from([(
                    parameter.name.clone(),
                    sample_parameter_value(&parameter.param_type),
                )]);
                if let Err(error) = transformation.validate_params(&params) {
                    let message = error.to_string();
                    if message.contains(&parameter.name)
                        && (message.contains("unknown parameter")
                            || message.contains("Unexpected parameters"))
                    {
                        rejected.push(format!("{name}.{}: {message}", parameter.name));
                    }
                }
            }
        }

        assert!(
            rejected.is_empty(),
            "metadata-declared parameters were rejected by validate_params:\n{}",
            rejected.join("\n")
        );
    }
    #[test]
    fn required_metadata_parameters_have_no_defaults() {
        let mut problems = Vec::new();
        for (name, transformation) in all_transformations() {
            for parameter in transformation.metadata().parameters {
                if parameter.required && parameter.default_value.is_some() {
                    problems.push(format!(
                        "{name}.{} is required but also declares a default",
                        parameter.name
                    ));
                }
            }
        }
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }

    #[test]
    fn transformation_names_match_metadata_and_are_unique() {
        let mut seen = std::collections::HashSet::new();
        let mut problems = Vec::new();
        for (key, transformation) in all_transformations() {
            let metadata = transformation.metadata();
            if key != metadata.name {
                problems.push(format!(
                    "registry key '{key}' does not match metadata name '{}'",
                    metadata.name
                ));
            }
            if !seen.insert(metadata.name.clone()) {
                problems.push(format!("duplicate transformation name '{}'", metadata.name));
            }
        }
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }

    #[test]
    fn metadata_defaults_fit_their_declared_parameter_type() {
        let mut problems = Vec::new();
        for (name, transformation) in all_transformations() {
            for parameter in transformation.metadata().parameters {
                let Some(default) = parameter.default_value.as_deref() else {
                    continue;
                };
                let valid = match &parameter.param_type {
                    ParameterType::String
                    | ParameterType::Column
                    | ParameterType::Regex
                    | ParameterType::DateFormat => true,
                    ParameterType::Number { min, max } => default
                        .parse::<f64>()
                        .is_ok_and(|value| {
                            min.is_none_or(|min| value >= min) && max.is_none_or(|max| value <= max)
                        }),
                    ParameterType::Integer { min, max } => default
                        .parse::<i64>()
                        .is_ok_and(|value| {
                            min.is_none_or(|min| value >= min) && max.is_none_or(|max| value <= max)
                        }),
                    ParameterType::Boolean => default.parse::<bool>().is_ok(),
                    ParameterType::Enum { options } => options.iter().any(|option| option == default),
                };
                if !valid {
                    problems.push(format!(
                        "{name}.{} has invalid default '{default}' for {:?}",
                        parameter.name, parameter.param_type
                    ));
                }
            }
        }
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }

}
