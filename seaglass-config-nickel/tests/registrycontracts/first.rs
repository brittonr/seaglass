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
fn registry_contract_rejects_empty_regexes() {
    let metadata = vec![metadata(
        TYPE_CHECK_TRANSFORM,
        vec![required_regex(PATTERN_PARAM)],
    )];
    let pipeline = pipeline_with_transform(
        TYPE_CHECK_TRANSFORM,
        serde_json::json!({ PATTERN_PARAM: "" }),
    );

    let violations = seaglass_config_nickel::checking::validate_pipeline_contracts(&pipeline, &metadata);
    assert_eq!(violations.len(), EXPECTED_SINGLE_VIOLATION_COUNT);
    assert!(
        violations[0].message.contains("cannot be empty"),
        "{}",
        violations[0].message
    );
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
