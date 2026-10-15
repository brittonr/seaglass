#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
fn validate_node_ids(facts: &PipelineGraphFacts, violations: &mut Vec<PipelineGraphViolation>) {
    let mut seen = std::collections::BTreeSet::new();
    for node in &facts.nodes {
        if node.id.trim().is_empty() || node.id == NODE_ID_UNKNOWN {
            violations.push(violation(
                PipelineGraphViolationKind::EmptyNodeId,
                &node.id,
                FIELD_ID,
                "node id must be non-empty".to_string(),
            ));
            continue;
        }
        validate_node_id_canonical(node, violations);
        validate_node_id_namespace(node, violations);
        if !seen.insert(node.id.as_str()) {
            violations.push(violation(
                PipelineGraphViolationKind::DuplicateNodeId,
                &node.id,
                FIELD_ID,
                format!("duplicate node id '{}'", node.id),
            ));
        }
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
fn validate_node_id_canonical(node: &NodeGraphFact, violations: &mut Vec<PipelineGraphViolation>) {
    if node_id_is_canonical(&node.id) {
        return;
    }
    violations.push(violation(
        PipelineGraphViolationKind::InvalidNodeId,
        &node.id,
        FIELD_ID,
        format!(
            "node id '{}' must not contain whitespace, parent traversal, or path separators",
            node.id
        ),
    ));
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn node_id_is_canonical(node_id: &str) -> bool {
    node_id.trim() == node_id
        && !node_id.chars().any(char::is_whitespace)
        && !node_id.contains(PARENT_TRAVERSAL)
        && !node_id.contains(PATH_SEPARATOR_UNIX)
        && !node_id.contains(PATH_SEPARATOR_WINDOWS)
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
fn validate_node_id_namespace(node: &NodeGraphFact, violations: &mut Vec<PipelineGraphViolation>) {
    match node.id.as_str() {
        BUILTIN_INPUT_ORIGINAL | BUILTIN_INPUT_FILE => violations.push(violation(
            PipelineGraphViolationKind::ReservedNodeId,
            &node.id,
            FIELD_ID,
            format!(
                "node id '{}' is reserved for a built-in input source",
                node.id
            ),
        )),
        id if id.ends_with(UNMATCHED_SUFFIX) => violations.push(violation(
            PipelineGraphViolationKind::AmbiguousUnmatchedNodeId,
            &node.id,
            FIELD_ID,
            format!(
                "node id '{}' must not end with '{UNMATCHED_SUFFIX}' because that suffix denotes unmatched split outputs",
                node.id
            ),
        )),
        _ => {}
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
fn validate_references(facts: &PipelineGraphFacts, violations: &mut Vec<PipelineGraphViolation>) {
    let node_ids: std::collections::BTreeSet<&str> = facts.nodes.iter().map(|node| node.id.as_str()).collect();
    let mut graph = dependency_graph(facts, &node_ids, violations);
    validate_cycles(&mut graph, violations);
    validate_unmatched_references(facts, violations);
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
fn validate_sink_intents(facts: &PipelineGraphFacts, violations: &mut Vec<PipelineGraphViolation>) {
    let node_ids: std::collections::BTreeSet<&str> = facts.nodes.iter().map(|node| node.id.as_str()).collect();
    for sink in &facts.sinks {
        validate_sink_node_reference(sink, &node_ids, violations);
        validate_sink_role_metadata(sink, violations);
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
fn validate_sink_node_reference(
    sink: &SinkIntentFact,
    node_ids: &std::collections::BTreeSet<&str>,
    violations: &mut Vec<PipelineGraphViolation>,
) {
    let Some(node_id) = sink.node_id.as_deref() else {
        return;
    };
    if node_ids.contains(node_id) {
        return;
    }
    violations.push(violation(
        PipelineGraphViolationKind::UnknownSinkNode,
        &sink.id,
        FIELD_NODE_ID,
        format!(
            "sink '{}' node_id references missing pipeline node '{node_id}'",
            sink.id
        ),
    ));
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn validate_sink_role_metadata(
    sink: &SinkIntentFact,
    violations: &mut Vec<PipelineGraphViolation>,
) {
    let Some(metadata) = sink.role_metadata.as_ref() else {
        return;
    };
    push_sink_role_violation_if(
        sink,
        metadata.role.as_deref() != Some(ROLE_SINK),
        SinkField(FIELD_ROLE),
        SinkMessage("sink role metadata must declare role 'sink'"),
        violations,
    );
    push_sink_role_violation_if(
        sink,
        metadata.output_policy.as_deref() != Some(ROLE_OUTPUT_CONSUMES_ROWS),
        SinkField(FIELD_OUTPUT_POLICY),
        SinkMessage("sink role metadata must declare output_policy 'consumes_rows'"),
        violations,
    );
    push_sink_role_violation_if(
        sink,
        metadata.accepted_schema_columns.is_empty(),
        SinkField(FIELD_ACCEPTED_SCHEMA),
        SinkMessage("sink role metadata must expose accepted_schema columns"),
        violations,
    );
    push_sink_role_violation_if(
        sink,
        sink.node_id.as_deref().is_some()
            && metadata.compatibility_node_id.as_deref().is_some()
            && sink.node_id.as_deref() != metadata.compatibility_node_id.as_deref(),
        SinkField(FIELD_COMPATIBILITY_NODE_ID),
        SinkMessage("sink role metadata compatibility_node_id must match sink node_id"),
        violations,
    );
}

struct SinkField<'a>(&'a str);
struct SinkMessage<'a>(&'a str);

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
fn push_sink_role_violation_if(
    sink: &SinkIntentFact,
    condition: bool,
    field: SinkField<'_>,
    message: SinkMessage<'_>,
    violations: &mut Vec<PipelineGraphViolation>,
) {
    if !condition {
        return;
    }
    violations.push(violation(
        PipelineGraphViolationKind::InvalidSinkRoleMetadata,
        &sink.id,
        field.0,
        format!("sink '{}' {}", sink.id, message.0),
    ));
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
fn dependency_graph(
    facts: &PipelineGraphFacts,
    node_ids: &std::collections::BTreeSet<&str>,
    violations: &mut Vec<PipelineGraphViolation>,
) -> std::collections::BTreeMap<String, std::collections::BTreeSet<String>> {
    let mut graph = std::collections::BTreeMap::new();
    for node in &facts.nodes {
        graph.entry(node.id.clone()).or_insert_with(std::collections::BTreeSet::new);
        validate_reference_field(ReferenceFieldValidation {
            node,
            field: FIELD_INPUT_SOURCE,
            source: node.input_source.as_deref(),
            node_ids,
            graph: &mut graph,
            violations,
        });
        validate_reference_field(ReferenceFieldValidation {
            node,
            field: FIELD_JOIN_SOURCE,
            source: node.join_source.as_deref(),
            node_ids,
            graph: &mut graph,
            violations,
        });
    }
    graph
}
