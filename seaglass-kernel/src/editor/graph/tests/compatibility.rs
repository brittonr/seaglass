#[test]
fn durable_compatibility_roundtrips_without_loosening_legacy_graphs() {
    let (mut graph, _, source, target, _) = graph_with_two_nodes(TEXT_TAG);
    graph.node_mut(SOURCE_NODE_ID).unwrap().output_ports[0].type_tag = "any".to_string();
    assert_eq!(
        graph.add_edge(source, target),
        Err(GraphError::IncompatibleTypes {
            source_tag: "any".to_string(),
            target_tag: TEXT_TAG.to_string(),
        }),
    );
    graph
        .set_compatibility_policy(super::CompatibilityPolicy::Seaglass)
        .unwrap();
    graph.add_edge(source, target).unwrap();
    let json = serde_json::to_value(&graph).unwrap();
    assert_eq!(json["compatibility_policy"], "seaglass");
    let reloaded: EditorGraph = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(reloaded.edges(), graph.edges());
    assert!(reloaded.validate_integrity().is_ok());
    assert_eq!(serde_json::to_value(&reloaded).unwrap(), json);
    assert!(reloaded.clone().validate_integrity().is_ok());
    let before = serde_json::to_value(&graph).unwrap();
    assert_eq!(
        graph.set_compatibility_policy(super::CompatibilityPolicy::Strict),
        Err(GraphError::IncompatibleTypes {
            source_tag: "any".to_string(),
            target_tag: TEXT_TAG.to_string(),
        }),
    );
    assert_eq!(serde_json::to_value(&graph).unwrap(), before);
    assert_eq!(
        graph.compatibility_policy(),
        super::CompatibilityPolicy::Seaglass
    );
    assert!(graph.validate_integrity().is_ok());

    let mut missing_policy = json.clone();
    missing_policy
        .as_object_mut()
        .unwrap()
        .remove("compatibility_policy");
    assert!(serde_json::from_value::<EditorGraph>(missing_policy).is_err());
    let mut invalid_policy = json.clone();
    invalid_policy["compatibility_policy"] = "allow_everything".into();
    assert!(serde_json::from_value::<EditorGraph>(invalid_policy).is_err());
    let mut strict_policy = json;
    strict_policy["compatibility_policy"] = "strict".into();
    assert!(serde_json::from_value::<EditorGraph>(strict_policy).is_err());
}

#[test]
fn legacy_graph_roundtrip_retains_strict_compatibility() {
    let (mut legacy, _, source, target, _) = graph_with_two_nodes(DATAFRAME_TAG);
    legacy.add_edge(source, target).unwrap();
    let legacy_json = serde_json::to_value(&legacy).unwrap();
    assert!(legacy_json.get("compatibility_policy").is_none());
    let restored: EditorGraph = serde_json::from_value(legacy_json).unwrap();
    assert_eq!(restored.edges(), legacy.edges());
    assert_eq!(
        restored.compatibility_policy(),
        super::CompatibilityPolicy::Strict
    );
}

#[test]
fn runtime_compatibility_requires_explicit_durable_policy_before_serialization() {
    let (mut runtime, _, source, target, _) = graph_with_two_nodes(TEXT_TAG);
    runtime
        .set_compatibility(alloc::boxed::Box::new(
            crate::editor::seaglass_compatibility,
        ))
        .unwrap();
    runtime.node_mut(SOURCE_NODE_ID).unwrap().output_ports[0].type_tag = "any".to_string();
    runtime.add_edge(source, target).unwrap();
    assert!(serde_json::to_value(&runtime).is_err());
    let cloned_runtime = runtime.clone();
    assert!(cloned_runtime.validate_integrity().is_ok());
    assert!(serde_json::to_value(&cloned_runtime).is_err());
    assert_eq!(
        cloned_runtime.clone().compatibility_policy(),
        super::CompatibilityPolicy::Strict,
    );
    assert_eq!(
        runtime.set_compatibility_policy(super::CompatibilityPolicy::Strict),
        Err(GraphError::IncompatibleTypes {
            source_tag: "any".to_string(),
            target_tag: TEXT_TAG.to_string(),
        }),
    );
    assert!(serde_json::to_value(&runtime).is_err());
    runtime
        .set_compatibility_policy(super::CompatibilityPolicy::Seaglass)
        .unwrap();
    assert_eq!(
        serde_json::to_value(&runtime).unwrap()["compatibility_policy"],
        "seaglass"
    );
}
#[test]
fn callback_rejection_preserves_previous_callback_policy_and_every_edge() {
    let (mut graph, _, source, target, _) = graph_with_two_nodes(DATAFRAME_TAG);
    graph.add_edge(source, target).unwrap();
    graph
        .add_node(
            "text_source",
            "Text Source",
            &[],
            &[crate::editor::PortSpec::new("out", TEXT_TAG)],
        )
        .unwrap();
    graph
        .add_node(
            "text_target",
            "Text Target",
            &[crate::editor::PortSpec::new("in", TEXT_TAG)],
            &[],
        )
        .unwrap();
    let text_source = graph.node("text_source").unwrap().output_ports[0].id;
    let text_target = graph.node("text_target").unwrap().input_ports[0].id;
    graph.add_edge(text_source, text_target).unwrap();
    let edges = graph.edges().to_vec();
    graph
        .set_compatibility(alloc::boxed::Box::new(|_| true))
        .unwrap();
    assert_eq!(
        graph.set_compatibility(alloc::boxed::Box::new(|check| check.target_tag != TEXT_TAG)),
        Err(GraphError::IncompatibleTypes {
            source_tag: TEXT_TAG.to_string(),
            target_tag: TEXT_TAG.to_string(),
        }),
    );
    assert_eq!(graph.edges(), edges);
    assert_eq!(
        graph.compatibility_policy(),
        super::CompatibilityPolicy::Strict
    );
    assert!(graph.has_runtime_compatibility());
    graph.node_mut(SOURCE_NODE_ID).unwrap().output_ports[0].type_tag = "changed".to_string();
    assert!(
        graph.validate_integrity().is_ok(),
        "previous permissive callback must remain active"
    );
    graph.node_mut(SOURCE_NODE_ID).unwrap().output_ports[0].type_tag = DATAFRAME_TAG.to_string();
    graph
        .set_compatibility(alloc::boxed::Box::new(crate::editor::default_compatibility))
        .unwrap();
    assert!(graph.validate_integrity().is_ok());
    assert_eq!(graph.edges(), edges);
}
