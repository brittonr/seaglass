#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "aggregate oracle checks the complete fixture matrix or returned diagnostic set"
    )
)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "test fixture construction depends on non-const external or harness APIs"
    )
)]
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

    let violations =
        seaglass_config_nickel::checking::validate_pipeline_contracts(&pipeline, &metadata);

    assert!(violations.is_empty());
}

#[test]
fn registry_contract_accepts_the_deduplicate_subset_alias_only() {
    // `parse_deduplicate_params` reads `subset` when `columns` is absent, so `validate`
    // refused a pipeline that runs; a misspelling of either name is still unknown.
    let mut columns = required_string(COLUMNS_PARAM);
    columns.required = false;
    let metadata = vec![metadata("Deduplicate", vec![columns])];
    let pipeline = |params: serde_json::Value| {
        serde_json::json!({
            "version": PIPELINE_VERSION,
            "pipeline": [{
                "id": TEST_NODE_ID,
                "name": TEST_NODE_NAME,
                "transformations": [{ "type": "Deduplicate", "params": params }]
            }]
        })
    };

    let alias = seaglass_config_nickel::checking::validate_pipeline_contracts(
        &pipeline(serde_json::json!({ "subset": "[\"email\"]" })),
        &metadata,
    );
    let typo = seaglass_config_nickel::checking::validate_pipeline_contracts(
        &pipeline(serde_json::json!({ "colums": "email" })),
        &metadata,
    );

    let misplaced = seaglass_config_nickel::checking::validate_pipeline_contracts(
        &pipeline(serde_json::json!({ "column": "email" })),
        &metadata,
    );

    assert!(alias.is_empty(), "{alias:?}");
    assert_eq!(
        typo.iter().map(ToString::to_string).collect::<Vec<_>>(),
        ["[node_1] Deduplicate.colums: unknown parameter 'colums'"]
    );
    // A transformation field written inside `params` says where it belongs.
    assert_eq!(
        misplaced.iter().map(ToString::to_string).collect::<Vec<_>>(),
        ["[node_1] Deduplicate.column: unknown parameter 'column'; 'column' is a transformation field: write it next to `type`, not inside `params`"]
    );
}

#[test]
fn registry_contract_accepts_a_sort_column_fallback_only_for_a_real_column() {
    // `parse_sort_params` falls back to the transformation's `column`, so `validate`
    // refused `{"type": "Sort", "column": "n"}` even though the run sorted by `n`.
    // `*` and blanks are not columns: the runtime refuses them, so the contract must too.
    let metadata = vec![metadata("Sort", vec![required_string(COLUMNS_PARAM)])];
    let pipeline = |column: &str| {
        serde_json::json!({
            "version": PIPELINE_VERSION,
            "pipeline": [{
                "id": TEST_NODE_ID,
                "name": TEST_NODE_NAME,
                "transformations": [{ "type": "Sort", "column": column, "params": {} }]
            }]
        })
    };
    let violations = |column: &str| {
        seaglass_config_nickel::checking::validate_pipeline_contracts(&pipeline(column), &metadata)
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    };

    assert!(violations("n").is_empty(), "{:?}", violations("n"));
    assert_eq!(
        violations("*"),
        ["[node_1] Sort.columns: required parameter 'columns' is missing"]
    );
    assert_eq!(
        violations("  "),
        ["[node_1] Sort.columns: required parameter 'columns' is missing"]
    );
}

#[test]
fn registry_contracts_match_graph_cross_join_key_policy() {
    let metadata = vec![metadata(
        "Join",
        vec![
            required_string("join_type"),
            required_string("left_on"),
            required_string("right_on"),
        ],
    )];
    let operations = vec![operation_metadata(
        "Join",
        vec![
            parameter_field(
                "join_type",
                seaglass_registry_model::ParameterValueType::String,
                true,
            ),
            parameter_field(
                "left_on",
                seaglass_registry_model::ParameterValueType::String,
                true,
            ),
            parameter_field(
                "right_on",
                seaglass_registry_model::ParameterValueType::String,
                true,
            ),
        ],
    )];
    for join_type in ["cross", "CROSS"] {
        let pipeline = pipeline_with_transform("Join", serde_json::json!({"join_type": join_type}));
        assert!(
            seaglass_config_nickel::checking::validate_pipeline_contracts(&pipeline, &metadata)
                .is_empty()
        );
        assert!(
            seaglass_config_nickel::checking::validate_pipeline_contracts_from_operations(
                &pipeline,
                &operations
            )
            .is_empty()
        );
    }
    let inner = pipeline_with_transform("Join", serde_json::json!({"join_type": "inner"}));
    let required_metadata =
        seaglass_config_nickel::checking::validate_pipeline_contracts(&inner, &metadata);
    let required_operation =
        seaglass_config_nickel::checking::validate_pipeline_contracts_from_operations(
            &inner,
            &operations,
        );
    for violations in [&required_metadata, &required_operation] {
        assert_eq!(violations.len(), 2);
        assert!(violations
            .iter()
            .any(|violation| violation.message.contains("left_on")));
        assert!(violations
            .iter()
            .any(|violation| violation.message.contains("right_on")));
    }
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
                seaglass_registry_model::ParameterValueType::Array(Box::new(
                    seaglass_registry_model::ParameterValueType::Column,
                )),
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

    let violations = seaglass_config_nickel::checking::validate_pipeline_contracts_from_operations(
        &pipeline,
        &[operation],
    );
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
