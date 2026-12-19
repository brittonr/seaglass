fn make_pipeline() -> seaglass_types::pipeline::pipeline::Pipeline {
    seaglass_types::pipeline::pipeline::Pipeline::create_pipeline(
        "2026-01-01T00:00:00Z".to_string(),
    )
}

struct NodeSpec<'a> {
    node_id: &'a str,
    name: &'a str,
}

fn make_node(spec: NodeSpec<'_>) -> seaglass_types::pipeline::node::Node {
    debug_assert!(!spec.node_id.is_empty());
    debug_assert!(!spec.name.is_empty());

    let mut n = seaglass_types::pipeline::node::Node::new(seaglass_types::pipeline::NodeId::try_from(spec.node_id).expect("valid fixture ID"), spec.name);
    n.input_source = seaglass_types::pipeline::input_source::InputSource::Original;
    n.position = Some(seaglass_types::pipeline::position::Position::new(
        10.0, 20.0,
    ));
    n
}

fn make_transform(col: &str) -> seaglass_types::pipeline::transformation::Transformation {
    seaglass_types::pipeline::transformation::Transformation {
        type_name: seaglass_types::parsed::TransformationType::Trim,
        column: col.to_string(),
        description: "test".to_string(),
        enabled: true,
        params: None,
        where_clause: None,
        validate: None,
        output_mode: seaglass_types::pipeline::transformation::OutputMode::Replace,
        index: 0,
    }
}

fn make_validation(column: &str) -> seaglass_types::pipeline::validation_item::Validation {
    seaglass_types::pipeline::validation_item::Validation {
        name: "not_null".to_string(),
        description: None,
        expression: None,
        column: Some(column.to_string()),
        severity: None,
        active: true,
        where_clause: None,
        enabled: true,
        error_message: String::new(),
        mode: seaglass_types::validation::ValidationMode::Warn,
        index: 0,
        color: None,
        tags: Vec::new(),
    }
}

// -----------------------------------------------------------------------
// Identical pipelines
// -----------------------------------------------------------------------

#[test]
fn identical_pipelines_produce_no_changes() {
    let p = make_pipeline();
    let changes = seaglass_document::common::diff::compute_diff(&p, &p);
    assert!(changes.is_empty());
}

#[test]
fn identical_with_nodes_produce_no_changes() {
    let mut p = make_pipeline();
    p.pipeline = vec![
        make_node(NodeSpec {
            node_id: "a",
            name: "Alpha",
        }),
        make_node(NodeSpec {
            node_id: "b",
            name: "Beta",
        }),
    ];
    let changes = seaglass_document::common::diff::compute_diff(&p, &p);
    assert!(changes.is_empty());
}

// -----------------------------------------------------------------------
// Node add/remove
// -----------------------------------------------------------------------

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "Rust test harness entry points cannot be const functions"))]
fn detect_node_added() {
    let before = make_pipeline();
    let mut after = make_pipeline();
    after.pipeline = vec![make_node(NodeSpec {
        node_id: "n1",
        name: "New",
    })];

    let changes = seaglass_document::common::diff::compute_diff(&before, &after);
    assert_eq!(changes.len(), 1);
    assert!(
        matches!(&changes[0], seaglass_document::common::diff::PipelineChange::NodeAdded(n) if n.id == "n1")
    );
}

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "Rust test harness entry points cannot be const functions"))]
fn detect_node_removed() {
    let mut before = make_pipeline();
    before.pipeline = vec![make_node(NodeSpec {
        node_id: "n1",
        name: "Gone",
    })];
    let after = make_pipeline();

    let changes = seaglass_document::common::diff::compute_diff(&before, &after);
    assert_eq!(changes.len(), 1);
    assert!(
        matches!(&changes[0], seaglass_document::common::diff::PipelineChange::NodeRemoved(id) if id == "n1")
    );
}

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "Rust test harness entry points cannot be const functions"))]
fn detect_multiple_adds_and_removes() {
    let mut before = make_pipeline();
    before.pipeline = vec![
        make_node(NodeSpec {
            node_id: "a",
            name: "A",
        }),
        make_node(NodeSpec {
            node_id: "b",
            name: "B",
        }),
    ];

    let mut after = make_pipeline();
    after.pipeline = vec![
        make_node(NodeSpec {
            node_id: "b",
            name: "B",
        }),
        make_node(NodeSpec {
            node_id: "c",
            name: "C",
        }),
    ];

    let changes = seaglass_document::common::diff::compute_diff(&before, &after);

    let removed: Vec<_> = changes
        .iter()
        .filter_map(|c| match c {
            seaglass_document::common::diff::PipelineChange::NodeRemoved(id) => Some(id.as_str()),
            _ => None,
        })
        .collect();
    let added: Vec<_> = changes
        .iter()
        .filter_map(|c| match c {
            seaglass_document::common::diff::PipelineChange::NodeAdded(n) => Some(n.id.as_str()),
            _ => None,
        })
        .collect();

    assert_eq!(removed, vec!["a"]);
    assert_eq!(added, vec!["c"]);
}

// -----------------------------------------------------------------------
// Node field changes
// -----------------------------------------------------------------------

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "Rust test harness entry points cannot be const functions"))]
fn detect_node_name_changed() {
    let mut before = make_pipeline();
    before.pipeline = vec![make_node(NodeSpec {
        node_id: "n1",
        name: "Old",
    })];

    let mut after = make_pipeline();
    after.pipeline = vec![make_node(NodeSpec {
        node_id: "n1",
        name: "New",
    })];

    let changes = seaglass_document::common::diff::compute_diff(&before, &after);
    assert_eq!(changes.len(), 1);
    assert!(
        matches!(&changes[0], seaglass_document::common::diff::PipelineChange::NodeNameChanged { node_id, name } if node_id == "n1" && name == "New")
    );
}

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "Rust test harness entry points cannot be const functions"))]
fn detect_node_position_changed() {
    let mut before = make_pipeline();
    before.pipeline = vec![make_node(NodeSpec {
        node_id: "n1",
        name: "A",
    })];

    let mut after = make_pipeline();
    let mut node = make_node(NodeSpec {
        node_id: "n1",
        name: "A",
    });
    node.position = Some(seaglass_types::pipeline::position::Position::new(
        99.0, 88.0,
    ));
    after.pipeline = vec![node];

    let changes = seaglass_document::common::diff::compute_diff(&before, &after);
    assert_eq!(changes.len(), 1);
    assert!(matches!(
        &changes[0],
        seaglass_document::common::diff::PipelineChange::NodePositionChanged { node_id, .. } if node_id == "n1"
    ));
}
