#[test]
fn provider_registry_crate_root_compatibility_export_registers_manifest() {
    let mut registry = super::AbiProviderRegistry::new();
    let manifest = static_manifest_with_operation(OperationManifestRequest {
        provider: "compat-provider",
        operation: "compat_operation",
    });

    let register_result = registry.register_manifest(manifest);
    let resolved = registry.resolve_operation("compat_operation");

    assert!(register_result.is_ok());
    assert!(matches!(
        resolved,
        Some((ref manifest, ref operation))
            if manifest.provider.name == "compat-provider"
                && operation.name == "compat_operation"
    ));
}

#[test]
fn provider_registry_rejects_duplicate_endpoint_identities_and_mode_mismatch() {
    let mut registry = super::AbiProviderRegistry::new();
    let manifest = static_manifest_with_endpoints(
        "fixture-provider",
        vec![endpoint_metadata(
            "read_parquet",
            crate::EndpointMode::Source,
        )],
        vec![endpoint_metadata(
            "write_parquet",
            crate::EndpointMode::Sink,
        )],
    );
    let first = registry.register_manifest(manifest);
    let duplicate_source = registry.register_manifest(static_manifest_with_endpoints(
        "fixture-provider-2",
        vec![
            endpoint_metadata("read_parquet", crate::EndpointMode::Source),
            endpoint_metadata("read_parquet", crate::EndpointMode::Source),
        ],
        Vec::new(),
    ));
    let duplicate_sink = registry.register_manifest(static_manifest_with_endpoints(
        "fixture-provider-3",
        Vec::new(),
        vec![
            endpoint_metadata("write_parquet", crate::EndpointMode::Sink),
            endpoint_metadata("write_parquet", crate::EndpointMode::Sink),
        ],
    ));
    let wrong_mode = registry.register_manifest(static_manifest_with_endpoints(
        "fixture-provider-4",
        vec![endpoint_metadata(
            "declared_sink",
            crate::EndpointMode::Sink,
        )],
        Vec::new(),
    ));

    assert!(first.is_ok());
    assert!(matches!(
        duplicate_source,
        Err(crate::TransformRegistryError::DuplicateProviderSourceEndpointName { .. })
    ));
    assert!(matches!(
        duplicate_sink,
        Err(crate::TransformRegistryError::DuplicateProviderSinkEndpointName { .. })
    ));
    assert!(matches!(
        wrong_mode,
        Err(crate::TransformRegistryError::ProviderEndpointModeMismatch { .. })
    ));
}

#[test]
fn provider_registry_namespaces_operation_aliases_by_provider() {
    let mut registry = super::AbiProviderRegistry::new();
    let first = static_manifest_with_operation(OperationManifestRequest {
        provider: "first-provider",
        operation: "shared_operation",
    });
    let second = static_manifest_with_operation(OperationManifestRequest {
        provider: "other-provider",
        operation: "shared_operation",
    });

    let first_result = registry.register_manifest(first);
    let second_result = registry.register_manifest(second);
    let operation_ids: Vec<String> = registry
        .list_operation_ids()
        .into_iter()
        .map(|id| id.canonical_name())
        .collect();
    let provider_resolved =
        registry.resolve_provider_operation("other-provider", "shared_operation");
    let ambiguous_compat = registry.resolve_operation("shared_operation");

    assert!(first_result.is_ok());
    assert!(second_result.is_ok());
    assert_eq!(
        operation_ids,
        vec![
            "first-provider/shared_operation".to_string(),
            "other-provider/shared_operation".to_string()
        ]
    );
    assert!(matches!(
        provider_resolved,
        Some((ref manifest, ref operation))
            if manifest.provider.name == "other-provider"
                && operation.name == "shared_operation"
    ));
    assert!(ambiguous_compat.is_none());
}

#[test]
fn provider_registry_rejects_duplicate_provider_and_operation_identities() {
    let mut registry = super::AbiProviderRegistry::new();
    let manifest = static_manifest_with_operation(OperationManifestRequest {
        provider: "first-provider",
        operation: "shared_operation",
    });
    let duplicate_provider = manifest.clone();
    let mut duplicate_identity = static_manifest_with_operation(OperationManifestRequest {
        provider: "identity-provider",
        operation: "same",
    });
    let duplicate_operation = duplicate_identity.operations[0].clone();
    duplicate_identity.operations.push(duplicate_operation);

    let first = registry.register_manifest(manifest);
    let provider_duplicate = registry.register_manifest(duplicate_provider);
    let operation_duplicate = registry.register_manifest(duplicate_identity);

    assert!(first.is_ok());
    assert!(matches!(
        provider_duplicate,
        Err(crate::TransformRegistryError::DuplicateProviderName { .. })
    ));
    assert!(matches!(
        operation_duplicate,
        Err(crate::TransformRegistryError::DuplicateProviderOperationName { .. })
    ));
}

#[test]
fn provider_registry_resolves_operation_for_receipt_material() {
    let mut registry = super::AbiProviderRegistry::new();
    let operation = crate::operation_metadata_from_registry_metadata(&metadata(
        "hello_provider_echo",
        crate::TransformationCategory::String,
    ));
    let manifest = crate::PluginManifest {
        abi_version: crate::PLUGIN_ABI_VERSION.to_string(),
        provider: provider_metadata(ProviderFixtureRequest {
            name: "hello-provider",
            version: DOGFOOD_PROVIDER_VERSION,
            capabilities: vec![crate::ProviderCapability::PureTransformPlan],
        }),
        operations: vec![operation],
        source_endpoints: Vec::new(),
        sink_endpoints: Vec::new(),
        transform_endpoints: Vec::new(),
    };

    let register_result = registry.register_manifest(manifest);
    let (provider, operation) = registry
        .resolve_operation("hello_provider_echo")
        .expect("provider registry resolves inserted operation");
    let receipt = crate::ExecutionReceipt {
        provider: provider.provider.name.clone(),
        provider_version: provider.provider.version.clone(),
        abi_version: provider.abi_version.clone(),
        operation: operation.name.clone(),
        mode: crate::ExecutionMode::PlanLowered,
        product_kind: Some(crate::ProductKind::DeclarativeTransformPlanProvider),
        artifact_fingerprint: None,
        manifest_fingerprint: None,
        policy_fingerprint: None,
        runtime_budget_identity: None,
        adapter_fingerprint: None,
        params_hash: "params:hello".to_string(),
        input_schema_hash: Some("schema:input".to_string()),
        input_data_hash: None,
        plan_hash: Some("plan:hello".to_string()),
        runner_hash: None,
        output_schema_hash: Some("schema:output".to_string()),
        output_data_hash: None,
        capabilities_used: operation.capabilities.clone(),
        cache_decision: crate::CacheDecision::Stored,
        cache_denial_reason: None,
        endpoint_ref: None,
        credential_ref_hash: None,
        idempotency_key: None,
        transaction_ref: None,
        status: crate::ExecutionReceiptStatus::Succeeded,
        diagnostics: Vec::new(),
        provenance_edges: Vec::new(),
    };

    assert!(register_result.is_ok());
    assert_eq!(
        provider.provider.adapter,
        crate::ProviderAdapterKind::StaticNative
    );
    assert_eq!(operation.name, "hello_provider_echo");
    assert_eq!(receipt.provider, "hello-provider");
    assert_eq!(receipt.provider_version, DOGFOOD_PROVIDER_VERSION);
    assert_eq!(receipt.abi_version, crate::PLUGIN_ABI_VERSION);
    assert_eq!(receipt.mode, crate::ExecutionMode::PlanLowered);
    assert_eq!(
        receipt.capabilities_used,
        vec![crate::ProviderCapability::PureTransformPlan]
    );
    assert_eq!(receipt.cache_decision, crate::CacheDecision::Stored);
    assert!(receipt.plan_hash.is_some());
    assert!(receipt.output_schema_hash.is_some());
}
