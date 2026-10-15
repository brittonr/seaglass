const NODECOMP_SOURCE: &str = include_str!("../src/components/nodecomp.rs");
const NODE_DATA_SERVICE_SOURCE: &str = include_str!("../src/services/node_data_service.rs");
const NODE_LOOKUP_SOURCE: &str = include_str!("../../seaglass-types/src/pipeline/node/lookup.rs");
const FLOW_LOGIC_SOURCE: &str = include_str!("../../seaglass-display-model/src/flow_logic.rs");

const UI_REASON_TERMS: &[&str] = &[
    "NodeConnectionCandidate",
    "get_available_input_source_candidates",
    "get_available_join_source_candidates",
    "SourceOptionView",
    "disabled: !source.available",
    "data-rejection-reason",
    "reason.code()",
    "source.rejection_text",
];
const CANVAS_CANDIDATE_TERMS: &[&str] = &[
    "cycle_connect_candidate",
    "connection_candidate_from_input_source",
    "cycle_candidate_skips_targets_that_would_create_cycle",
];
const CORE_REASON_TERMS: &[&str] = &[
    "pub enum NodeConnectionRejectionReason",
    "self_connection",
    "missing_source",
    "missing_target",
    "would_create_cycle",
    "pub fn input_source_candidates_from_nodes",
    "pub fn connection_candidate_from_input_source",
];
const BROKEN_UI_SAMPLE: &str = r#"
fn NodeSourceSelector(options: Vec<NodeSourceOption>) {
    rsx! { select { option { "source" } } }
}
"#;

#[test]
fn node_source_selectors_render_candidate_reason_metadata() {
    assert_required_terms_present(NODECOMP_SOURCE, UI_REASON_TERMS);
    assert_required_terms_present(NODE_DATA_SERVICE_SOURCE, &UI_REASON_TERMS[..3]);
    assert_required_terms_present(NODE_LOOKUP_SOURCE, CORE_REASON_TERMS);
    assert_required_terms_present(FLOW_LOGIC_SOURCE, CANVAS_CANDIDATE_TERMS);
}

#[test]
fn connection_candidate_ui_contract_rejects_plain_index_options() {
    let missing_ui_terms = missing_terms(BROKEN_UI_SAMPLE, UI_REASON_TERMS);
    let missing_core_terms = missing_terms(BROKEN_UI_SAMPLE, CORE_REASON_TERMS);
    let missing_canvas_terms = missing_terms(BROKEN_UI_SAMPLE, CANVAS_CANDIDATE_TERMS);

    assert!(!missing_ui_terms.is_empty());
    assert!(!missing_core_terms.is_empty());
    assert!(!missing_canvas_terms.is_empty());
}

fn assert_required_terms_present(source: &str, terms: &[&str]) {
    let missing = missing_terms(source, terms);
    assert!(
        missing.is_empty(),
        "connection candidate UI contract is missing terms: {missing:?}"
    );
}

fn missing_terms<'a>(source: &str, terms: &'a [&'a str]) -> Vec<&'a str> {
    terms
        .iter()
        .copied()
        .filter(|term| !source.contains(term))
        .collect()
}
