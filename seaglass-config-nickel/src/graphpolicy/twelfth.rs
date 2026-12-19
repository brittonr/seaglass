#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
fn validate_state_error_transition_message(
    trace: &NodeStateTraceFact,
    transition: &StateTransitionFact,
    violations: &mut Vec<PipelineGraphViolation>,
) {
    if transition.to != STATE_ERROR {
        if transition.message.is_some() {
            violations.push(violation(
                PipelineGraphViolationKind::UnexpectedStateMessage,
                &trace.node_id,
                FIELD_STATE_MACHINE,
                format!(
                    "state_machine node '{}' transitions[{}] message is only allowed when entering error",
                    trace.node_id, transition.position
                ),
            ));
        }
        return;
    }
    match &transition.message {
        Some(TextFact::String(message)) if !message.trim().is_empty() => {}
        _ => violations.push(violation(
            PipelineGraphViolationKind::MissingStateErrorMessage,
            &trace.node_id,
            FIELD_STATE_MACHINE,
            format!(
                "state_machine node '{}' transitions[{}] to error requires a non-empty message",
                trace.node_id, transition.position
            ),
        )),
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
fn validate_state_trace_dependencies(
    facts: &PipelineGraphFacts,
    final_states: &std::collections::BTreeMap<String, String>,
    violations: &mut Vec<PipelineGraphViolation>,
) {
    for node in &facts.nodes {
        let Some(final_state) = final_states.get(&node.id) else {
            continue;
        };
        if !state_is_success(final_state) {
            continue;
        }
        validate_state_trace_dependency_field(
            node,
            FIELD_INPUT_SOURCE,
            node.input_source.as_ref(),
            final_states,
            violations,
        );
        validate_state_trace_dependency_field(
            node,
            FIELD_JOIN_SOURCE,
            node.join_source.as_ref(),
            final_states,
            violations,
        );
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
fn validate_state_trace_dependency_field(
    node: &NodeGraphFact,
    field: &str,
    source: Option<&SourceGraphFact>,
    final_states: &std::collections::BTreeMap<String, String>,
    violations: &mut Vec<PipelineGraphViolation>,
) {
    let Some(reference) = source.and_then(SourceGraphFact::node_reference) else {
        return;
    };
    let Some(reference_state) = final_states.get(reference) else {
        violations.push(violation(
            PipelineGraphViolationKind::MissingStateDependencyTrace,
            &node.id,
            FIELD_STATE_MACHINE,
            format!(
                "state_machine node '{}' cannot finish successfully without a trace for {field} dependency '{reference}'",
                node.id
            ),
        ));
        return;
    };
    if state_is_success(reference_state) {
        return;
    }
    violations.push(violation(
        PipelineGraphViolationKind::StateDependencyNotSuccessful,
        &node.id,
        FIELD_STATE_MACHINE,
        format!(
            "state_machine node '{}' cannot finish successfully while {field} dependency '{reference}' finishes as '{reference_state}'",
            node.id
        ),
    ));
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn state_is_success(state: &str) -> bool {
    state == STATE_COMPLETED || state == STATE_CACHED
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
fn validate_state_cache_hash_pair(
    trace: &NodeStateTraceFact,
    transition: &StateTransitionFact,
    violations: &mut Vec<PipelineGraphViolation>,
) {
    if transition.has_input_hash == transition.has_output_hash {
        return;
    }
    violations.push(violation(
        PipelineGraphViolationKind::PartialStateCacheHash,
        &trace.node_id,
        FIELD_STATE_MACHINE,
        format!(
            "state_machine node '{}' transitions[{}] must record input_hash and output_hash together",
            trace.node_id, transition.position
        ),
    ));
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
fn validate_state_cache_transition_facts(
    trace: &NodeStateTraceFact,
    transition: &StateTransitionFact,
    violations: &mut Vec<PipelineGraphViolation>,
) {
    if transition.event != EVENT_CACHE_HIT && transition.to != STATE_CACHED {
        return;
    }
    if transition.has_input_hash && transition.has_output_hash {
        return;
    }
    violations.push(violation(
        PipelineGraphViolationKind::MissingStateCacheHash,
        &trace.node_id,
        FIELD_STATE_MACHINE,
        format!(
            "state_machine node '{}' transitions[{}] cache_hit requires input_hash and output_hash",
            trace.node_id, transition.position
        ),
    ));
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
fn validate_state_dirty_transition_fact(
    trace: &NodeStateTraceFact,
    transition: &StateTransitionFact,
    violations: &mut Vec<PipelineGraphViolation>,
) {
    let Some(expected_dirty) = expected_dirty_after_transition(transition) else {
        return;
    };
    if transition.dirty == Some(expected_dirty) {
        return;
    }
    violations.push(violation(
        PipelineGraphViolationKind::StateDirtyMismatch,
        &trace.node_id,
        FIELD_STATE_MACHINE,
        format!(
            "state_machine node '{}' transitions[{}] must record dirty={expected_dirty}",
            trace.node_id, transition.position
        ),
    ));
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"))]
fn expected_dirty_after_transition(transition: &StateTransitionFact) -> Option<bool> {
    match transition.event.as_str() {
        EVENT_COMPLETE | EVENT_CACHE_HIT => Some(false),
        EVENT_MARK_DIRTY => Some(true),
        _ => None,
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "validator appends findings and requires Vec growth authority"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "functional core returns diagnostics while caller-owned tests assert outcomes"))]
fn validate_validation_tags(
    node_id: &str,
    validation: &ValidationSemanticFact,
    violations: &mut Vec<PipelineGraphViolation>,
) {
    let mut seen = std::collections::BTreeSet::new();
    for tag in &validation.tags {
        let TextFact::String(text) = &tag.value else {
            continue;
        };
        if seen.insert(text.as_str()) {
            continue;
        }
        violations.push(violation(
            PipelineGraphViolationKind::DuplicateValidationTag,
            node_id,
            FIELD_VALIDATIONS,
            format!(
                "validations[{}].tags[{}] duplicates tag '{}'",
                validation.position, tag.position, text
            ),
        ));
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambiguous_params,
        reason = "typed violation kind fixes the adjacent node-id and field diagnostic roles"
    )
)]
fn violation(
    kind: PipelineGraphViolationKind,
    node_id: &str,
    field: &str,
    message: String,
) -> PipelineGraphViolation {
    PipelineGraphViolation {
        kind,
        node_id: node_id.to_string(),
        field: field.to_string(),
        message,
    }
}
