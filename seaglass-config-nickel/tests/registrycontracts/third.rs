#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::function_length,
        reason = "table-driven negative matrix keeps fixture setup and aggregate oracle together"
    )
)]
fn typed_pipeline_evaluator_surfaces_installed_registry_violations() {
    seaglass_config_nickel::set_transformation_metadata(vec![metadata(
        EVALUATOR_TRANSFORM,
        vec![required_string(NEW_NAME_PARAM)],
    )]);
    let source = r#"
    {
      version = "0.1.0",
      pipeline = [{
        id = "node-a",
        name = "checked",
        transformations = [{ "type" = "EvaluatorChecked", column = "name", params = {} }],
      }],
    }
    "#;
    let strict_valid_source = r#"
    {
      version = "0.1.0",
      pipeline = [{
        id = "node-a",
        name = "checked",
        transformations = [{ "type" = "EvaluatorChecked", column = "name", params = { new_name = "renamed" } }],
      }],
    }
    "#;
    let strict_malformed_source = r#"
    {
      version = "0.1.0",
      pipeline = [{
        id = "node-a",
        name = "checked",
        transformations = [{ "type" = "EvaluatorChecked", column = "name", params = { new_name = 42 } }],
      }],
    }
    "#;
    let declared_plugin_source = r#"
    {
      version = "0.1.0",
      pipeline = [{
        id = "node-a",
        name = "checked",
        transformations = [{ "type" = "plugin:tests.PluginOwned", params = { arbitrary = "42" } }],
      }],
    }
    "#;
    let legacy_unknown_plugin_source = r#"
    {
      version = "0.1.0",
      pipeline = [{
        id = "node-a",
        name = "checked",
        transformations = [{ "type" = "PluginOwned", params = { arbitrary = "42" } }],
      }],
    }
    "#;

    let error = seaglass_config_nickel::evaluate_pipeline_strict_str::<serde_json::Value>(source)
        .must_err("strict evaluator should report registry semantic violations");
    let strict_valid = seaglass_config_nickel::evaluate_pipeline_strict_str::<serde_json::Value>(
        strict_valid_source,
    )
    .must("strict evaluator should accept valid registry-backed params");
    seaglass_config_nickel::evaluate_pipeline_strict_str::<serde_json::Value>(
        strict_malformed_source,
    )
    .must_err("strict evaluator should reject malformed registry-backed params");
    let declared_plugin =
        seaglass_config_nickel::evaluate_pipeline_strict_str::<serde_json::Value>(
            declared_plugin_source,
        )
        .must("strict evaluator should preserve declared plugin transform markers");
    let legacy_strict_error = seaglass_config_nickel::evaluate_pipeline_strict_str::<
        serde_json::Value,
    >(legacy_unknown_plugin_source)
    .must_err("strict evaluator should reject unqualified legacy plugin names");
    let message = error.to_string();
    let legacy_strict_message = legacy_strict_error.to_string();

    assert!(message.contains(EVALUATOR_TRANSFORM));
    assert!(message.contains(NEW_NAME_PARAM));
    assert_eq!(
        strict_valid["pipeline"][0]["transformations"][0]["params"][NEW_NAME_PARAM],
        "renamed"
    );
    assert!(legacy_strict_message.contains(LEGACY_UNKNOWN_PLUGIN_TRANSFORM));
    assert!(legacy_strict_message.contains("not a known built-in or registry transform"));
    assert_eq!(
        declared_plugin["pipeline"][0]["transformations"][0]["type"],
        DECLARED_PLUGIN_TRANSFORM
    );
    let temp = tempfile::tempdir().must("isolated Nickel import paths");
    let imports = temp.path().join("imports");
    std::fs::create_dir(&imports).must("create import directory");
    let pipeline_path = temp.path().join("pipeline.ncl");
    let imported_path = imports.join("authored.ncl");
    std::fs::write(&pipeline_path, "import \"authored.ncl\"").must("write pipeline import");
    std::fs::write(&imported_path, strict_valid_source).must("write valid imported pipeline");
    let imported: serde_json::Value =
        seaglass_config_nickel::evaluate_pipeline_strict_file_with_paths(
            &pipeline_path,
            std::slice::from_ref(&imports),
        )
        .must("custom import path should preserve registry-valid pipeline");
    assert_eq!(
        imported["pipeline"][0]["transformations"][0]["params"][NEW_NAME_PARAM],
        "renamed"
    );

    std::fs::write(&imported_path, source).must("write registry-invalid import");
    let registry_error = seaglass_config_nickel::evaluate_pipeline_strict_file_with_paths::<
        serde_json::Value,
    >(&pipeline_path, std::slice::from_ref(&imports))
    .must_err("file import must enforce registry params");
    assert!(
        registry_error.to_string().contains(NEW_NAME_PARAM),
        "{registry_error}"
    );

    std::fs::write(
        &imported_path,
        r#"{
      version = "0.1.0",
      pipeline = [
        { id = "node-a", name = "A", input_source = "node-b" },
        { id = "node-b", name = "B", input_source = "node-a" },
      ],
    }"#,
    )
    .must("write cyclic imported pipeline");
    let graph_error = seaglass_config_nickel::evaluate_pipeline_strict_file_with_paths::<
        serde_json::Value,
    >(&pipeline_path, &[imports])
    .must_err("file import must enforce graph invariants");
    assert!(graph_error.to_string().contains("cycle"), "{graph_error}");
}

#[test]
fn registry_contract_accepts_the_join_type_case_and_aliases() {
    // `JoinKind::from_str_param` lowercases `join_type` and reads `outer`/`full_outer` as
    // `full`; the registry enum lists only the canonical spellings.
    let options = ["inner", "left", "right", "full", "cross"]
        .map(str::to_string)
        .to_vec();
    let metadata = vec![metadata(
        "Join",
        vec![seaglass_registry_model::ParameterDef::required(
            "join_type",
            seaglass_registry_model::ParameterType::Enum { options },
        )],
    )];
    for accepted in ["CROSS", "Inner", "outer", "FULL_OUTER"] {
        let violations = seaglass_config_nickel::checking::validate_pipeline_contracts(
            &pipeline_with_transform("Join", serde_json::json!({ "join_type": accepted })),
            &metadata,
        );
        assert!(violations.is_empty(), "{accepted}: {violations:?}");
    }
    let violations = seaglass_config_nickel::checking::validate_pipeline_contracts(
        &pipeline_with_transform("Join", serde_json::json!({ "join_type": "bogus" })),
        &metadata,
    );
    assert!(
        violations[0].message.contains("not in allowed values"),
        "{violations:?}"
    );
}
