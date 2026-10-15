#[cfg(feature = "http-webhook-adapter")]
#[test]
fn http_webhook_provider_manifest_declares_authority() {
    let manifest = http_webhook_provider().manifest();
    assert_eq!(manifest.provider.name, HTTP_WEBHOOK_PROVIDER_NAME);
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
    assert_eq!(
        manifest.source_endpoints[0].name,
        HTTP_WEBHOOK_SOURCE_ENDPOINT
    );
    assert_eq!(manifest.sink_endpoints[0].name, HTTP_WEBHOOK_SINK_ENDPOINT);
    assert!(manifest.source_endpoints[0].sink_declaration.is_none());
    assert!(manifest.sink_endpoints[0].sink_declaration.is_some());
}

#[cfg(feature = "http-webhook-adapter")]
#[test]
fn http_webhook_source_reads_bounded_response_and_redacts_receipt() -> Result<(), String> {
    let provider = http_webhook_provider();
    let source = provider
        .source(&SourceRequest {
            provider: HTTP_WEBHOOK_PROVIDER_NAME.to_string(),
            endpoint: HTTP_WEBHOOK_SOURCE_ENDPOINT.to_string(),
            params: http_webhook_params!("customers-export", "internal-api", HTTP_METHOD_GET),
            limits: http_webhook_limits(),
            allowed_capabilities: http_webhook_capabilities(ProviderCapability::SourceRead),
        })
        .map_err(|error| error.to_string())?;
    assert_eq!(
        source.output.bytes,
        Some(br#"[{"id":1,"name":"Ada"},{"id":2,"name":"Grace"}]"#.to_vec())
    );
    assert_eq!(source.output.row_count, Some(2));
    assert_eq!(source.receipt.mode, ExecutionMode::SourceRead);
    assert!(source.receipt.credential_ref_hash.is_some());
    let receipt = serde_json::to_string(&source.receipt).map_err(|error| error.to_string())?;
    assert!(!receipt.contains("cred://http/internal-api"));
    assert!(!receipt.contains("customers-export"));
    assert!(!receipt.contains("internal-api"));
    assert!(receipt.contains("response_shape_hash="));
    assert!(receipt.contains("response_envelope_hash="));
    assert!(!receipt.contains("customers-json-v1"));
    assert!(!receipt.contains("json_array"));
    assert!(!receipt.contains("response-fixture-1"));
    Ok(())
}

#[cfg(feature = "http-webhook-adapter")]
#[test]
fn http_webhook_source_reads_approved_paginated_page_with_redacted_handle() -> Result<(), String> {
    let provider = http_webhook_provider();
    let mut params = http_webhook_params!("customers-export", "internal-api", HTTP_METHOD_GET);
    params.insert(
        HTTP_PAGINATION_MODE_PARAM.to_string(),
        AbiValue::String(HTTP_PAGINATION_PAGE_TOKEN.to_string()),
    );
    params.insert(
        HTTP_PAGE_HANDLE_PARAM.to_string(),
        AbiValue::String("page-handle:customers:2".to_string()),
    );
    let source = provider
        .source(&SourceRequest {
            provider: HTTP_WEBHOOK_PROVIDER_NAME.to_string(),
            endpoint: HTTP_WEBHOOK_SOURCE_ENDPOINT.to_string(),
            params,
            limits: http_webhook_limits(),
            allowed_capabilities: http_webhook_capabilities(ProviderCapability::SourceRead),
        })
        .map_err(|error| error.to_string())?;
    let receipt = serde_json::to_string(&source.receipt).map_err(|error| error.to_string())?;
    assert!(receipt.contains("response_contract_hash="));
    assert!(receipt.contains("pagination_mode_hash="));
    assert!(receipt.contains("page_handle_hash="));
    assert!(!receipt.contains("customers-contract-v1"));
    assert!(!receipt.contains("page-handle:customers:2"));
    Ok(())
}

#[cfg(feature = "http-webhook-adapter")]
#[test]
fn http_webhook_sink_delivers_with_idempotency_and_redacted_receipt() -> Result<(), String> {
    let provider = http_webhook_provider();
    let mut params = http_webhook_params!("alerts-webhook", "ops-webhook", HTTP_METHOD_POST);
    params.insert(
        HTTP_IDEMPOTENCY_KEY_PARAM.to_string(),
        AbiValue::String("deliver-2026-05-12".to_string()),
    );
    let sink = provider
        .sink(&SinkRequest {
            provider: HTTP_WEBHOOK_PROVIDER_NAME.to_string(),
            endpoint: HTTP_WEBHOOK_SINK_ENDPOINT.to_string(),
            params,
            input: data_payload(b"payload".to_vec()),
            limits: http_webhook_limits(),
            allowed_capabilities: http_webhook_capabilities(ProviderCapability::SinkWrite),
        })
        .map_err(|error| error.to_string())?;
    assert_eq!(sink.receipt.mode, ExecutionMode::SinkWrite);
    assert!(sink.receipt.idempotency_key.is_some());
    let receipt = serde_json::to_string(&sink.receipt).map_err(|error| error.to_string())?;
    assert!(!receipt.contains("alerts-webhook"));
    assert!(!receipt.contains("ops-webhook"));
    assert!(!receipt.contains("deliver-2026-05-12"));
    assert!(!receipt.contains("delivery-fixture-1"));
    Ok(())
}

#[cfg(feature = "http-webhook-adapter")]
#[test]
fn http_webhook_sink_delivers_without_credential_when_policy_permits() -> Result<(), String> {
    let client = FakeHttpWebhookClient::default();
    let deliveries = client.deliveries.clone();
    let provider = http_webhook_provider_with_client(client);
    let mut params = http_webhook_params!("alerts-webhook", "ops-webhook", HTTP_METHOD_POST);
    let removed = params.remove(HTTP_CREDENTIAL_REF_PARAM);
    assert!(removed.is_some());
    params.insert(
        HTTP_IDEMPOTENCY_KEY_PARAM.to_string(),
        AbiValue::String("deliver-2026-05-12".to_string()),
    );
    let sink = provider
        .sink(&SinkRequest {
            provider: HTTP_WEBHOOK_PROVIDER_NAME.to_string(),
            endpoint: HTTP_WEBHOOK_SINK_ENDPOINT.to_string(),
            params,
            input: data_payload(b"payload".to_vec()),
            limits: http_webhook_limits(),
            allowed_capabilities: vec![ProviderCapability::SinkWrite, ProviderCapability::Network],
        })
        .map_err(|error| error.to_string())?;

    assert_eq!(
        deliveries.lock().map_err(|error| error.to_string())?.len(),
        1
    );
    assert!(
        !sink
            .receipt
            .capabilities_used
            .contains(&ProviderCapability::CredentialRef)
    );
    assert!(sink.receipt.credential_ref_hash.is_none());
    Ok(())
}

#[cfg(feature = "http-webhook-adapter")]
#[test]
fn http_webhook_sink_rejects_missing_credential_capability_before_delivery() {
    let client = FakeHttpWebhookClient::default();
    let deliveries = client.deliveries.clone();
    let provider = http_webhook_provider_with_client(client);
    let mut params = http_webhook_params!("alerts-webhook", "ops-webhook", HTTP_METHOD_POST);
    params.insert(
        HTTP_IDEMPOTENCY_KEY_PARAM.to_string(),
        AbiValue::String("deliver-2026-05-12".to_string()),
    );

    let result = provider.sink(&SinkRequest {
        provider: HTTP_WEBHOOK_PROVIDER_NAME.to_string(),
        endpoint: HTTP_WEBHOOK_SINK_ENDPOINT.to_string(),
        params,
        input: data_payload(b"payload".to_vec()),
        limits: http_webhook_limits(),
        allowed_capabilities: vec![ProviderCapability::SinkWrite, ProviderCapability::Network],
    });

    assert!(result.is_err());
    assert_eq!(deliveries.lock().expect("deliveries lock").len(), 0);
}
