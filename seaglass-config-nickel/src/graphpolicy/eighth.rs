#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TransformNameStatus {
    Supported,
    InvalidSyntax,
    InvalidExtensionMarker,
    UnknownUnqualified,
}

struct TransformNameValidation<'a> {
    node_id: &'a str,
    position: usize,
    type_name: &'a str,
    name_policy: &'a TransformNamePolicy,
}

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
        tigerstyle::missing_const_fn,
        reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"
    )
)]
fn validate_transform_name(
    input: TransformNameValidation<'_>,
    violations: &mut Vec<PipelineGraphViolation>,
) {
    let status = classify_transform_name(input.type_name, input.name_policy);
    let suggestion = if status == TransformNameStatus::UnknownUnqualified {
        input.name_policy.closest_known(input.type_name)
    } else {
        None
    };
    let Some(message) =
        transform_name_violation_message(input.position, input.type_name, status, suggestion)
    else {
        return;
    };
    violations.push(violation(
        PipelineGraphViolationKind::UnsupportedTransformName,
        input.node_id,
        FIELD_TRANSFORMATIONS,
        message,
    ));
}

fn classify_transform_name(
    type_name: &str,
    name_policy: &TransformNamePolicy,
) -> TransformNameStatus {
    if !transform_name_has_supported_syntax(type_name) {
        return TransformNameStatus::InvalidSyntax;
    }
    if name_policy.is_known(type_name) || declared_extension_name_is_supported(type_name) {
        return TransformNameStatus::Supported;
    }
    if transform_name_has_declared_extension_prefix(type_name) {
        return TransformNameStatus::InvalidExtensionMarker;
    }
    TransformNameStatus::UnknownUnqualified
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"
    )
)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "closed policy enum must force compile-time semantics for new variants"
    )
)]
fn transform_name_violation_message(
    position: usize,
    type_name: &str,
    status: TransformNameStatus,
    suggestion: Option<&str>,
) -> Option<String> {
    match status {
        TransformNameStatus::Supported => None,
        TransformNameStatus::InvalidSyntax => Some(format!(
            "transformations[{position}].type '{type_name}' must be non-empty and must not contain leading, trailing, or embedded whitespace"
        )),
        TransformNameStatus::InvalidExtensionMarker => Some(format!(
            "transformations[{position}].type '{type_name}' uses a declared extension marker but must be qualified as {DECLARED_EXTENSION_MARKERS}"
        )),
        TransformNameStatus::UnknownUnqualified => Some(format!(
            "transformations[{position}].type '{type_name}' is not a known built-in or registry transform{}; declare extension intent with {DECLARED_EXTENSION_MARKERS}, which the host that owns the extension must register (the CLI registers none)",
            suggestion.map_or_else(String::new, |known| format!(" (did you mean '{known}'?)"))
        )),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"
    )
)]
fn transform_name_has_supported_syntax(type_name: &str) -> bool {
    !type_name.trim().is_empty()
        && type_name.trim() == type_name
        && !type_name.chars().any(char::is_whitespace)
}

fn declared_extension_name_is_supported(type_name: &str) -> bool {
    let Some(body) = declared_extension_body(type_name) else {
        return false;
    };
    let Some((provider, transform)) = body.split_once(DECLARED_EXTENSION_QUALIFIER_SEPARATOR)
    else {
        return false;
    };
    extension_segment_is_supported(provider) && extension_segment_is_supported(transform)
}

fn transform_name_has_declared_extension_prefix(type_name: &str) -> bool {
    type_name.starts_with(DECLARED_EXTENSION_PLUGIN_PREFIX)
        || type_name.starts_with(DECLARED_EXTENSION_CUSTOM_PREFIX)
}

fn declared_extension_body(type_name: &str) -> Option<&str> {
    type_name
        .strip_prefix(DECLARED_EXTENSION_PLUGIN_PREFIX)
        .or_else(|| type_name.strip_prefix(DECLARED_EXTENSION_CUSTOM_PREFIX))
}

fn extension_segment_is_supported(segment: &str) -> bool {
    transform_name_has_supported_syntax(segment)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "validator appends findings and requires Vec growth authority"
    )
)]
fn validate_output_mode(
    node_id: &str,
    position: usize,
    output_mode: &OutputModeFact,
    violations: &mut Vec<PipelineGraphViolation>,
) {
    match output_mode {
        OutputModeFact::CustomColumn(name) if name.trim().is_empty() => violations.push(violation(
            PipelineGraphViolationKind::InvalidCustomOutputColumn,
            node_id,
            FIELD_TRANSFORMATIONS,
            format!("transformations[{position}].output_mode.customcolumn must be non-empty"),
        )),
        OutputModeFact::MissingCustomColumn => violations.push(violation(
            PipelineGraphViolationKind::InvalidCustomOutputColumn,
            node_id,
            FIELD_TRANSFORMATIONS,
            format!("transformations[{position}].output_mode.customcolumn is required"),
        )),
        OutputModeFact::WrongType(kind) => violations.push(violation(
            PipelineGraphViolationKind::InvalidCustomOutputColumn,
            node_id,
            FIELD_TRANSFORMATIONS,
            format!("transformations[{position}].output_mode must be a string or custom-column record, got {kind}"),
        )),
        OutputModeFact::String(_) | OutputModeFact::CustomColumn(_) => {}
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "validator appends findings and requires Vec growth authority"
    )
)]
fn validate_conditional_split_semantics(
    node: &NodeGraphFact,
    violations: &mut Vec<PipelineGraphViolation>,
) {
    let enabled_splits: Vec<&TransformationSemanticFact> = node
        .transformations
        .iter()
        .filter(|transformation| {
            transformation_is_enabled_type(transformation, TRANSFORM_CONDITIONAL_SPLIT)
        })
        .collect();
    if enabled_splits.is_empty() {
        return;
    }

    validate_conditional_split_condition_sources(node, &enabled_splits, violations);
    validate_conditional_split_conditions(node, &enabled_splits, violations);
    validate_conditional_split_count(node, &enabled_splits, violations);
    validate_conditional_split_is_last(node, &enabled_splits, violations);
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "validator appends findings and requires Vec growth authority"
    )
)]
fn validate_conditional_split_condition_sources(
    node: &NodeGraphFact,
    enabled_splits: &[&TransformationSemanticFact],
    violations: &mut Vec<PipelineGraphViolation>,
) {
    for split in enabled_splits {
        if !split.split_condition_fields.has_where_clause
            || !split.split_condition_fields.has_condition
        {
            continue;
        }
        violations.push(violation(
            PipelineGraphViolationKind::AmbiguousConditionalSplitCondition,
            &node.id,
            FIELD_TRANSFORMATIONS,
            format!(
                "node '{}' enabled ConditionalSplit at transformations[{}] must declare only one of params.where_clause or params.condition",
                node.id, split.position
            ),
        ));
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "validator appends findings and requires Vec growth authority"
    )
)]
fn validate_conditional_split_conditions(
    node: &NodeGraphFact,
    enabled_splits: &[&TransformationSemanticFact],
    violations: &mut Vec<PipelineGraphViolation>,
) {
    for split in enabled_splits {
        if split.split_condition_fields.has_where_clause
            && split.split_condition_fields.has_condition
        {
            continue;
        }
        match &split.split_condition {
            Some(TextFact::String(condition)) if !condition.trim().is_empty() => {}
            _ => violations.push(violation(
                PipelineGraphViolationKind::MissingConditionalSplitCondition,
                &node.id,
                FIELD_TRANSFORMATIONS,
                format!(
                    "node '{}' enabled ConditionalSplit at transformations[{}] requires params.where_clause or params.condition",
                    node.id, split.position
                ),
            )),
        }
    }
}
