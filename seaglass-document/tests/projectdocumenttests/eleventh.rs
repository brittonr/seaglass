#[test]
fn apply_changes_rejects_invalid_transform_replacement_without_mutating() {
    let mut doc = make_project();
    must_ok(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "n1",
                label: "Node",
                x: 0.0,
                y: 0.0,
                input_ports: &[],
                output_ports: &[],
            },
        ),
        "add node before transform replacement",
    );
    let valid_transform =
        seaglass_types::pipeline::transformation::Transformation::new("Trim", "name", "Keep me");
    must_ok(
        doc.apply_changes(&[
            seaglass_document::common::diff::PipelineChange::TransformationsReplaced {
                node_id: "n1".to_string(),
                transformations: vec![valid_transform],
            },
        ]),
        "apply initial transform replacement",
    );

    let mut invalid_transform =
        seaglass_types::pipeline::transformation::Transformation::new("Trim", "name", "Invalid");
    invalid_transform.output_mode =
        seaglass_types::pipeline::transformation::OutputMode::CustomColumn(String::new());
    must_err(
        doc.apply_changes(&[
            seaglass_document::common::diff::PipelineChange::TransformationsReplaced {
                node_id: "n1".to_string(),
                transformations: vec![invalid_transform],
            },
        ]),
        "invalid transform replacement should fail closed",
    );

    let snap = must_ok(
        doc.materialize_fresh(),
        "materialize fresh after rejected transform replacement",
    );
    assert_eq!(snap.pipeline.pipeline[0].transformations.len(), 1);
    assert_eq!(
        snap.pipeline.pipeline[0].transformations[0].description,
        "Keep me"
    );
}

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "Rust test harness entry points cannot be const functions"))]
fn apply_changes_rejects_invalid_validation_replacement_without_mutating() {
    let mut doc = make_project();
    must_ok(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "n1",
                label: "Node",
                x: 0.0,
                y: 0.0,
                input_ports: &[],
                output_ports: &[],
            },
        ),
        "add node before validation replacement",
    );
    let valid_validation = seaglass_types::pipeline::validation_item::Validation::new(
        "positive",
        "amount > 0",
        "Amount must be positive",
    );
    must_ok(
        doc.apply_changes(&[
            seaglass_document::common::diff::PipelineChange::ValidationsReplaced {
                node_id: "n1".to_string(),
                validations: vec![valid_validation],
            },
        ]),
        "apply initial validation replacement",
    );

    let mut invalid_validation =
        seaglass_types::pipeline::validation_item::Validation::new("bad", "amount > 0", "Bad");
    invalid_validation.error_message.clear();
    must_err(
        doc.apply_changes(&[
            seaglass_document::common::diff::PipelineChange::ValidationsReplaced {
                node_id: "n1".to_string(),
                validations: vec![invalid_validation],
            },
        ]),
        "invalid validation replacement should fail closed",
    );

    let snap = must_ok(
        doc.materialize_fresh(),
        "materialize fresh after rejected validation replacement",
    );
    assert_eq!(snap.pipeline.pipeline[0].validations.len(), 1);
    assert_eq!(snap.pipeline.pipeline[0].validations[0].name, "positive");
    assert_eq!(
        snap.pipeline.pipeline[0].validations[0].error_message,
        "Amount must be positive"
    );
}

#[test]
fn apply_changes_fails_without_partial_mutation() {
    let mut doc = make_project();
    must_ok(
        add_graph_node(
            &mut doc,
            GraphNodeSpec {
                node_id: "n1",
                label: "Exists",
                x: 0.0,
                y: 0.0,
                input_ports: &[],
                output_ports: &[],
            },
        ),
        "add existing node before apply failure test",
    );

    // One good change, one bad (nonexistent node)
    must_err(
        doc.apply_changes(&[
            seaglass_document::common::diff::PipelineChange::NodeNameChanged {
                node_id: "n1".to_string(),
                name: "Updated".to_string(),
            },
            seaglass_document::common::diff::PipelineChange::NodeRemoved("nonexistent".to_string()),
        ]),
        "apply changes should fail without partial mutation",
    );

    let snap = must_ok(
        doc.materialize_fresh(),
        "materialize fresh after failed apply",
    );
    assert_eq!(snap.pipeline.pipeline[0].name, "Exists");
}

#[test]
fn join_source_edits_survive_project_save_and_reload() {
    use seaglass_types::pipeline::input_source::InputSource;

    let source = seaglass_types::pipeline::node::Node::new(seaglass_types::pipeline::NodeId::try_from("source").expect("valid fixture ID"), "Source");
    let mut joined = seaglass_types::pipeline::node::Node::new(seaglass_types::pipeline::NodeId::try_from("joined").expect("valid fixture ID"), "Joined");
    joined.input_source = InputSource::Node(seaglass_types::pipeline::NodeId::try_from("source").expect("valid fixture ID"));
    joined.transformations.push(seaglass_types::pipeline::transformation::Transformation {
        type_name: seaglass_types::parsed::TransformationType::Join,
        column: "*".to_string(),
        description: "Cross join".to_string(),
        params: Some(std::collections::HashMap::from([(
            "join_type".to_string(),
            "cross".to_string(),
        )])),
        ..Default::default()
    });
    let before = seaglass_types::pipeline::Pipeline::with_nodes(vec![source, joined]);
    let mut doc = must_ok(
        seaglass_document::project::ProjectDocument::try_from_pipeline(&before),
        "import project before join source edit",
    );

    let mut joined = before.clone();
    joined.pipeline[1].join_source = Some(InputSource::Node(seaglass_types::pipeline::NodeId::try_from("source").expect("valid fixture ID")));
    must_ok(
        doc.apply_changes(&seaglass_document::common::diff::compute_diff(&before, &joined)),
        "apply join source selection",
    );
    let saved = doc.save();
    let reloaded = must_ok(
        seaglass_document::project::ProjectDocument::from_bytes(&saved),
        "load project after join source selection",
    );
    let pipeline = must_ok(reloaded.materialize_fresh(), "read saved join source").pipeline;
    assert_eq!(pipeline.pipeline[1].join_source, joined.pipeline[1].join_source);
    assert_eq!(pipeline.pipeline[1].input_source, joined.pipeline[1].input_source);

    let mut cleared = joined.clone();
    cleared.pipeline[1].join_source = None;
    must_ok(
        doc.apply_changes(&seaglass_document::common::diff::compute_diff(&joined, &cleared)),
        "apply join source removal",
    );
    let saved = doc.save();
    let reloaded = must_ok(
        seaglass_document::project::ProjectDocument::from_bytes(&saved),
        "load project after join source removal",
    );
    let pipeline = must_ok(reloaded.materialize_fresh(), "read cleared join source").pipeline;
    assert_eq!(pipeline.pipeline[1].join_source, cleared.pipeline[1].join_source);
    assert_eq!(pipeline.pipeline[1].input_source, cleared.pipeline[1].input_source);
}

#[test]
fn declared_role_edits_survive_project_save_and_reload() {
    use seaglass_types::pipeline::node_role::NodeRoleKind;

    let mut source = seaglass_types::pipeline::node::Node::new(seaglass_types::pipeline::NodeId::try_from("source").expect("valid fixture ID"), "Source");
    source.role = Some(NodeRoleKind::Source);
    let mut target = seaglass_types::pipeline::node::Node::new(seaglass_types::pipeline::NodeId::try_from("target").expect("valid fixture ID"), "Target");
    target.input_source =
        seaglass_types::pipeline::input_source::InputSource::Node(seaglass_types::pipeline::NodeId::try_from("source").expect("valid fixture ID"));
    target.role = Some(NodeRoleKind::Compatibility);
    let original = seaglass_types::pipeline::Pipeline::with_nodes(vec![source, target]);
    let mut doc = must_ok(
        seaglass_document::project::ProjectDocument::try_from_pipeline(&original),
        "import declared-role project",
    );

    let mut sink = original.clone();
    sink.pipeline[1].role = Some(NodeRoleKind::Sink);
    must_ok(
        doc.apply_changes(&seaglass_document::common::diff::compute_diff(&original, &sink)),
        "apply declared sink role",
    );
    let saved = doc.save();
    let reloaded = must_ok(
        seaglass_document::project::ProjectDocument::from_bytes(&saved),
        "reopen declared sink project",
    );
    let pipeline = must_ok(reloaded.materialize_fresh(), "read saved sink role").pipeline;
    assert_eq!(pipeline.pipeline[1].role, Some(NodeRoleKind::Sink));
    assert_eq!(pipeline.pipeline[0].role, Some(NodeRoleKind::Source));

    let mut inferred = sink.clone();
    inferred.pipeline[1].role = None;
    must_ok(
        doc.apply_changes(&seaglass_document::common::diff::compute_diff(&sink, &inferred)),
        "clear declared role",
    );
    let saved = doc.save();
    let reloaded = must_ok(
        seaglass_document::project::ProjectDocument::from_bytes(&saved),
        "reopen project without declared role",
    );
    let pipeline = must_ok(reloaded.materialize_fresh(), "read cleared role").pipeline;
    assert_eq!(pipeline.pipeline[1].role, None);
    assert_eq!(pipeline.pipeline[0].role, Some(NodeRoleKind::Source));
}

#[test]
fn clearing_and_restoring_node_position_survives_project_save_and_reload() {
    let original_position = seaglass_types::pipeline::position::Position::new(20.0, 30.0);
    let mut node = seaglass_types::pipeline::node::Node::new(seaglass_types::pipeline::NodeId::try_from("placed").expect("valid fixture ID"), "Placed");
    node.position = Some(original_position);
    let original = seaglass_types::pipeline::Pipeline::with_nodes(vec![node]);
    let mut doc = must_ok(
        seaglass_document::project::ProjectDocument::try_from_pipeline(&original),
        "import positioned project",
    );

    let mut cleared = original.clone();
    cleared.pipeline[0].position = None;
    must_ok(
        doc.apply_changes(&seaglass_document::common::diff::compute_diff(&original, &cleared)),
        "remove pipeline position",
    );
    let saved = doc.save();
    let reloaded = must_ok(
        seaglass_document::project::ProjectDocument::from_bytes(&saved),
        "reopen project after removing position",
    );
    let pipeline = must_ok(reloaded.materialize_fresh(), "read cleared position").pipeline;
    assert_eq!(pipeline.pipeline[0].position, None);

    let next_position = seaglass_types::pipeline::position::Position::new(75.0, 125.0);
    let mut repositioned = cleared.clone();
    repositioned.pipeline[0].position = Some(next_position);
    must_ok(
        doc.apply_changes(&seaglass_document::common::diff::compute_diff(&cleared, &repositioned)),
        "restore pipeline position",
    );
    let saved = doc.save();
    let reloaded = must_ok(
        seaglass_document::project::ProjectDocument::from_bytes(&saved),
        "reopen project after restoring position",
    );
    let pipeline = must_ok(reloaded.materialize_fresh(), "read restored position").pipeline;
    assert_eq!(pipeline.pipeline[0].position, Some(next_position));
}
