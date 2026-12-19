#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "Rust test harness entry points cannot be const functions"))]
fn detect_input_source_changed() {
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
    node.input_source =
        seaglass_types::pipeline::input_source::InputSource::Node(seaglass_types::pipeline::NodeId::try_from("other_node").expect("valid fixture ID"));
    after.pipeline = vec![node];

    let changes = seaglass_document::common::diff::compute_diff(&before, &after);
    assert_eq!(changes.len(), 1);
    assert!(matches!(
        &changes[0],
        seaglass_document::common::diff::PipelineChange::NodeInputSourceChanged { node_id, .. } if node_id == "n1"
    ));
}

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "Rust test harness entry points cannot be const functions"))]
fn detect_transformations_replaced() {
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
    node.transformations = vec![make_transform("col_a")];
    after.pipeline = vec![node];

    let changes = seaglass_document::common::diff::compute_diff(&before, &after);
    assert_eq!(changes.len(), 1);
    assert!(matches!(
        &changes[0],
        seaglass_document::common::diff::PipelineChange::TransformationsReplaced { node_id, transformations }
            if node_id == "n1" && transformations.len() == 1
    ));
}

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "Rust test harness entry points cannot be const functions"))]
fn detect_validations_replaced() {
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
    node.validations = vec![make_validation("col_a")];
    after.pipeline = vec![node];

    let changes = seaglass_document::common::diff::compute_diff(&before, &after);
    assert_eq!(changes.len(), 1);
    assert!(matches!(
        &changes[0],
        seaglass_document::common::diff::PipelineChange::ValidationsReplaced { node_id, validations }
            if node_id == "n1" && validations.len() == 1
    ));
}

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "Rust test harness entry points cannot be const functions"))]
fn multiple_field_changes_on_same_node() {
    let mut before = make_pipeline();
    before.pipeline = vec![make_node(NodeSpec {
        node_id: "n1",
        name: "Old",
    })];

    let mut after = make_pipeline();
    let mut node = make_node(NodeSpec {
        node_id: "n1",
        name: "New",
    });
    node.position = Some(seaglass_types::pipeline::position::Position::new(
        50.0, 60.0,
    ));
    node.transformations = vec![make_transform("x")];
    after.pipeline = vec![node];

    let changes = seaglass_document::common::diff::compute_diff(&before, &after);
    // name + position + transformations
    assert_eq!(changes.len(), 3);
}

// -----------------------------------------------------------------------
// Config changes
// -----------------------------------------------------------------------

#[test]
fn detect_metadata_changed() {
    let before = make_pipeline();
    let mut after = make_pipeline();
    after.metadata.description = "updated".to_string();

    let changes = seaglass_document::common::diff::compute_diff(&before, &after);
    assert_eq!(changes.len(), 1);
    assert!(matches!(
        &changes[0],
        seaglass_document::common::diff::PipelineChange::MetadataChanged(_)
    ));
}

#[test]
fn detect_io_config_changed() {
    let before = make_pipeline();
    let mut after = make_pipeline();
    after.io.input_format = seaglass_types::parsed::ParsedFileFormat::Json;

    let changes = seaglass_document::common::diff::compute_diff(&before, &after);
    assert_eq!(changes.len(), 1);
    assert!(matches!(
        &changes[0],
        seaglass_document::common::diff::PipelineChange::IoConfigChanged(_)
    ));
}

#[test]
fn detect_execution_config_changed() {
    let before = make_pipeline();
    let mut after = make_pipeline();
    after.execution.parallel = true;

    let changes = seaglass_document::common::diff::compute_diff(&before, &after);
    assert_eq!(changes.len(), 1);
    assert!(matches!(
        &changes[0],
        seaglass_document::common::diff::PipelineChange::ExecutionConfigChanged(_)
    ));
}

#[test]
fn detect_validation_config_changed() {
    let before = make_pipeline();
    let mut after = make_pipeline();
    after.validation.stop_on_error = true;

    let changes = seaglass_document::common::diff::compute_diff(&before, &after);
    assert_eq!(changes.len(), 1);
    assert!(matches!(
        &changes[0],
        seaglass_document::common::diff::PipelineChange::ValidationConfigChanged(_)
    ));
}

// -----------------------------------------------------------------------
// Edge cases
// -----------------------------------------------------------------------

#[test]
fn empty_pipelines_produce_no_changes() {
    let before = make_pipeline();
    let after = make_pipeline();
    let changes = seaglass_document::common::diff::compute_diff(&before, &after);
    assert!(changes.is_empty());
}

#[test]
fn node_order_does_not_matter_for_identity() {
    const FIRST_NODE_ID: &str = "a";
    const SECOND_NODE_ID: &str = "b";

    debug_assert!(!FIRST_NODE_ID.is_empty());
    debug_assert!(!SECOND_NODE_ID.is_empty());
    debug_assert_ne!(FIRST_NODE_ID, SECOND_NODE_ID);

    let mut before = make_pipeline();
    before.pipeline = vec![
        make_node(NodeSpec {
            node_id: FIRST_NODE_ID,
            name: "A",
        }),
        make_node(NodeSpec {
            node_id: SECOND_NODE_ID,
            name: "B",
        }),
    ];

    let mut after = make_pipeline();
    after.pipeline = vec![
        make_node(NodeSpec {
            node_id: SECOND_NODE_ID,
            name: "B",
        }),
        make_node(NodeSpec {
            node_id: FIRST_NODE_ID,
            name: "A",
        }),
    ];

    let changes = seaglass_document::common::diff::compute_diff(&before, &after);
    // Nodes matched by ID, not position — same nodes, no changes
    assert!(changes.is_empty());
}
