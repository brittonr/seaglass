#[cfg(feature = "registry-contracts")]
fn clone_context<'a>(context: &ValidationContext<'a>) -> ValidationContext<'a> {
    ValidationContext {
        node_id: context.node_id,
        type_name: context.type_name,
        param_name: context.param_name,
    }
}

#[cfg(feature = "registry-contracts")]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "validator appends findings and requires Vec growth authority"
    )
)]
fn validate_string_param_type(
    context: &ValidationContext<'_>,
    value: &serde_json::Value,
    violations: &mut Vec<ContractViolation>,
) {
    if value.as_str().is_none() {
        push_violation(
            violations,
            context,
            format!("expected a string, got {}", value_type_name(value)),
        );
    }
}

#[cfg(feature = "registry-contracts")]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "validator appends findings and requires Vec growth authority"
    )
)]
fn validate_number_param_type(
    validation: &NumberValidation<'_>,
    violations: &mut Vec<ContractViolation>,
) {
    match numeric_value(validation.value) {
        // `NaN`, `inf`, and an overflowing literal (`1e400`) parse as numbers but poison
        // every value the transformation writes.
        Some(number) if !number.is_finite() => push_violation(
            violations,
            &validation.context,
            "must be finite".to_string(),
        ),
        Some(number) => {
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
        None => push_violation(
            violations,
            &validation.context,
            format!(
                "expected a number, got {}",
                value_type_name(validation.value)
            ),
        ),
    }
}

#[cfg(feature = "registry-contracts")]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "validator appends findings and requires Vec growth authority"
    )
)]
fn validate_integer_param_type(
    validation: &IntegerValidation<'_>,
    violations: &mut Vec<ContractViolation>,
) {
    match integer_value(validation.value) {
        Some(number) => {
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
        None => push_violation(
            violations,
            &validation.context,
            format!(
                "expected an integer, got {}",
                value_type_name(validation.value)
            ),
        ),
    }
}

#[cfg(feature = "registry-contracts")]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "validator appends findings and requires Vec growth authority"
    )
)]
fn validate_boolean_param_type(
    context: &ValidationContext<'_>,
    value: &serde_json::Value,
    violations: &mut Vec<ContractViolation>,
) {
    if value.as_bool().is_some() {
        return;
    }
    if matches!(value.as_str(), Some("true" | "false")) {
        return;
    }
    push_violation(
        violations,
        context,
        format!("expected 'true' or 'false', got {}", value_type_name(value)),
    );
}

#[cfg(feature = "registry-contracts")]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "validator appends findings and requires Vec growth authority"
    )
)]
fn validate_regex_param_type(
    context: &ValidationContext<'_>,
    value: &serde_json::Value,
    violations: &mut Vec<ContractViolation>,
) {
    debug_assert!(!context.node_id.is_empty(), "node id should not be empty");
    debug_assert!(
        !context.param_name.is_empty(),
        "parameter name should not be empty"
    );
    let Some(pattern) = value.as_str() else {
        push_violation(
            violations,
            context,
            format!("expected a regex string, got {}", value_type_name(value)),
        );
        return;
    };
    if pattern.is_empty() {
        push_violation(
            violations,
            context,
            "regex pattern cannot be empty".to_string(),
        );
        return;
    }
    if regex::Regex::new(pattern).is_err() {
        push_violation(
            violations,
            context,
            format!("invalid regex pattern: '{pattern}'"),
        );
    }
}

#[cfg(feature = "registry-contracts")]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "validator appends findings and requires Vec growth authority"
    )
)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "functional core returns diagnostics while caller-owned tests assert outcomes"
    )
)]
fn validate_enum_param_type(
    context: &ValidationContext<'_>,
    value: &serde_json::Value,
    options: &[String],
    violations: &mut Vec<ContractViolation>,
) {
    let Some(text) = value.as_str() else {
        push_violation(
            violations,
            context,
            format!("expected an enum string, got {}", value_type_name(value)),
        );
        return;
    };
    // `JoinKind::from_str_param` lowercases the value and reads `outer`/`full_outer` as
    // `full`; the registry enum lists only the canonical spellings, so the contract must
    // accept what the executor runs.
    let is_join_type = context.type_name == "Join" && context.param_name == "join_type";
    let is_allowed = if is_join_type {
        options
            .iter()
            .any(|option| option.eq_ignore_ascii_case(text))
            || text.eq_ignore_ascii_case("outer")
            || text.eq_ignore_ascii_case("full_outer")
    } else {
        options.iter().any(|option| option == text)
    };
    if !is_allowed {
        push_violation(
            violations,
            context,
            format!(
                "value '{text}' not in allowed values: [{}]",
                options.join(", ")
            ),
        );
    }
}

#[cfg(feature = "registry-contracts")]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "validator appends findings and requires Vec growth authority"
    )
)]
fn validate_array_param_type(
    context: &ValidationContext<'_>,
    value: &serde_json::Value,
    item_type: &seaglass_registry_model::ParameterValueType,
    violations: &mut Vec<ContractViolation>,
) {
    let Some(items) = value.as_array() else {
        push_violation(
            violations,
            context,
            format!("expected an array, got {}", value_type_name(value)),
        );
        return;
    };

    for item in items {
        let item_context = ValidationContext {
            node_id: context.node_id,
            type_name: context.type_name,
            param_name: ARRAY_ITEM_PARAMETER,
        };
        validate_abi_param_type(&item_context, item, item_type, violations);
    }
}
