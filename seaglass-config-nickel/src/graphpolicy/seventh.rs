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
fn validate_index_family(
    input: IndexFamilyValidation<'_>,
    violations: &mut Vec<PipelineGraphViolation>,
) {
    let IndexFamilyValidation {
        node_id,
        family,
        indices,
    } = input;
    let should_enforce_array_order = family != FIELD_TRANSFORMATIONS;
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
                if should_enforce_array_order {
                    if !seen.insert(*value) {
                        violations.push(violation(
                            PipelineGraphViolationKind::DuplicateIndex,
                            node_id,
                            family,
                            format!(
                                "{family}[{}].index {value} is duplicated on node '{node_id}'; give each rule a distinct index or wrap the list in V.with_indices",
                                index.position
                            ),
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

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "validator appends findings and requires Vec growth authority"
    )
)]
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
    validate_ignored_where_clauses(node, violations);
    validate_conditional_split_semantics(node, violations);
}

/// Only `Filter` reads a top-level `where_clause`. Anywhere else it is ignored and the
/// transformation runs on every row, so an authored pipeline must not carry one. If
/// another transformation starts honoring it, exempt it here and update the "WHERE Clause
/// Support" section of docs/transformations.md.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::borrowed_argument_types,
        reason = "validator appends findings and requires Vec growth authority"
    )
)]
fn validate_ignored_where_clauses(
    node: &NodeGraphFact,
    violations: &mut Vec<PipelineGraphViolation>,
) {
    for transformation in &node.transformations {
        let Some(type_name) = transformation.type_name.as_deref() else {
            continue;
        };
        let has_clause = matches!(
            &transformation.top_level_where_clause,
            Some(TextFact::String(clause)) if !clause.trim().is_empty()
        );
        if !transformation.enabled || type_name == TRANSFORM_FILTER || !has_clause {
            continue;
        }
        violations.push(violation(
            PipelineGraphViolationKind::IgnoredTransformationWhereClause,
            &node.id,
            FIELD_TRANSFORMATIONS,
            format!(
                "node '{}' enabled {type_name} at transformations[{}] has a top-level where_clause, which only Filter reads; {type_name} would run on every row (use ConditionalTransform with params.condition to change only some rows)",
                node.id, transformation.position
            ),
        ));
    }
}
