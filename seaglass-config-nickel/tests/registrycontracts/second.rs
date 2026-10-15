#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "aggregate oracle checks the complete fixture matrix or returned diagnostic set"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "test fixture construction depends on non-const external or harness APIs"))]
fn registry_contract_accepts_declared_top_level_requiredness_fallbacks() {
    let metadata = vec![
        metadata(
            RENAME_COLUMN_TRANSFORM,
            vec![required_string(NEW_NAME_PARAM)],
        ),
        metadata(FILTER_TRANSFORM, vec![required_string(WHERE_CLAUSE_PARAM)]),
    ];
    let pipeline = serde_json::json!({
        "version": PIPELINE_VERSION,
        "pipeline": [{
            "id": TEST_NODE_ID,
            "name": TEST_NODE_NAME,
            "transformations": [
                {
                    "type": RENAME_COLUMN_TRANSFORM,
                    "new_column_name": "renamed"
                },
                {
                    "type": FILTER_TRANSFORM,
                    "where_clause": "active = true"
                },
                {
                    "type": FILTER_TRANSFORM,
                    "params": {
                        "condition": "amount > 0"
                    }
                }
            ]
        }]
    });

    let violations = seaglass_config_nickel::checking::validate_pipeline_contracts(&pipeline, &metadata);

    assert!(violations.is_empty());
}

#[test]
fn abi_operation_contract_rejects_array_and_object_parameter_classes() {
    let nested_fields = vec![parameter_field(
        "delimiter",
        seaglass_registry_model::ParameterValueType::String,
        true,
    )];
    let operation = operation_metadata(
        TYPE_CHECK_TRANSFORM,
        vec![
            parameter_field(
                COLUMNS_PARAM,
                seaglass_registry_model::ParameterValueType::Array(Box::new(seaglass_registry_model::ParameterValueType::Column)),
                true,
            ),
            parameter_field(
                OPTIONS_PARAM,
                seaglass_registry_model::ParameterValueType::Object(nested_fields),
                true,
            ),
        ],
    );
    let pipeline = pipeline_with_transform(
        TYPE_CHECK_TRANSFORM,
        serde_json::json!({
            COLUMNS_PARAM: ["name", 42],
            OPTIONS_PARAM: {},
        }),
    );

    let violations = seaglass_config_nickel::checking::validate_pipeline_contracts_from_operations(&pipeline, &[operation]);
    let messages: Vec<&str> = violations
        .iter()
        .map(|violation| violation.message.as_str())
        .collect();

    assert_eq!(violations.len(), EXPECTED_ABI_VIOLATION_COUNT);
    assert!(messages
        .iter()
        .any(|message| message.contains("expected a string")));
    assert!(messages
        .iter()
        .any(|message| message.contains("required object field")));
}

#[test]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::function_length, reason = "table-driven negative matrix keeps fixture setup and aggregate oracle together"))]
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
        transformations = [{ "type" = "plugin:tests.PluginOwned", params = { arbitrary = 42 } }],
      }],
    }
    "#;
    let legacy_unknown_plugin_source = r#"
    {
      version = "0.1.0",
      pipeline = [{
        id = "node-a",
        name = "checked",
        transformations = [{ "type" = "PluginOwned", params = { arbitrary = 42 } }],
      }],
    }
    "#;

    let error = seaglass_config_nickel::evaluate_pipeline_str::<serde_json::Value>(source)
        .must_err("typed evaluator should report registry semantic violations");
    let strict_missing_error = seaglass_config_nickel::evaluate_pipeline_strict_str::<serde_json::Value>(source)
        .must_err("strict evaluator should report registry semantic violations");
    let strict_valid = seaglass_config_nickel::evaluate_pipeline_strict_str::<serde_json::Value>(strict_valid_source)
        .must("strict evaluator should accept valid registry-backed params");
    let strict_malformed_error =
        seaglass_config_nickel::evaluate_pipeline_strict_str::<serde_json::Value>(strict_malformed_source)
            .must_err("strict evaluator should reject malformed registry-backed params");
    let declared_plugin = seaglass_config_nickel::evaluate_pipeline_strict_str::<serde_json::Value>(declared_plugin_source)
        .must("strict evaluator should preserve declared plugin transform markers");
    let legacy_strict_error =
        seaglass_config_nickel::evaluate_pipeline_strict_str::<serde_json::Value>(legacy_unknown_plugin_source)
            .must_err("strict evaluator should reject unqualified legacy plugin names");
    let legacy_compat = seaglass_config_nickel::evaluate_pipeline_str::<serde_json::Value>(legacy_unknown_plugin_source)
        .must("compatibility evaluator should preserve unqualified legacy plugin names");
    let message = error.to_string();
    let strict_missing_message = strict_missing_error.to_string();
    let strict_malformed_message = strict_malformed_error.to_string();
    let legacy_strict_message = legacy_strict_error.to_string();

    assert!(message.contains(EVALUATOR_TRANSFORM));
    assert!(message.contains(NEW_NAME_PARAM));
    assert!(strict_missing_message.contains(EVALUATOR_TRANSFORM));
    assert!(strict_missing_message.contains(NEW_NAME_PARAM));
    assert_eq!(
        strict_valid["pipeline"][0]["transformations"][0]["params"][NEW_NAME_PARAM],
        "renamed"
    );
    assert!(strict_malformed_message.contains("String"));
    assert!(legacy_strict_message.contains(LEGACY_UNKNOWN_PLUGIN_TRANSFORM));
    assert!(legacy_strict_message.contains("not a known built-in or registry transform"));
    assert_eq!(
        declared_plugin["pipeline"][0]["transformations"][0]["type"],
        DECLARED_PLUGIN_TRANSFORM
    );
    assert_eq!(
        legacy_compat["pipeline"][0]["transformations"][0]["type"],
        LEGACY_UNKNOWN_PLUGIN_TRANSFORM
    );
}
