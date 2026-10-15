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
    let err = must_err(
        doc.apply_changes(&[
            seaglass_document::common::diff::PipelineChange::TransformationsReplaced {
                node_id: "n1".to_string(),
                transformations: vec![invalid_transform],
            },
        ]),
        "invalid transform replacement should fail closed",
    );

    assert!(
        err.to_string()
            .contains("pipeline node 'n1' transformation output column must not be empty"),
        "unexpected error: {err}"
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
    let err = must_err(
        doc.apply_changes(&[
            seaglass_document::common::diff::PipelineChange::ValidationsReplaced {
                node_id: "n1".to_string(),
                validations: vec![invalid_validation],
            },
        ]),
        "invalid validation replacement should fail closed",
    );

    assert!(
        err.to_string()
            .contains("pipeline node 'n1' validation 'bad' error message must not be empty"),
        "unexpected error: {err}"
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
    let err = must_err(
        doc.apply_changes(&[
            seaglass_document::common::diff::PipelineChange::NodeNameChanged {
                node_id: "n1".to_string(),
                name: "Updated".to_string(),
            },
            seaglass_document::common::diff::PipelineChange::NodeRemoved("nonexistent".to_string()),
        ]),
        "apply changes should fail without partial mutation",
    );

    assert!(err.to_string().contains("NodeRemoved(nonexistent)"));

    let snap = must_ok(
        doc.materialize_fresh(),
        "materialize fresh after failed apply",
    );
    assert_eq!(snap.pipeline.pipeline[0].name, "Exists");
}

// -----------------------------------------------------------------------
// Error cases
// -----------------------------------------------------------------------

#[test]
fn move_nonexistent_node_returns_error() {
    let mut doc = make_project();
    let err = must_err(
        doc.move_graph_node("nope", 0.0, 0.0),
        "move nonexistent node should fail",
    );
    assert_error_mentions(&err, &["nope", "not found", "Not found"]);
}

#[test]
fn remove_nonexistent_edge_returns_error() {
    let mut doc = make_project();
    let err = must_err(
        doc.remove_graph_edge(
            seaglass_types::pipeline::port::PortId(999),
            seaglass_types::pipeline::port::PortId(888),
        ),
        "remove nonexistent edge should fail",
    );
    assert_error_mentions(&err, &["not found", "Not found", "edge"]);
}
