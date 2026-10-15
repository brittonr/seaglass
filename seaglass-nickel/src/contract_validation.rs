//! Validate transformation parameters against registry metadata.
//!
//! Functional core: checks parameter presence and types without I/O.
//! Uses `TransformationMetadata` from the registry to validate parameter
//! values in a parsed pipeline's JSON representation.

#[cfg(feature = "registry-contracts")]
use seaglass_registry_model::{ParameterType, TransformationMetadata};
#[cfg(feature = "registry-contracts")]
use seaglass_types::plugin_limits::{
    MAX_CONTRACT_OUTPUT_ENTRIES, MAX_PARAMETERS_PER_TRANSFORMATION,
};

/// A single contract violation found during validation.
#[cfg(feature = "registry-contracts")]
#[derive(Debug, Clone)]
pub struct ContractViolation {
    /// Node ID containing the offending transformation.
    pub node_id: String,
    /// Transformation type name.
    pub transformation: String,
    /// Parameter name (empty for missing-params-level errors).
    pub parameter: String,
    /// Human-readable description.
    pub message: String,
}

#[cfg(feature = "registry-contracts")]
impl std::fmt::Display for ContractViolation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.parameter.is_empty() {
            write!(
                f,
                "[{}] {}: {}",
                self.node_id, self.transformation, self.message
            )
        } else {
            write!(
                f,
                "[{}] {}.{}: {}",
                self.node_id, self.transformation, self.parameter, self.message
            )
        }
    }
}

#[cfg(feature = "registry-contracts")]
const USIZE_LIMITS_MATCH_U32: bool = usize::BITS >= u32::BITS;

#[cfg(feature = "registry-contracts")]
fn limit_u32_to_usize(limit: u32) -> usize {
    assert!(
        USIZE_LIMITS_MATCH_U32,
        "usize must be able to hold u32 limits"
    );
    match usize::try_from(limit) {
        Ok(value) => value,
        Err(_) => usize::MAX,
    }
}

#[cfg(feature = "registry-contracts")]
fn max_contract_output_entries_usize() -> usize {
    limit_u32_to_usize(MAX_CONTRACT_OUTPUT_ENTRIES)
}

#[cfg(feature = "registry-contracts")]
fn max_parameters_per_transformation_usize() -> usize {
    limit_u32_to_usize(MAX_PARAMETERS_PER_TRANSFORMATION)
}

#[cfg(feature = "registry-contracts")]
struct ValidationContext<'a> {
    node_id: &'a str,
    type_name: &'a str,
    param_name: &'a str,
}

#[cfg(feature = "registry-contracts")]
struct NumberValidation<'a> {
    context: ValidationContext<'a>,
    value: &'a str,
    min: Option<f64>,
    max: Option<f64>,
}

#[cfg(feature = "registry-contracts")]
struct IntegerValidation<'a> {
    context: ValidationContext<'a>,
    value: &'a str,
    min: Option<i64>,
    max: Option<i64>,
}

#[cfg(feature = "registry-contracts")]
fn push_violation(
    violations: &mut Vec<ContractViolation>,
    context: &ValidationContext<'_>,
    message: String,
) {
    violations.push(ContractViolation {
        node_id: context.node_id.to_string(),
        transformation: context.type_name.to_string(),
        parameter: context.param_name.to_string(),
        message,
    });
}

/// Validate all transformations in a pipeline JSON against registry metadata.
///
/// Returns a list of violations. Empty list means all parameters are valid.
/// Unknown transformation types are silently skipped (they may be plugins).
#[cfg(feature = "registry-contracts")]
pub fn validate_pipeline_contracts(
    pipeline_json: &serde_json::Value,
    metadata: &[TransformationMetadata],
) -> Vec<ContractViolation> {
    assert!(metadata.len() <= max_contract_output_entries_usize());

    let mut violations = Vec::new();
    let nodes = match pipeline_json
        .get("pipeline")
        .and_then(|pipeline| pipeline.as_array())
    {
        Some(nodes) => nodes,
        None => return violations,
    };

    for node in nodes {
        let node_id = node
            .get("id")
            .and_then(|id| id.as_str())
            .unwrap_or("unknown");
        let transforms = match node
            .get("transformations")
            .and_then(|transformations| transformations.as_array())
        {
            Some(transforms) => transforms,
            None => continue,
        };

        for transform in transforms {
            let type_name = match transform.get("type").and_then(|kind| kind.as_str()) {
                Some(type_name) => type_name,
                None => continue,
            };

            let Some(meta) = metadata.iter().find(|meta| meta.name == type_name) else {
                continue;
            };
            validate_transform_params(node_id, type_name, transform, meta, &mut violations);
        }
    }

    violations
}

/// Validate a single transformation's params against its metadata.
#[cfg(feature = "registry-contracts")]
fn validate_transform_params(
    node_id: &str,
    type_name: &str,
    transform: &serde_json::Value,
    meta: &TransformationMetadata,
    violations: &mut Vec<ContractViolation>,
) {
    assert!(meta.parameters.len() <= max_parameters_per_transformation_usize());

    let params = transform.get("params");
    for param_def in &meta.parameters {
        let value = params
            .and_then(|params| params.get(&param_def.name))
            .and_then(|value| value.as_str());

        let context = ValidationContext {
            node_id,
            type_name,
            param_name: &param_def.name,
        };

        if param_def.required && value.is_none() {
            push_violation(
                violations,
                &context,
                format!("required parameter '{}' is missing", param_def.name),
            );
            continue;
        }

        if let Some(value) = value {
            validate_param_type(&context, value, &param_def.param_type, violations);
        }
    }
}

/// Validate a parameter value against its expected type.
#[cfg(feature = "registry-contracts")]
fn validate_param_type(
    context: &ValidationContext<'_>,
    value: &str,
    expected_type: &ParameterType,
    violations: &mut Vec<ContractViolation>,
) {
    match expected_type {
        ParameterType::Number { min, max } => validate_number_param_type(
            &NumberValidation {
                context: ValidationContext {
                    node_id: context.node_id,
                    type_name: context.type_name,
                    param_name: context.param_name,
                },
                value,
                min: *min,
                max: *max,
            },
            violations,
        ),
        ParameterType::Integer { min, max } => validate_integer_param_type(
            &IntegerValidation {
                context: ValidationContext {
                    node_id: context.node_id,
                    type_name: context.type_name,
                    param_name: context.param_name,
                },
                value,
                min: *min,
                max: *max,
            },
            violations,
        ),
        ParameterType::Boolean => validate_boolean_param_type(context, value, violations),
        ParameterType::Regex => validate_regex_param_type(context, value, violations),
        ParameterType::Enum { options } => {
            validate_enum_param_type(context, value, options, violations);
        }
        ParameterType::String | ParameterType::Column | ParameterType::DateFormat => {}
    }
}

#[cfg(feature = "registry-contracts")]
fn validate_number_param_type(
    validation: &NumberValidation<'_>,
    violations: &mut Vec<ContractViolation>,
) {
    match validation.value.parse::<f64>() {
        Ok(number) => {
            if let Some(minimum) = validation.min {
                if number < minimum {
                    push_violation(
                        violations,
                        &validation.context,
                        format!("value {number} is below minimum {minimum}"),
                    );
                }
            }
            if let Some(maximum) = validation.max {
                if number > maximum {
                    push_violation(
                        violations,
                        &validation.context,
                        format!("value {number} exceeds maximum {maximum}"),
                    );
                }
            }
        }
        Err(_) => push_violation(
            violations,
            &validation.context,
            format!("expected a number, got '{}'", validation.value),
        ),
    }
}

#[cfg(feature = "registry-contracts")]
fn validate_integer_param_type(
    validation: &IntegerValidation<'_>,
    violations: &mut Vec<ContractViolation>,
) {
    match validation.value.parse::<i64>() {
        Ok(number) => {
            if let Some(minimum) = validation.min {
                if number < minimum {
                    push_violation(
                        violations,
                        &validation.context,
                        format!("value {number} is below minimum {minimum}"),
                    );
                }
            }
            if let Some(maximum) = validation.max {
                if number > maximum {
                    push_violation(
                        violations,
                        &validation.context,
                        format!("value {number} exceeds maximum {maximum}"),
                    );
                }
            }
        }
        Err(_) => push_violation(
            violations,
            &validation.context,
            format!("expected an integer, got '{}'", validation.value),
        ),
    }
}

#[cfg(feature = "registry-contracts")]
fn validate_boolean_param_type(
    context: &ValidationContext<'_>,
    value: &str,
    violations: &mut Vec<ContractViolation>,
) {
    if !matches!(value, "true" | "false") {
        push_violation(
            violations,
            context,
            format!("expected 'true' or 'false', got '{value}'"),
        );
    }
}

#[cfg(feature = "registry-contracts")]
fn validate_regex_param_type(
    context: &ValidationContext<'_>,
    value: &str,
    violations: &mut Vec<ContractViolation>,
) {
    if regex::Regex::new(value).is_err() {
        push_violation(
            violations,
            context,
            format!("invalid regex pattern: '{value}'"),
        );
    }
}

#[cfg(feature = "registry-contracts")]
fn validate_enum_param_type(
    context: &ValidationContext<'_>,
    value: &str,
    options: &[String],
    violations: &mut Vec<ContractViolation>,
) {
    if !options.iter().any(|option| option == value) {
        push_violation(
            violations,
            context,
            format!(
                "value '{value}' not in allowed values: [{}]",
                options.join(", ")
            ),
        );
    }
}
