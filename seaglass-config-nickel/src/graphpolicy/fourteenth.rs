#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "validator appends findings and requires Vec growth authority"
    )
)]
fn validate_filter_semantics(node: &NodeGraphFact, violations: &mut Vec<PipelineGraphViolation>) {
    for transformation in &node.transformations {
        if !transformation_is_enabled_type(transformation, TRANSFORM_FILTER) {
            continue;
        }
        let source_count = filter_predicate_source_count(&transformation.filter_predicate_fields);
        validate_filter_predicate_sources(node, transformation, source_count, violations);
        if source_count != 1 {
            continue;
        }
        validate_filter_predicate_value(node, transformation, violations);
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "validator appends findings and requires Vec growth authority"
    )
)]
fn validate_filter_predicate_sources(
    node: &NodeGraphFact,
    transformation: &TransformationSemanticFact,
    source_count: usize,
    violations: &mut Vec<PipelineGraphViolation>,
) {
    match source_count {
        0 => violations.push(violation(
            PipelineGraphViolationKind::MissingFilterPredicate,
            &node.id,
            FIELD_TRANSFORMATIONS,
            format!(
                "node '{}' enabled Filter at transformations[{}] requires one predicate source: where_clause, params.where_clause, or params.condition",
                node.id, transformation.position
            ),
        )),
        1 => {}
        _ => violations.push(violation(
            PipelineGraphViolationKind::AmbiguousFilterPredicate,
            &node.id,
            FIELD_TRANSFORMATIONS,
            format!(
                "node '{}' enabled Filter at transformations[{}] must declare only one of where_clause, params.where_clause, or params.condition",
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
fn validate_filter_predicate_value(
    node: &NodeGraphFact,
    transformation: &TransformationSemanticFact,
    violations: &mut Vec<PipelineGraphViolation>,
) {
    match &transformation.filter_predicate {
        Some(TextFact::String(predicate)) if !predicate.trim().is_empty() => {}
        Some(TextFact::String(_)) => violations.push(violation(
            PipelineGraphViolationKind::InvalidFilterPredicate,
            &node.id,
            FIELD_TRANSFORMATIONS,
            format!(
                "node '{}' enabled Filter at transformations[{}] predicate source must be non-empty",
                node.id, transformation.position
            ),
        )),
        Some(TextFact::WrongType(kind)) => violations.push(violation(
            PipelineGraphViolationKind::InvalidFilterPredicate,
            &node.id,
            FIELD_TRANSFORMATIONS,
            format!(
                "node '{}' enabled Filter at transformations[{}] predicate source must be a string, got {kind}",
                node.id, transformation.position
            ),
        )),
        None => {}
    }
}

fn filter_predicate_source_count(fields: &FilterPredicateFields) -> usize {
    [
        fields.has_top_level_where_clause,
        fields.has_params_where_clause,
        fields.has_params_condition,
    ]
    .into_iter()
    .filter(|present| *present)
    .count()
}
