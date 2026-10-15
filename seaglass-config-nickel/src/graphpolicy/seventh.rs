struct IndexFamilyValidation<'a> {
    node_id: &'a str,
    family: &'a str,
    indices: &'a [OrderingIndexFact],
}

struct IndexOrderValidation<'a> {
    node_id: &'a str,
    family: &'a str,
    previous: Option<&'a OrderingIndexFact>,
    current: &'a OrderingIndexFact,
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
fn validate_index_family(
    input: IndexFamilyValidation<'_>,
    violations: &mut Vec<PipelineGraphViolation>,
) {
    let IndexFamilyValidation {
        node_id,
        family,
        indices,
    } = input;
    let mut seen = std::collections::BTreeSet::new();
    let mut previous_integer: Option<&OrderingIndexFact> = None;
    for index in indices {
        match &index.value {
            IndexValue::Integer(value) if *value < 0 => violations.push(violation(
                PipelineGraphViolationKind::NegativeIndex,
                node_id,
                family,
                format!("{family}[{}].index must be non-negative", index.position),
            )),
            IndexValue::Integer(value) => {
                if !seen.insert(*value) {
                    violations.push(violation(
                        PipelineGraphViolationKind::DuplicateIndex,
                        node_id,
                        family,
                        format!("{family} index {value} is duplicated on node '{node_id}'"),
                    ));
                }
                validate_index_order(
                    IndexOrderValidation {
                        node_id,
                        family,
                        previous: previous_integer,
                        current: index,
                    },
                    violations,
                );
                previous_integer = Some(index);
            }
            IndexValue::NonInteger(value) => violations.push(violation(
                PipelineGraphViolationKind::FractionalIndex,
                node_id,
                family,
                format!(
                    "{family}[{}].index must be an integer, got {value}",
                    index.position
                ),
            )),
            IndexValue::WrongType(kind) => violations.push(violation(
                PipelineGraphViolationKind::WrongIndexType,
                node_id,
                family,
                format!(
                    "{family}[{}].index must be numeric, got {kind}",
                    index.position
                ),
            )),
        }
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
fn validate_index_order(
    input: IndexOrderValidation<'_>,
    violations: &mut Vec<PipelineGraphViolation>,
) {
    let IndexOrderValidation {
        node_id,
        family,
        previous,
        current,
    } = input;
    let Some(previous) = previous else {
        return;
    };
    let (IndexValue::Integer(previous_value), IndexValue::Integer(current_value)) =
        (&previous.value, &current.value)
    else {
        return;
    };
    if current_value >= previous_value {
        return;
    }
    violations.push(violation(
        PipelineGraphViolationKind::OutOfOrderIndex,
        node_id,
        family,
        format!(
            "{family}[{}].index ({current_value}) must not be less than {family}[{}].index ({previous_value}) on node '{node_id}'",
            current.position, previous.position
        ),
    ));
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
fn validate_semantic_facts(
    facts: &PipelineGraphFacts,
    name_policy: &TransformNamePolicy,
    violations: &mut Vec<PipelineGraphViolation>,
) {
    for node in &facts.nodes {
        validate_transformation_semantics(node, name_policy, violations);
        validate_join_semantics(node, violations);
        validate_validation_semantics(node, violations);
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
fn validate_transformation_semantics(
    node: &NodeGraphFact,
    name_policy: &TransformNamePolicy,
    violations: &mut Vec<PipelineGraphViolation>,
) {
    for transformation in &node.transformations {
        if let Some(type_name) = &transformation.type_name {
            validate_transform_name(
                TransformNameValidation {
                    node_id: &node.id,
                    position: transformation.position,
                    type_name,
                    name_policy,
                },
                violations,
            );
        }
        if let Some(output_mode) = &transformation.output_mode {
            validate_output_mode(&node.id, transformation.position, output_mode, violations);
        }
    }
    validate_filter_semantics(node, violations);
    validate_conditional_split_semantics(node, violations);
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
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

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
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
        1 => {},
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

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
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
        None => {},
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
