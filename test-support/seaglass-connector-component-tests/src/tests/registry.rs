#[test]
fn metadata_lookup_and_inventory_are_deterministic() {
    let registry = InMemoryTransformRegistry::with_limits(test_limits(SMALL_MAX_ENTRIES));
    let zulu = metadata("Zulu", TransformationCategory::String);
    let alpha = metadata("Alpha", TransformationCategory::Numeric);

    let zulu_result = registry.register_metadata(zulu.clone());
    let alpha_result = registry.register_metadata(alpha.clone());
    let fetched_alpha = registry.require_metadata("Alpha");
    let names: Vec<String> = registry
        .list_metadata()
        .unwrap_or_default()
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    let numeric_names: Vec<String> = registry
        .list_metadata_by_category(&TransformationCategory::Numeric)
        .unwrap_or_default()
        .into_iter()
        .map(|entry| entry.name)
        .collect();

    assert!(zulu_result.is_ok());
    assert!(alpha_result.is_ok());
    assert!(matches!(fetched_alpha, Ok(ref entry) if entry.name == alpha.name));
    assert_eq!(names, vec!["Alpha".to_string(), "Zulu".to_string()]);
    assert_eq!(numeric_names, vec!["Alpha".to_string()]);
}

#[test]
fn provider_registration_uses_metadata_trait() {
    let registry = InMemoryTransformRegistry::with_limits(test_limits(SMALL_MAX_ENTRIES));
    let provider = StaticProvider {
        metadata: metadata("Provided", TransformationCategory::Data),
    };

    let result = registry.register_provider(&provider);
    let fetched = registry.require_metadata("Provided");

    assert!(result.is_ok());
    assert!(matches!(fetched, Ok(ref entry) if entry.name == "Provided"));
}

#[test]
fn static_native_loader_exposes_registry_entries_as_abi_manifest() {
    let registry = InMemoryTransformRegistry::with_limits(test_limits(SMALL_MAX_ENTRIES));
    let zulu = registry.register_metadata(metadata("Zulu", TransformationCategory::String));
    let alpha = registry.register_metadata(metadata("Alpha", TransformationCategory::Numeric));
    let loader = StaticNativeProviderLoader::builtin();

    let manifest = loader.load_manifest(&registry);

    assert!(zulu.is_ok());
    assert!(alpha.is_ok());
    assert!(matches!(
        manifest,
        Ok(ref manifest)
            if manifest.provider.adapter == ProviderAdapterKind::StaticNative
                && manifest.provider.capabilities == vec![ProviderCapability::PureTransformPlan]
                && manifest.operations.iter().map(|operation| operation.name.as_str()).collect::<Vec<_>>() == vec!["Alpha", "Zulu"]
                && manifest.operations.iter().all(|operation| operation.capabilities == vec![ProviderCapability::PureTransformPlan])
                && manifest.source_endpoints.is_empty()
                && manifest.sink_endpoints.is_empty()
    ));
}

#[test]
fn duplicate_names_are_rejected() {
    let registry = InMemoryTransformRegistry::with_limits(test_limits(SMALL_MAX_ENTRIES));
    let first = registry.register_metadata(metadata("Duplicate", TransformationCategory::String));
    let duplicate =
        registry.register_metadata(metadata("Duplicate", TransformationCategory::Numeric));

    assert!(first.is_ok());
    assert!(matches!(
        duplicate,
        Err(TransformRegistryError::DuplicateTransformationName { ref name }) if name == "Duplicate"
    ));
}

#[test]
fn invalid_parameter_schema_is_rejected() {
    let mut invalid = metadata("InvalidSchema", TransformationCategory::String);
    invalid.parameters = vec![required_param("")];
    let registry = InMemoryTransformRegistry::new();

    let result = registry.register_metadata(invalid);

    assert!(matches!(
        result,
        Err(TransformRegistryError::InvalidParameterSchema { ref transformation, .. })
            if transformation == "InvalidSchema"
    ));
}

#[test]
fn duplicate_parameter_schema_is_rejected() {
    let mut invalid = metadata("DuplicateParam", TransformationCategory::String);
    invalid.parameters = vec![required_param("column"), required_param("column")];
    let registry = InMemoryTransformRegistry::new();

    let result = registry.register_metadata(invalid);

    assert!(matches!(
        result,
        Err(TransformRegistryError::InvalidParameterSchema { ref transformation, ref reason })
            if transformation == "DuplicateParam" && reason.contains("duplicate parameter name")
    ));
}

#[test]
fn required_parameter_validation_rejects_missing_values() {
    let mut entry = metadata("NeedsColumn", TransformationCategory::String);
    entry.parameters = vec![required_param("column")];
    let values = ParameterValues::new();

    let result = validate_required_parameters(&entry, &values);

    assert!(matches!(
        result,
        Err(TransformRegistryError::MissingRequiredParameter { ref transformation, ref parameter })
            if transformation == "NeedsColumn" && parameter == "column"
    ));
}

#[test]
fn required_parameter_validation_accepts_present_values() {
    let mut entry = metadata("NeedsColumn", TransformationCategory::String);
    entry.parameters = vec![required_param("column")];
    let mut values = ParameterValues::new();
    let previous = values.insert("column".to_string(), "name".to_string());

    let result = validate_required_parameters(&entry, &values);

    assert!(previous.is_none());
    assert!(result.is_ok());
}

#[test]
fn registry_capacity_is_rejected() {
    let registry = InMemoryTransformRegistry::with_limits(test_limits(SMALL_MAX_ENTRIES));
    let alpha = registry.register_metadata(metadata("Alpha", TransformationCategory::String));
    let beta = registry.register_metadata(metadata("Beta", TransformationCategory::String));
    let overflow = registry.register_metadata(metadata("Gamma", TransformationCategory::String));

    assert!(alpha.is_ok());
    assert!(beta.is_ok());
    assert!(matches!(
        overflow,
        Err(TransformRegistryError::RegistryCapacityReached { ref name, max_entries })
            if name == "Gamma" && max_entries == limit_as_usize(SMALL_MAX_ENTRIES)
    ));
}

#[test]
fn long_names_are_rejected() {
    let registry =
        InMemoryTransformRegistry::with_limits(RegistryLimits::new(RegistryLimitValues {
            max_entries: SMALL_MAX_ENTRIES,
            max_name_bytes: SHORT_NAME_LIMIT_BYTES,
        }));
    let long_name = "LongNameValue";

    let result = registry.register_metadata(metadata(long_name, TransformationCategory::String));

    assert!(matches!(
        result,
        Err(TransformRegistryError::TransformationNameTooLong { ref name, max_bytes, .. })
            if name == long_name && max_bytes == limit_as_usize(SHORT_NAME_LIMIT_BYTES)
    ));
}

#[test]
fn missing_metadata_lookup_reports_not_found() {
    let registry = InMemoryTransformRegistry::new();

    let result = registry.require_metadata("Missing");

    assert!(matches!(
        result,
        Err(TransformRegistryError::TransformationNotFound { ref name }) if name == "Missing"
    ));
}
