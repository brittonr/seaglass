#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
fn validate_mapping_fields(
    facts: &MappingContractFacts,
    violations: &mut Vec<MappingContractViolation>,
) {
    let mut target_positions = std::collections::BTreeMap::new();
    for mapping in &facts.mappings {
        validate_source_fields(mapping, violations);
        validate_target_field(mapping, &mut target_positions, violations);
        validate_where_clause(mapping, violations);
        validate_output_mode(mapping, violations);
        validate_transformation_params(mapping, violations);
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
fn validate_source_fields(mapping: &MappingFact, violations: &mut Vec<MappingContractViolation>) {
    for source in &mapping.source_fields {
        if source.trim().is_empty() {
            violations.push(MappingContractViolation {
                kind: MappingContractViolationKind::BlankSourceField(source.clone()),
                position: mapping.position,
                field: FIELD_SOURCE_FIELD.to_string(),
            });
        }
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
fn validate_target_field(
    mapping: &MappingFact,
    target_positions: &mut std::collections::BTreeMap<String, usize>,
    violations: &mut Vec<MappingContractViolation>,
) {
    let Some(target_field) = mapping.target_field.as_ref() else {
        return;
    };
    if let Some(first_position) = target_positions.insert(target_field.clone(), mapping.position) {
        violations.push(MappingContractViolation {
            kind: MappingContractViolationKind::DuplicateTargetField {
                target_field: target_field.clone(),
                first_position,
            },
            position: mapping.position,
            field: FIELD_TARGET_FIELD.to_string(),
        });
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
fn validate_where_clause(mapping: &MappingFact, violations: &mut Vec<MappingContractViolation>) {
    if matches!(mapping.where_clause.as_ref(), Some(TextFact::String(where_clause)) if where_clause.trim().is_empty())
    {
        violations.push(MappingContractViolation {
            kind: MappingContractViolationKind::BlankWhereClause,
            position: mapping.position,
            field: FIELD_WHERE_CLAUSE.to_string(),
        });
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
fn validate_output_mode(mapping: &MappingFact, violations: &mut Vec<MappingContractViolation>) {
    let Some(TextFact::String(output_mode)) = mapping.output_mode.as_ref() else {
        return;
    };
    if supported_output_mode(output_mode) {
        return;
    }
    violations.push(MappingContractViolation {
        kind: MappingContractViolationKind::UnsupportedOutputMode(output_mode.clone()),
        position: mapping.position,
        field: FIELD_OUTPUT_MODE.to_string(),
    });
}

fn supported_output_mode(output_mode: &str) -> bool {
    matches!(
        output_mode,
        OUTPUT_MODE_REPLACE
            | OUTPUT_MODE_NEW_COLUMN
            | OUTPUT_MODE_CUSTOM_COLUMN
            | OUTPUT_MODE_REPLACE_CANONICAL
            | OUTPUT_MODE_NEW_COLUMN_CANONICAL
            | OUTPUT_MODE_CUSTOM_COLUMN_CANONICAL
    )
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
fn validate_transformation_params(
    mapping: &MappingFact,
    violations: &mut Vec<MappingContractViolation>,
) {
    let Some(transformation_type) = mapping.transformation_type.as_ref() else {
        return;
    };
    let param_rule = param_rule_for_transform(transformation_type.as_str());
    validate_required_params(
        mapping,
        transformation_type,
        param_rule.required,
        violations,
    );
    validate_allowed_params(mapping, transformation_type, param_rule.allowed, violations);
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn param_rule_for_transform(transformation_type: &str) -> ParamRule {
    match transformation_type {
        TRANSFORM_SUBSTRING => ParamRule {
            required: SUBSTRING_REQUIRED_PARAMS,
            allowed: SUBSTRING_ALLOWED_PARAMS,
        },
        TRANSFORM_ADD_DAYS => ParamRule {
            required: ADD_DAYS_REQUIRED_PARAMS,
            allowed: ADD_DAYS_REQUIRED_PARAMS,
        },
        TRANSFORM_SPLIT => ParamRule {
            required: SPLIT_REQUIRED_PARAMS,
            allowed: SPLIT_ALLOWED_PARAMS,
        },
        TRANSFORM_REGEX_REPLACE => ParamRule {
            required: REGEX_REPLACE_REQUIRED_PARAMS,
            allowed: REGEX_REPLACE_ALLOWED_PARAMS,
        },
        TRANSFORM_VALUE_MAP => ParamRule {
            required: VALUE_MAP_REQUIRED_PARAMS,
            allowed: VALUE_MAP_ALLOWED_PARAMS,
        },
        TRANSFORM_FILL_NULL => ParamRule {
            required: FILL_NULL_REQUIRED_PARAMS,
            allowed: FILL_NULL_REQUIRED_PARAMS,
        },
        TRANSFORM_PARSE_DATE | TRANSFORM_FORMAT_DATE => ParamRule {
            required: DATE_REQUIRED_PARAMS,
            allowed: DATE_ALLOWED_PARAMS,
        },
        TRANSFORM_RENAME_COLUMN => ParamRule {
            required: RENAME_REQUIRED_PARAMS,
            allowed: RENAME_REQUIRED_PARAMS,
        },
        TRANSFORM_CONCATENATE => ParamRule {
            required: NO_PARAM_NAMES,
            allowed: CONCATENATE_ALLOWED_PARAMS,
        },
        TRANSFORM_ROUND => ParamRule {
            required: ROUND_REQUIRED_PARAMS,
            allowed: ROUND_ALLOWED_PARAMS,
        },
        _ => ParamRule {
            required: NO_PARAM_NAMES,
            allowed: NO_PARAM_NAMES,
        },
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
fn validate_required_params(
    mapping: &MappingFact,
    transformation_type: &str,
    required: &[&str],
    violations: &mut Vec<MappingContractViolation>,
) {
    for param in required {
        if mapping.params.contains(*param) {
            continue;
        }
        violations.push(MappingContractViolation {
            kind: MappingContractViolationKind::MissingTransformationParam {
                transformation_type: transformation_type.to_string(),
                param: (*param).to_string(),
            },
            position: mapping.position,
            field: FIELD_PARAMS.to_string(),
        });
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
fn validate_allowed_params(
    mapping: &MappingFact,
    transformation_type: &str,
    allowed: &[&str],
    violations: &mut Vec<MappingContractViolation>,
) {
    for param in &mapping.params {
        if allowed.contains(&param.as_str()) {
            continue;
        }
        violations.push(MappingContractViolation {
            kind: MappingContractViolationKind::UnexpectedTransformationParam {
                transformation_type: transformation_type.to_string(),
                param: param.clone(),
            },
            position: mapping.position,
            field: FIELD_PARAMS.to_string(),
        });
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
fn validate_validation_rules(
    facts: &MappingContractFacts,
    violations: &mut Vec<MappingContractViolation>,
) {
    let target_fields = target_field_set(facts);
    for rule in &facts.validation_rules {
        validate_validation_rule_field(rule, &target_fields, violations);
        validate_regex_validation_rule(rule, violations);
    }
}

fn target_field_set(facts: &MappingContractFacts) -> std::collections::BTreeSet<String> {
    facts
        .mappings
        .iter()
        .filter_map(|mapping| mapping.target_field.clone())
        .collect()
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
fn validate_validation_rule_field(
    rule: &ValidationRuleFact,
    target_fields: &std::collections::BTreeSet<String>,
    violations: &mut Vec<MappingContractViolation>,
) {
    let Some(field) = rule.field.as_ref() else {
        return;
    };
    if target_fields.contains(field) {
        return;
    }
    violations.push(MappingContractViolation {
        kind: MappingContractViolationKind::ValidationRuleMissingField(field.clone()),
        position: rule.position,
        field: FIELD_FIELD.to_string(),
    });
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
fn validate_regex_validation_rule(
    rule: &ValidationRuleFact,
    violations: &mut Vec<MappingContractViolation>,
) {
    if !matches!(rule.rule.as_deref(), Some(VALIDATION_RULE_REGEX)) {
        return;
    }
    if matches!(rule.pattern.as_ref(), Some(TextFact::String(_))) {
        return;
    }
    let field = rule.field.as_deref().unwrap_or(FIELD_FIELD);
    violations.push(MappingContractViolation {
        kind: MappingContractViolationKind::RegexRuleMissingPattern(field.to_string()),
        position: rule.position,
        field: FIELD_PATTERN.to_string(),
    });
}
