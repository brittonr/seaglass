#[test]
fn postgres_provider_manifest_declares_authority() {
    let provider = postgres_provider();
    let manifest = provider.manifest();
    assert_eq!(manifest.provider.name, POSTGRES_PROVIDER_NAME);
    assert_eq!(
        manifest.provider.adapter,
        ProviderAdapterKind::TrustedNative
    );
    assert!(
        manifest
            .provider
            .capabilities
            .contains(&ProviderCapability::Network)
    );
    assert!(
        manifest
            .provider
            .capabilities
            .contains(&ProviderCapability::CredentialRef)
    );
    assert!(
        manifest
            .provider
            .capabilities
            .contains(&ProviderCapability::TransactionalWrite)
    );
    assert_eq!(manifest.source_endpoints[0].name, POSTGRES_SOURCE_ENDPOINT);
    assert_eq!(manifest.sink_endpoints[0].name, POSTGRES_SINK_ENDPOINT);
    assert!(manifest.source_endpoints[0].sink_declaration.is_none());
    assert!(manifest.sink_endpoints[0].sink_declaration.is_some());
    assert!(
        manifest.sink_endpoints[0]
            .capabilities
            .contains(&ProviderCapability::TransactionalWrite)
    );
}

#[test]
fn postgres_provider_reads_table_and_redacts_receipt_material() -> Result<(), String> {
    let provider = postgres_provider();
    let mut params = postgres_params();
    params.insert(
        POSTGRES_TABLE_PARAM.to_string(),
        AbiValue::String("people".to_string()),
    );
    let source = provider
        .source(&SourceRequest {
            provider: POSTGRES_PROVIDER_NAME.to_string(),
            endpoint: POSTGRES_SOURCE_ENDPOINT.to_string(),
            params,
            limits: postgres_abi_limits(),
            allowed_capabilities: postgres_capabilities(ProviderCapability::SourceRead),
        })
        .map_err(|error| error.to_string())?;
    assert_eq!(source.output.bytes, Some(b"postgres-source".to_vec()));
    assert_eq!(source.output.row_count, Some(2));
    assert_eq!(source.receipt.mode, ExecutionMode::SourceRead);
    assert!(source.receipt.credential_ref_hash.is_some());
    let receipt = serde_json::to_string(&source.receipt).map_err(|error| error.to_string())?;
    assert!(!receipt.contains("cred://postgres/analytics"));
    assert!(!receipt.contains("warehouse.internal"));
    assert!(!receipt.contains("people"));
    Ok(())
}

#[test]
fn postgres_provider_accepts_only_allowlisted_read_query_hash() -> Result<(), String> {
    let provider = postgres_provider();
    let mut params = postgres_params();
    params.insert(
        POSTGRES_QUERY_PARAM.to_string(),
        AbiValue::String("SELECT id FROM people".to_string()),
    );
    assert!(
        provider
            .source(&SourceRequest {
                provider: POSTGRES_PROVIDER_NAME.to_string(),
                endpoint: POSTGRES_SOURCE_ENDPOINT.to_string(),
                params,
                limits: postgres_abi_limits(),
                allowed_capabilities: postgres_capabilities(ProviderCapability::SourceRead),
            })
            .is_ok()
    );

    let mut denied = postgres_params();
    denied.insert(
        POSTGRES_QUERY_PARAM.to_string(),
        AbiValue::String("SELECT email FROM people".to_string()),
    );
    assert!(
        provider
            .source(&SourceRequest {
                provider: POSTGRES_PROVIDER_NAME.to_string(),
                endpoint: POSTGRES_SOURCE_ENDPOINT.to_string(),
                params: denied,
                limits: postgres_abi_limits(),
                allowed_capabilities: postgres_capabilities(ProviderCapability::SourceRead),
            })
            .is_err()
    );
    Ok(())
}

#[test]
fn postgres_provider_discovers_schema_with_redacted_identity() -> Result<(), String> {
    let provider = postgres_provider();
    let mut params = postgres_params();
    params.insert(
        POSTGRES_TABLE_PARAM.to_string(),
        AbiValue::String("people".to_string()),
    );

    let discovery = provider
        .discover_schema(
            &params,
            &postgres_capabilities(ProviderCapability::SourceRead),
        )
        .map_err(|error| error.to_string())?;

    assert_eq!(discovery.schema.fields.len(), 2);
    assert_eq!(discovery.schema_hash.len(), 16);
    assert_eq!(discovery.table_identity_hash.len(), 16);
    let receipt = serde_json::to_string(&discovery).map_err(|error| error.to_string())?;
    assert!(!receipt.contains("warehouse.internal"));
    assert!(!receipt.contains("cred://postgres/analytics"));
    Ok(())
}
