use super::*;

// --- Parser-owned enum serde ---

#[test]
fn parser_owned_modes_accept_canonical_authored_values() -> TestResult {
    let replace: seaglass_types::pipeline::transformation::OutputMode =
        serde_json::from_str(r#""replace""#)?;
    let new_column: seaglass_types::pipeline::transformation::OutputMode =
        serde_json::from_str(r#""newcolumn""#)?;
    let warn: seaglass_types::validation::ValidationMode = serde_json::from_str(r#""warn""#)?;
    let strict: seaglass_types::validation::ValidationMode = serde_json::from_str(r#""strict""#)?;
    let original: seaglass_types::pipeline::InputSource = serde_json::from_str(r#""original""#)?;
    let unmatched: seaglass_types::pipeline::InputSource =
        serde_json::from_str(r#""node-a:unmatched""#)?;

    assert_eq!(
        replace,
        seaglass_types::pipeline::transformation::OutputMode::Replace
    );
    assert_eq!(
        new_column,
        seaglass_types::pipeline::transformation::OutputMode::NewColumn
    );
    assert_eq!(warn, seaglass_types::validation::ValidationMode::Warn);
    assert_eq!(strict, seaglass_types::validation::ValidationMode::Strict);
    assert_eq!(original, seaglass_types::pipeline::InputSource::Original);
    assert_eq!(
        unmatched,
        seaglass_types::pipeline::InputSource::NodeUnmatched("node-a".to_string())
    );
    Ok(())
}

#[test]
fn parser_owned_modes_classify_noncanonical_aliases() {
    let uppercase_output = serde_json::from_str::<
        seaglass_types::pipeline::transformation::OutputMode,
    >(r#""NewColumn""#);
    let uppercase_validation =
        serde_json::from_str::<seaglass_types::validation::ValidationMode>(r#""WARN""#);
    let legacy_original =
        serde_json::from_str::<seaglass_types::pipeline::InputSource>(r#""Original""#);

    assert!(uppercase_output.is_err());
    assert!(uppercase_validation.is_err());
    assert_eq!(
        legacy_original.ok(),
        Some(seaglass_types::pipeline::InputSource::Original)
    );
}

// --- Node construction ---

#[test]
fn node_new_has_defaults() {
    let node = seaglass_types::pipeline::node::Node::new("n1", "Node 1");
    assert_eq!(node.id, "n1");
    assert_eq!(node.name, "Node 1");
    assert_eq!(node.transformation_count(), 0);
    assert!(!node.has_transformations());
    assert!(node.validations.is_empty());
    assert!(!node.is_dirty());
}

#[test]
fn node_add_remove_transformation() -> TestResult {
    let mut node = seaglass_types::pipeline::node::Node::new("n1", "Node 1");
    let t = base_transformation(BaseTransformationInput {
        column_name: "col1",
        description: "test",
    });
    node.add_transformation(t);
    assert_eq!(node.transformation_count(), 1);
    assert!(node.has_transformations());
    assert!(node.is_dirty());

    let removed = node
        .remove_transformation(0)
        .ok_or_else(|| std::io::Error::other("expected transformation to be removed"))?;
    assert_eq!(removed.column, "col1");
    assert_eq!(node.transformation_count(), 0);
    assert!(!node.has_transformations());
    Ok(())
}

#[test]
fn node_get_transformation_by_index() -> TestResult {
    let mut node = seaglass_types::pipeline::node::Node::new("n1", "Node 1");
    let t = base_transformation(BaseTransformationInput {
        column_name: "price",
        description: "round price",
    });
    node.add_transformation(t);

    let fetched = node
        .get_transformation(0)
        .ok_or_else(|| std::io::Error::other("expected transformation at index 0"))?;
    assert_eq!(fetched.column, "price");
    assert!(node.get_transformation(99).is_none());
    Ok(())
}

// --- Transformation construction ---

#[test]
fn transformation_default_enabled_from_serde() -> TestResult {
    // Serde applies the authored default of true when the field is absent.
    let json = r#"{"type":"UpperCase","column":"c","description":"d","index":0}"#;
    let t: seaglass_types::pipeline::transformation::Transformation = serde_json::from_str(json)?;
    assert!(t.enabled);
    Ok(())
}

#[test]
fn transformation_with_params_round_trip() -> TestResult {
    let mut params = std::collections::HashMap::new();
    params.insert("from".into(), "old".into());
    params.insert("to".into(), "new".into());

    let t = base_transformation(BaseTransformationInput {
        column_name: "name",
        description: "Replace old with new",
    })
    .with_params(params);

    let json = serde_json::to_string(&t)?;
    let deserialized: seaglass_types::pipeline::transformation::Transformation =
        serde_json::from_str(&json)?;
    assert_eq!(deserialized.column, "name");
    assert_eq!(deserialized.description, "Replace old with new");
    let params = deserialized
        .params
        .ok_or_else(|| std::io::Error::other("expected transformation params to round-trip"))?;
    assert_eq!(params.len(), 2);
    assert_eq!(params.get("from"), Some(&"old".to_string()));
    assert_eq!(params.get("to"), Some(&"new".to_string()));
    Ok(())
}

#[test]
fn transformation_output_mode_serde() -> TestResult {
    let t = base_transformation(BaseTransformationInput {
        column_name: "col",
        description: "output mode test",
    })
    .with_output_mode(seaglass_types::pipeline::transformation::OutputMode::NewColumn);
    let json = serde_json::to_string(&t)?;
    let deserialized: seaglass_types::pipeline::transformation::Transformation =
        serde_json::from_str(&json)?;
    assert_eq!(
        deserialized.output_mode,
        seaglass_types::pipeline::transformation::OutputMode::NewColumn
    );
    Ok(())
}

#[test]
fn transformation_custom_column_output() -> TestResult {
    let t = base_transformation(BaseTransformationInput {
        column_name: "col",
        description: "custom output mode test",
    })
    .with_output_mode(
        seaglass_types::pipeline::transformation::OutputMode::CustomColumn("my_output".into()),
    );
    let json = serde_json::to_string(&t)?;
    let deserialized: seaglass_types::pipeline::transformation::Transformation =
        serde_json::from_str(&json)?;
    assert_eq!(
        deserialized.output_mode,
        seaglass_types::pipeline::transformation::OutputMode::CustomColumn("my_output".into())
    );
    Ok(())
}

// --- Node serde round-trip ---

#[test]
fn node_serde_preserves_fields() -> TestResult {
    let mut node = seaglass_types::pipeline::node::Node::new("node-abc", "My Node");
    node.add_transformation(base_transformation(BaseTransformationInput {
        column_name: "col",
        description: "desc",
    }));

    let json = serde_json::to_string(&node)?;
    let deserialized: seaglass_types::pipeline::node::Node = serde_json::from_str(&json)?;
    assert_eq!(deserialized.id, "node-abc");
    assert_eq!(deserialized.name, "My Node");
    assert_eq!(deserialized.transformation_count(), 1);
    assert_eq!(deserialized.transformations[0].column, "col");
    assert_eq!(deserialized.transformations[0].description, "desc");
    Ok(())
}

#[test]
fn node_runtime_cache_state_is_not_serialized() -> TestResult {
    let mut node = seaglass_types::pipeline::node::Node::new("node-cache", "Runtime Cache Node");
    node.apply_runtime_cache_state(
        seaglass_types::pipeline::node_runtime_state::NodeRuntimeCacheState::cached(
            seaglass_types::pipeline::node_runtime_state::CacheHashes {
                input_hash: CACHE_INPUT_HASH,
                output_hash: CACHE_OUTPUT_HASH,
            },
        ),
    )?;

    let json = serde_json::to_value(&node)?;
    assert!(json.get("dirty").is_none());
    assert!(json.get("last_input_hash").is_none());
    assert!(json.get("last_output_hash").is_none());

    let deserialized: seaglass_types::pipeline::node::Node = serde_json::from_value(json)?;
    assert_eq!(
        deserialized.runtime_cache_state(),
        seaglass_types::pipeline::node_runtime_state::NodeRuntimeCacheState::deferred_clean()
    );
    Ok(())
}

#[test]
fn node_runtime_cache_state_rejects_missing_node_id() {
    let mut node = seaglass_types::pipeline::node::Node::new("fixture-node", "Missing ID");
    node.id.clear();

    let error = node
        .apply_runtime_cache_state(
            seaglass_types::pipeline::node_runtime_state::NodeRuntimeCacheState::cached(
                seaglass_types::pipeline::node_runtime_state::CacheHashes {
                    input_hash: CACHE_INPUT_HASH,
                    output_hash: CACHE_OUTPUT_HASH,
                },
            ),
        )
        .expect_err("runtime cache state should require a durable node id");

    assert_eq!(
        error,
        seaglass_types::pipeline::node_runtime_state::NodeRuntimeStateError::MissingNodeId
    );
}

#[test]
fn node_runtime_cache_state_rejects_stale_replay_facts() -> TestResult {
    let mut node = seaglass_types::pipeline::node::Node::new("node-cache", "Runtime Cache Node");
    node.apply_runtime_cache_state(
        seaglass_types::pipeline::node_runtime_state::NodeRuntimeCacheState::clean(
            Some(CACHE_INPUT_HASH),
            None,
        ),
    )?;

    let error = node
        .validate_cache_replay_state()
        .expect_err("stale cache facts should fail replay validation");

    assert!(matches!(
        error,
        seaglass_types::pipeline::node_runtime_state::NodeRuntimeStateError::MissingOutputHash { .. }
    ));
    assert!(error.to_string().contains("node runtime cache state"));
    Ok(())
}

// --- Node dirty tracking ---

#[test]
fn node_dirty_tracking() {
    let mut node = seaglass_types::pipeline::node::Node::new("n1", "Node");
    assert!(!node.is_dirty());
    node.mark_dirty();
    assert!(node.is_dirty());
    node.mark_clean();
    assert!(!node.is_dirty());
}
