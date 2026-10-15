#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
fn validate_validation_semantics(
    node: &NodeGraphFact,
    violations: &mut Vec<PipelineGraphViolation>,
) {
    validate_validation_names(node, violations);
    for validation in &node.validations {
        validate_validation_color(&node.id, validation, violations);
        validate_validation_tags(&node.id, validation, violations);
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
fn validate_validation_names(node: &NodeGraphFact, violations: &mut Vec<PipelineGraphViolation>) {
    let mut seen = std::collections::BTreeSet::new();
    for validation in &node.validations {
        let Some(TextFact::String(name)) = &validation.name else {
            continue;
        };
        if seen.insert(name.as_str()) {
            continue;
        }
        violations.push(violation(
            PipelineGraphViolationKind::DuplicateValidationName,
            &node.id,
            FIELD_VALIDATIONS,
            format!(
                "validations[{}].name duplicates validation name '{}' on node '{}'",
                validation.position, name, node.id
            ),
        ));
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
fn validate_validation_color(
    node_id: &str,
    validation: &ValidationSemanticFact,
    violations: &mut Vec<PipelineGraphViolation>,
) {
    let Some(color) = &validation.color else {
        return;
    };
    match color {
        TextFact::String(text) if color_is_hex(text) => {}
        TextFact::String(text) => violations.push(violation(
            PipelineGraphViolationKind::InvalidValidationColor,
            node_id,
            FIELD_VALIDATIONS,
            format!(
                "validations[{}].color must be a #RRGGBB color, got '{text}'",
                validation.position
            ),
        )),
        TextFact::WrongType(kind) => violations.push(violation(
            PipelineGraphViolationKind::InvalidValidationColor,
            node_id,
            FIELD_VALIDATIONS,
            format!(
                "validations[{}].color must be a string, got {kind}",
                validation.position
            ),
        )),
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn color_is_hex(text: &str) -> bool {
    let mut chars = text.chars();
    if chars.next() != Some(COLOR_PREFIX) {
        return false;
    }
    chars.clone().count() == COLOR_HEX_DIGIT_COUNT && chars.all(|ch| ch.is_ascii_hexdigit())
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
fn validate_state_machine(
    facts: &PipelineGraphFacts,
    violations: &mut Vec<PipelineGraphViolation>,
) {
    let Some(state_machine) = &facts.state_machine else {
        return;
    };
    let node_ids: std::collections::BTreeSet<&str> = facts.nodes.iter().map(|node| node.id.as_str()).collect();
    let final_states = state_machine_trace_final_states(state_machine);
    let mut seen_traces = std::collections::BTreeSet::new();
    for trace in &state_machine.node_traces {
        if !node_ids.contains(trace.node_id.as_str()) {
            violations.push(violation(
                PipelineGraphViolationKind::UnknownStateMachineNode,
                &trace.node_id,
                FIELD_STATE_MACHINE,
                format!(
                    "state_machine node trace references missing node '{}'",
                    trace.node_id
                ),
            ));
        }
        if !seen_traces.insert(trace.node_id.as_str()) {
            violations.push(violation(
                PipelineGraphViolationKind::DuplicateStateMachineTrace,
                &trace.node_id,
                FIELD_STATE_MACHINE,
                format!(
                    "state_machine node trace for '{}' is duplicated",
                    trace.node_id
                ),
            ));
        }
        validate_state_trace_sequence(trace, violations);
    }
    validate_state_trace_dependencies(facts, &final_states, violations);
}

fn state_machine_trace_final_states(
    state_machine: &PipelineStateMachineFact,
) -> std::collections::BTreeMap<String, String> {
    state_machine
        .node_traces
        .iter()
        .map(|trace| (trace.node_id.clone(), computed_trace_final_state(trace)))
        .collect()
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn computed_trace_final_state(trace: &NodeStateTraceFact) -> String {
    match trace.transitions.last() {
        Some(transition) => transition.to.clone(),
        None => trace.initial.clone(),
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
fn validate_state_trace_sequence(
    trace: &NodeStateTraceFact,
    violations: &mut Vec<PipelineGraphViolation>,
) {
    let mut current = trace.initial.clone();
    for transition in &trace.transitions {
        if transition.from != current {
            violations.push(violation(
                PipelineGraphViolationKind::StateTransitionMismatch,
                &trace.node_id,
                FIELD_STATE_MACHINE,
                format!(
                    "state_machine node '{}' transitions[{}].from must equal current state '{}', got '{}'",
                    trace.node_id, transition.position, current, transition.from
                ),
            ));
        }
        validate_state_error_transition_message(trace, transition, violations);
        validate_state_cache_hash_pair(trace, transition, violations);
        validate_state_cache_transition_facts(trace, transition, violations);
        validate_state_dirty_transition_fact(trace, transition, violations);
        current = transition.to.clone();
    }
    if let Some(final_state) = &trace.final_state {
        if final_state != &current {
            violations.push(violation(
                PipelineGraphViolationKind::StateFinalMismatch,
                &trace.node_id,
                FIELD_STATE_MACHINE,
                format!(
                    "state_machine node '{}' final state must equal '{}', got '{}'",
                    trace.node_id, current, final_state
                ),
            ));
        }
    }
}
