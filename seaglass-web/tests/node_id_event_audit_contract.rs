const COLUMN_TYPING_SOURCE: &str = include_str!("../src/services/column/typing.rs");
const FLOW_MOUSE_SOURCE: &str = include_str!("../src/flow/events/mouse.rs");
const FLOW_PORTS_SOURCE: &str = include_str!("../src/flow/events/ports.rs");
const CANVAS_NODE_SOURCE: &str = include_str!("../src/flow/components/canvas_node.rs");
const NODE_ID_RESOLUTION_SOURCE: &str =
    include_str!("../../seaglass-viewmodel/src/display/node_identity_logic.rs");

const NODE_ID_FIRST_TERMS: &[&str] = &[
    "pub node_id: &'a str",
    "resolve_node_index",
    "captured_index: None",
    "ApplyTransformationsCommand::new_at(\n                    node_index,\n                    node_id.to_string()",
];
const FLOW_ID_EVENT_TERMS: &[&str] = &[
    "DragTarget::NodeId",
    "execute_node_drag(node_id",
    "MoveNodeCommand::new_at(\n        &node_id",
    "StablePortClickInput {\n        endpoint",
];
const PRESENTATION_INDEX_TERMS: &[&str] = &[
    "node_index: u32",
    "class: \"canvas-node-index\"",
    "#{node_index}",
    "FlowEndpoint::new(\n                            input_nid.clone(),\n                            FlowPortRole::PrimaryInput",
];
const RESOLUTION_HELPER_TERMS: &[&str] = &[
    "pub struct NodeIndexResolutionRequest",
    "pub fn resolve_node_index",
    "DuplicateNodeId",
    "StaleCapturedIndex",
    "CapturedIndexOutOfBounds",
];
const BROKEN_INDEX_FIRST_SAMPLE: &str = r#"
struct Request<'a> {
    node_index: usize,
    column_name: &'a str,
}
"#;

#[test]
fn touched_node_event_paths_are_node_id_first() {
    assert_required_terms_present(COLUMN_TYPING_SOURCE, NODE_ID_FIRST_TERMS);
    assert_required_terms_present(FLOW_MOUSE_SOURCE, &FLOW_ID_EVENT_TERMS[..3]);
    assert_required_terms_present(FLOW_PORTS_SOURCE, &FLOW_ID_EVENT_TERMS[3..]);
    assert_required_terms_present(CANVAS_NODE_SOURCE, PRESENTATION_INDEX_TERMS);
    assert_required_terms_present(NODE_ID_RESOLUTION_SOURCE, RESOLUTION_HELPER_TERMS);
}

#[test]
fn audit_contract_rejects_index_first_request_shape() {
    let missing_id_terms = missing_terms(BROKEN_INDEX_FIRST_SAMPLE, NODE_ID_FIRST_TERMS);
    let missing_resolution_terms =
        missing_terms(BROKEN_INDEX_FIRST_SAMPLE, RESOLUTION_HELPER_TERMS);

    assert!(!missing_id_terms.is_empty());
    assert!(!missing_resolution_terms.is_empty());
}

fn assert_required_terms_present(source: &str, terms: &[&str]) {
    let missing = missing_terms(source, terms);
    assert!(
        missing.is_empty(),
        "node ID event audit is missing contract terms: {missing:?}"
    );
}

fn missing_terms<'a>(source: &str, terms: &'a [&'a str]) -> Vec<&'a str> {
    terms
        .iter()
        .copied()
        .filter(|term| !source.contains(term))
        .collect()
}
