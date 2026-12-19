#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "validator appends findings and requires Vec growth authority"
    )
)]
fn validate_conditional_split_count(
    node: &NodeGraphFact,
    enabled_splits: &[&TransformationSemanticFact],
    violations: &mut Vec<PipelineGraphViolation>,
) {
    if enabled_splits.len() <= 1 {
        return;
    }
    violations.push(violation(
        PipelineGraphViolationKind::DuplicateConditionalSplit,
        &node.id,
        FIELD_TRANSFORMATIONS,
        format!(
            "node '{}' has multiple enabled ConditionalSplit transformations",
            node.id
        ),
    ));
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
        tigerstyle::assertion_density,
        reason = "functional core returns diagnostics while caller-owned tests assert outcomes"
    )
)]
fn validate_conditional_split_is_last(
    node: &NodeGraphFact,
    enabled_splits: &[&TransformationSemanticFact],
    violations: &mut Vec<PipelineGraphViolation>,
) {
    let effective_index = |position| {
        node.transformation_indices
            .binary_search_by_key(&position, |fact| fact.position)
            .ok()
            .and_then(|slot| {
                let IndexValue::Integer(index) = node.transformation_indices[slot].value else {
                    return None;
                };
                (index >= 0).then_some(index)
            })
            .unwrap_or(0)
    };
    let Some(last_enabled) = node
        .transformations
        .iter()
        .filter(|transformation| transformation.enabled)
        .max_by_key(|transformation| {
            (
                effective_index(transformation.position),
                transformation.position,
            )
        })
    else {
        return;
    };
    if enabled_splits
        .iter()
        .any(|split| split.position == last_enabled.position)
    {
        return;
    }
    violations.push(violation(
        PipelineGraphViolationKind::ConditionalSplitNotLast,
        &node.id,
        FIELD_TRANSFORMATIONS,
        format!(
            "node '{}' enabled ConditionalSplit must be the final enabled transformation",
            node.id
        ),
    ));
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
        tigerstyle::assertion_density,
        reason = "functional core returns diagnostics while caller-owned tests assert outcomes"
    )
)]
fn validate_join_semantics(node: &NodeGraphFact, violations: &mut Vec<PipelineGraphViolation>) {
    let enabled_count = enabled_transformation_count(node);
    let has_enabled_join = node
        .transformations
        .iter()
        .any(|transformation| transformation_is_enabled_type(transformation, TRANSFORM_JOIN));

    if has_enabled_join {
        validate_join_has_source(node, violations);
        validate_join_is_only_enabled_transform(node, enabled_count, violations);
        validate_join_parameters(node, violations);
        return;
    }

    if node.join_source.is_some() {
        violations.push(violation(
            PipelineGraphViolationKind::UnexpectedJoinSource,
            &node.id,
            FIELD_JOIN_SOURCE,
            format!(
                "node '{}' declares join_source but has no enabled Join transformation",
                node.id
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
fn validate_join_parameters(node: &NodeGraphFact, violations: &mut Vec<PipelineGraphViolation>) {
    for transformation in &node.transformations {
        if !transformation_is_enabled_type(transformation, TRANSFORM_JOIN) {
            continue;
        }
        validate_join_type(node, transformation, violations);
        validate_join_suffix(node, transformation, violations);
        if join_type_is_cross(transformation) {
            validate_cross_join_key_lists(node, transformation, violations);
            continue;
        }
        validate_join_key_lists(node, transformation, violations);
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "validator appends findings and requires Vec growth authority"
    )
)]
fn validate_join_type(
    node: &NodeGraphFact,
    transformation: &TransformationSemanticFact,
    violations: &mut Vec<PipelineGraphViolation>,
) {
    match &transformation.join_params.join_type {
        None => {}
        Some(TextFact::String(join_type)) if join_type_is_allowed(join_type) => {}
        Some(TextFact::String(join_type)) => violations.push(violation(
            PipelineGraphViolationKind::InvalidJoinParameters,
            &node.id,
            FIELD_TRANSFORMATIONS,
            format!(
                "node '{}' Join transformations[{}].params.join_type must be one of inner, left, right, full, outer, full_outer, cross; got '{join_type}'",
                node.id, transformation.position
            ),
        )),
        Some(TextFact::WrongType(kind)) => violations.push(violation(
            PipelineGraphViolationKind::InvalidJoinParameters,
            &node.id,
            FIELD_TRANSFORMATIONS,
            format!(
                "node '{}' Join transformations[{}].params.join_type must be a string, got {kind}",
                node.id, transformation.position
            ),
        )),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "validator appends findings and requires Vec growth authority"
    )
)]
fn validate_join_suffix(
    node: &NodeGraphFact,
    transformation: &TransformationSemanticFact,
    violations: &mut Vec<PipelineGraphViolation>,
) {
    match &transformation.join_params.suffix {
        Some(TextFact::String(suffix)) if suffix.trim().is_empty() => violations.push(violation(
            PipelineGraphViolationKind::InvalidJoinParameters,
            &node.id,
            FIELD_TRANSFORMATIONS,
            format!(
                "node '{}' Join transformations[{}].params.suffix must be non-empty when provided",
                node.id, transformation.position
            ),
        )),
        Some(TextFact::WrongType(kind)) => violations.push(violation(
            PipelineGraphViolationKind::InvalidJoinParameters,
            &node.id,
            FIELD_TRANSFORMATIONS,
            format!(
                "node '{}' Join transformations[{}].params.suffix must be a string, got {kind}",
                node.id, transformation.position
            ),
        )),
        Some(TextFact::String(_)) | None => {}
    }
}

fn join_type_is_allowed(join_type: &str) -> bool {
    matches!(
        join_type,
        JOIN_TYPE_INNER
            | JOIN_TYPE_LEFT
            | JOIN_TYPE_RIGHT
            | JOIN_TYPE_FULL
            | JOIN_TYPE_OUTER
            | JOIN_TYPE_FULL_OUTER
            | JOIN_TYPE_CROSS
    )
}

fn join_type_is_cross(transformation: &TransformationSemanticFact) -> bool {
    matches!(
        &transformation.join_params.join_type,
        Some(TextFact::String(join_type)) if join_type.eq_ignore_ascii_case(JOIN_TYPE_CROSS)
    )
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "validator appends findings and requires Vec growth authority"
    )
)]
fn validate_cross_join_key_lists(
    node: &NodeGraphFact,
    transformation: &TransformationSemanticFact,
    violations: &mut Vec<PipelineGraphViolation>,
) {
    if transformation.join_params.left_on.is_none() && transformation.join_params.right_on.is_none()
    {
        return;
    }
    violations.push(violation(
        PipelineGraphViolationKind::InvalidJoinParameters,
        &node.id,
        FIELD_TRANSFORMATIONS,
        format!(
            "node '{}' Join transformations[{}].params must omit left_on/right_on when join_type is cross",
            node.id, transformation.position
        ),
    ));
}
