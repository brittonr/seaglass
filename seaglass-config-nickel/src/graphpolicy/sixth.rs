struct ReferenceFieldValidation<'a> {
    node: &'a NodeGraphFact,
    field: &'a str,
    source: Option<&'a str>,
    node_ids: &'a std::collections::BTreeSet<&'a str>,
    graph: &'a mut std::collections::BTreeMap<String, std::collections::BTreeSet<String>>,
    violations: &'a mut Vec<PipelineGraphViolation>,
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
fn validate_reference_field(input: ReferenceFieldValidation<'_>) {
    let ReferenceFieldValidation {
        node,
        field,
        source,
        node_ids,
        graph,
        violations,
    } = input;
    let Some(reference) = source.and_then(normalized_node_reference) else {
        return;
    };

    if reference == node.id {
        violations.push(violation(
            PipelineGraphViolationKind::SelfReference,
            &node.id,
            field,
            format!("node '{}' cannot reference itself through {field}", node.id),
        ));
        return;
    }

    if !node_ids.contains(reference) {
        violations.push(violation(
            PipelineGraphViolationKind::DanglingReference,
            &node.id,
            field,
            format!(
                "node '{}' {field} references missing node '{reference}'",
                node.id
            ),
        ));
        return;
    }

    graph
        .entry(reference.to_string())
        .or_default()
        .insert(node.id.clone());
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn normalized_node_reference(source: &str) -> Option<&str> {
    match source {
        BUILTIN_INPUT_ORIGINAL | BUILTIN_INPUT_FILE => None,
        other => Some(other.strip_suffix(UNMATCHED_SUFFIX).unwrap_or(other)),
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
fn validate_unmatched_references(
    facts: &PipelineGraphFacts,
    violations: &mut Vec<PipelineGraphViolation>,
) {
    let nodes_by_id: std::collections::BTreeMap<&str, &NodeGraphFact> = facts
        .nodes
        .iter()
        .map(|node| (node.id.as_str(), node))
        .collect();
    for node in &facts.nodes {
        validate_unmatched_reference_field(
            node,
            FIELD_INPUT_SOURCE,
            node.input_source.as_deref(),
            &nodes_by_id,
            violations,
        );
        validate_unmatched_reference_field(
            node,
            FIELD_JOIN_SOURCE,
            node.join_source.as_deref(),
            &nodes_by_id,
            violations,
        );
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
fn validate_unmatched_reference_field(
    node: &NodeGraphFact,
    field: &str,
    source: Option<&str>,
    nodes_by_id: &std::collections::BTreeMap<&str, &NodeGraphFact>,
    violations: &mut Vec<PipelineGraphViolation>,
) {
    let Some(reference) = source.and_then(unmatched_reference) else {
        return;
    };
    let Some(source_node) = nodes_by_id.get(reference) else {
        return;
    };
    if node_has_enabled_conditional_split(source_node) {
        return;
    }
    violations.push(violation(
        PipelineGraphViolationKind::InvalidUnmatchedReference,
        &node.id,
        field,
        format!(
            "node '{}' {field} references unmatched output from '{reference}', but '{reference}' has no enabled ConditionalSplit transform",
            node.id
        ),
    ));
}

fn unmatched_reference(source: &str) -> Option<&str> {
    source.strip_suffix(UNMATCHED_SUFFIX)
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn node_has_enabled_conditional_split(node: &NodeGraphFact) -> bool {
    node.transformations.iter().any(|transformation| {
        transformation.enabled
            && transformation.type_name.as_deref() == Some(TRANSFORM_CONDITIONAL_SPLIT)
    })
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
fn validate_cycles(
    graph: &mut std::collections::BTreeMap<String, std::collections::BTreeSet<String>>,
    violations: &mut Vec<PipelineGraphViolation>,
) {
    let mut indegree = std::collections::BTreeMap::new();
    for node_id in graph.keys() {
        indegree.entry(node_id.clone()).or_insert(0usize);
    }
    for dependents in graph.values() {
        for dependent in dependents {
            let entry = indegree.entry(dependent.clone()).or_insert(0usize);
            *entry = entry.saturating_add(1);
        }
    }

    let mut queue: std::collections::VecDeque<String> = indegree
        .iter()
        .filter_map(|(node_id, count)| {
            if *count == 0 {
                Some(node_id.clone())
            } else {
                None
            }
        })
        .collect();
    let mut visited_count = 0usize;
    while let Some(node_id) = queue.pop_front() {
        visited_count = visited_count.saturating_add(1);
        let dependents = graph.remove(&node_id).unwrap_or_default();
        for dependent in dependents {
            if let Some(count) = indegree.get_mut(&dependent) {
                *count = count.saturating_sub(1);
                if *count == 0 {
                    queue.push_back(dependent);
                }
            }
        }
    }

    if visited_count == indegree.len() {
        return;
    }

    let cycle_node = indegree
        .iter()
        .find_map(|(node_id, count)| {
            if *count > 0 {
                Some(node_id.as_str())
            } else {
                None
            }
        })
        .unwrap_or(NODE_ID_UNKNOWN);
    violations.push(violation(
        PipelineGraphViolationKind::UnsupportedCycle,
        cycle_node,
        FIELD_INPUT_SOURCE,
        format!("unsupported cycle detected near node '{cycle_node}'"),
    ));
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
fn validate_ordering_indices(
    facts: &PipelineGraphFacts,
    violations: &mut Vec<PipelineGraphViolation>,
) {
    for node in &facts.nodes {
        validate_index_family(
            IndexFamilyValidation {
                node_id: &node.id,
                family: FIELD_TRANSFORMATIONS,
                indices: &node.transformation_indices,
            },
            violations,
        );
        validate_index_family(
            IndexFamilyValidation {
                node_id: &node.id,
                family: FIELD_VALIDATIONS,
                indices: &node.validation_indices,
            },
            violations,
        );
    }
}
