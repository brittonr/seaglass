#[test]
fn dynamic_pipeline_contract_wraps_static_transform_contracts() {
    let metadata = vec![metadata(
        RENAME_COLUMN_TRANSFORM,
        vec![required_string(NEW_NAME_PARAM)],
    )];
    let dynamic_contract = seaglass_config_nickel::generation::build_dynamic_pipeline_contract(seaglass_config_nickel::contracts::PIPELINE, &metadata);

    assert!(dynamic_contract.contains(STRICT_DYNAMIC_TRANSFORM_WRAPPER));
    assert!(dynamic_contract.contains(COMPAT_DYNAMIC_TRANSFORM_WRAPPER));
    assert!(dynamic_contract.contains(STRICT_BASE_COMPOSITION));
    assert!(dynamic_contract.contains(COMPAT_BASE_COMPOSITION));
    assert!(dynamic_contract.contains(STRICT_DYNAMIC_ARRAY_REFERENCE));
    assert!(dynamic_contract.contains(COMPAT_DYNAMIC_ARRAY_REFERENCE));
    assert!(!dynamic_contract.contains(HAND_COPIED_TRANSFORM_RECORD));
}

#[test]
fn registry_metadata_generates_deterministic_param_contract_shapes() {
    let transform_metadata = metadata(
        TYPE_CHECK_TRANSFORM,
        vec![
            required_string(NEW_NAME_PARAM),
            required_integer(AGE_PARAM),
            required_boolean(ENABLED_PARAM),
            required_enum(MODE_PARAM),
            required_regex(PATTERN_PARAM),
            optional_string(OPTIONAL_PARAM, OPTIONAL_DEFAULT_VALUE),
        ],
    );
    let first = seaglass_config_nickel::generation::generate_params_contract(&transform_metadata);
    let second = seaglass_config_nickel::generation::generate_params_contract(&transform_metadata);
    let looked_up = seaglass_config_nickel::generation::transformation_contract_source(TYPE_CHECK_TRANSFORM, &[transform_metadata])
        .must("registry transform should have a generated contract");

    assert_eq!(first, second);
    assert_eq!(looked_up, first);
    assert!(first.contains(NEW_NAME_PARAM));
    assert!(first.contains(AGE_PARAM));
    assert!(first.contains(ENABLED_PARAM));
    assert!(first.contains(MODE_PARAM));
    assert!(first.contains(PATTERN_PARAM));
    assert!(first.contains(OPTIONAL_PARAM));
    assert!(first.contains(NICKEL_OPTIONAL_MARKER));
    assert!(first.contains(OPTIONAL_DEFAULT_VALUE));
}

#[test]
fn abi_operation_generation_records_array_and_object_param_names() {
    let nested_fields = vec![parameter_field(
        DELIMITER_FIELD,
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
    let contract = seaglass_config_nickel::generation::generate_operation_params_contract(&operation);

    assert!(contract.contains(COLUMNS_PARAM));
    assert!(contract.contains(OPTIONS_PARAM));
}

#[test]
fn stdlib_helper_drift_guard_accepts_registry_owned_helpers() {
    let failures = helper_drift_failures(STDLIB_TRANSFORMS_SOURCE, HELPER_DRIFT_CASES);

    assert!(
        failures.is_empty(),
        "stdlib helper drift failures: {}",
        failures.join("; ")
    );
}

#[test]
fn stdlib_helper_drift_guard_reports_missing_param_names() {
    let broken_source = STDLIB_TRANSFORMS_SOURCE.replace(NEW_NAME_PARAM, STALE_HELPER_PARAM);
    let failures = helper_drift_failures(&broken_source, HELPER_DRIFT_CASES);

    assert!(failures.iter().any(
        |failure| failure.contains(RENAME_COLUMN_TRANSFORM) && failure.contains(NEW_NAME_PARAM)
    ));
}

#[test]
fn registry_contract_accepts_required_string() {
    let metadata = vec![metadata(
        RENAME_COLUMN_TRANSFORM,
        vec![required_string(NEW_NAME_PARAM)],
    )];
    let pipeline = pipeline_with_params(serde_json::json!({NEW_NAME_PARAM: "renamed"}));
    let compatibility_violations = seaglass_config_nickel::checking::validate_pipeline_contracts(&pipeline, &metadata);
    let owner_violations = seaglass_config_nickel::checking::validation_owner::validate_pipeline_contracts(&pipeline, &metadata);

    assert!(compatibility_violations.is_empty());
    assert!(owner_violations.is_empty());
}

#[test]
fn registry_contract_rejects_missing_required_param() {
    let metadata = vec![metadata(
        RENAME_COLUMN_TRANSFORM,
        vec![required_string(NEW_NAME_PARAM)],
    )];
    let violations = seaglass_config_nickel::checking::validate_pipeline_contracts(&pipeline_with_params(serde_json::json!({})), &metadata);

    assert_eq!(violations.len(), EXPECTED_SINGLE_VIOLATION_COUNT);
    assert!(violations[0].message.contains(NEW_NAME_PARAM));
}

#[test]
fn registry_contract_owner_rejects_type_mismatches() {
    let metadata = vec![metadata(
        TYPE_CHECK_TRANSFORM,
        vec![
            required_integer(AGE_PARAM),
            required_boolean(ENABLED_PARAM),
            required_enum(MODE_PARAM),
        ],
    )];
    let pipeline = pipeline_with_transform(
        TYPE_CHECK_TRANSFORM,
        serde_json::json!({
            AGE_PARAM: INVALID_INTEGER_VALUE,
            ENABLED_PARAM: INVALID_BOOLEAN_VALUE,
            MODE_PARAM: UNSUPPORTED_MODE,
        }),
    );

    let compatibility_violations = seaglass_config_nickel::checking::validate_pipeline_contracts(&pipeline, &metadata);
    let owner_violations = seaglass_config_nickel::checking::validation_owner::validate_pipeline_contracts(&pipeline, &metadata);
    let owner_messages: Vec<&str> = owner_violations
        .iter()
        .map(|violation| violation.message.as_str())
        .collect();

    assert_eq!(
        compatibility_violations.len(),
        EXPECTED_TYPE_VIOLATION_COUNT
    );
    assert_eq!(owner_violations.len(), EXPECTED_TYPE_VIOLATION_COUNT);
    assert!(owner_messages
        .iter()
        .any(|message| message.contains("expected an integer")));
    assert!(owner_messages
        .iter()
        .any(|message| message.contains("expected 'true' or 'false'")));
    assert!(owner_messages
        .iter()
        .any(|message| message.contains("not in allowed values")));
}

#[test]
fn registry_contract_rejects_number_and_regex_failures() {
    let metadata = vec![metadata(
        TYPE_CHECK_TRANSFORM,
        vec![required_number(RATIO_PARAM), required_regex(PATTERN_PARAM)],
    )];
    let pipeline = pipeline_with_transform(
        TYPE_CHECK_TRANSFORM,
        serde_json::json!({
            RATIO_PARAM: "2.5",
            PATTERN_PARAM: "[",
        }),
    );

    let violations = seaglass_config_nickel::checking::validate_pipeline_contracts(&pipeline, &metadata);
    let messages: Vec<&str> = violations
        .iter()
        .map(|violation| violation.message.as_str())
        .collect();

    assert_eq!(violations.len(), EXPECTED_ABI_VIOLATION_COUNT);
    assert!(messages
        .iter()
        .any(|message| message.contains("exceeds maximum")));
    assert!(messages
        .iter()
        .any(|message| message.contains("invalid regex")));
}
