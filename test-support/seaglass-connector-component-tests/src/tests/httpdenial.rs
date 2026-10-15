#[cfg(feature = "http-webhook-adapter")]
#[test]
fn http_webhook_rejects_identity_network_and_raw_authority_policy() {
    let provider = http_webhook_provider();
    let denied_template = http_webhook_params!("unknown-template", "internal-api", HTTP_METHOD_GET);
    assert!(
        provider
            .source(&SourceRequest {
                provider: HTTP_WEBHOOK_PROVIDER_NAME.to_string(),
                endpoint: HTTP_WEBHOOK_SOURCE_ENDPOINT.to_string(),
                params: denied_template,
                limits: http_webhook_limits(),
                allowed_capabilities: http_webhook_capabilities(ProviderCapability::SourceRead),
            })
            .is_err()
    );

    let denied_network = http_webhook_params!("customers-export", "internal-api", HTTP_METHOD_GET);
    assert!(
        provider
            .source(&SourceRequest {
                provider: HTTP_WEBHOOK_PROVIDER_NAME.to_string(),
                endpoint: HTTP_WEBHOOK_SOURCE_ENDPOINT.to_string(),
                params: denied_network,
                limits: http_webhook_limits(),
                allowed_capabilities: vec![ProviderCapability::SourceRead],
            })
            .is_err()
    );

    let mut raw_url = http_webhook_params!("customers-export", "internal-api", HTTP_METHOD_GET);
    raw_url.insert(
        "raw_url".to_string(),
        AbiValue::String("https://example.invalid/secret".to_string()),
    );
    assert!(
        provider
            .source(&SourceRequest {
                provider: HTTP_WEBHOOK_PROVIDER_NAME.to_string(),
                endpoint: HTTP_WEBHOOK_SOURCE_ENDPOINT.to_string(),
                params: raw_url,
                limits: http_webhook_limits(),
                allowed_capabilities: http_webhook_capabilities(ProviderCapability::SourceRead),
            })
            .is_err()
    );

    let mut raw_credential =
        http_webhook_params!("customers-export", "internal-api", HTTP_METHOD_GET);
    raw_credential.insert(
        HTTP_CREDENTIAL_REF_PARAM.to_string(),
        AbiValue::String("bearer raw-token".to_string()),
    );
    assert!(
        provider
            .source(&SourceRequest {
                provider: HTTP_WEBHOOK_PROVIDER_NAME.to_string(),
                endpoint: HTTP_WEBHOOK_SOURCE_ENDPOINT.to_string(),
                params: raw_credential,
                limits: http_webhook_limits(),
                allowed_capabilities: http_webhook_capabilities(ProviderCapability::SourceRead),
            })
            .is_err()
    );
}

#[cfg(feature = "http-webhook-adapter")]
#[test]
fn http_webhook_rejects_unapproved_and_raw_pagination_handles() {
    let provider = http_webhook_provider();
    let mut unapproved_page_handle =
        http_webhook_params!("customers-export", "internal-api", HTTP_METHOD_GET);
    unapproved_page_handle.insert(
        HTTP_PAGINATION_MODE_PARAM.to_string(),
        AbiValue::String(HTTP_PAGINATION_CURSOR.to_string()),
    );
    unapproved_page_handle.insert(
        HTTP_PAGE_HANDLE_PARAM.to_string(),
        AbiValue::String("page-handle:customers:foreign".to_string()),
    );
    assert!(
        provider
            .source(&SourceRequest {
                provider: HTTP_WEBHOOK_PROVIDER_NAME.to_string(),
                endpoint: HTTP_WEBHOOK_SOURCE_ENDPOINT.to_string(),
                params: unapproved_page_handle,
                limits: http_webhook_limits(),
                allowed_capabilities: http_webhook_capabilities(ProviderCapability::SourceRead),
            })
            .is_err()
    );

    let mut raw_page_token =
        http_webhook_params!("customers-export", "internal-api", HTTP_METHOD_GET);
    raw_page_token.insert(
        "page_token".to_string(),
        AbiValue::String("token=raw-page-token".to_string()),
    );
    assert!(
        provider
            .source(&SourceRequest {
                provider: HTTP_WEBHOOK_PROVIDER_NAME.to_string(),
                endpoint: HTTP_WEBHOOK_SOURCE_ENDPOINT.to_string(),
                params: raw_page_token,
                limits: http_webhook_limits(),
                allowed_capabilities: http_webhook_capabilities(ProviderCapability::SourceRead),
            })
            .is_err()
    );
}

#[cfg(feature = "http-webhook-adapter")]
#[test]
fn http_webhook_rejects_missing_idempotency_and_get_sink() {
    let provider = http_webhook_provider();
    let missing_idempotency =
        http_webhook_params!("alerts-webhook", "ops-webhook", HTTP_METHOD_POST);
    assert!(
        provider
            .sink(&SinkRequest {
                provider: HTTP_WEBHOOK_PROVIDER_NAME.to_string(),
                endpoint: HTTP_WEBHOOK_SINK_ENDPOINT.to_string(),
                params: missing_idempotency,
                input: data_payload(b"payload".to_vec()),
                limits: http_webhook_limits(),
                allowed_capabilities: http_webhook_capabilities(ProviderCapability::SinkWrite),
            })
            .is_err()
    );

    let mut get_sink = http_webhook_params!("alerts-webhook", "ops-webhook", HTTP_METHOD_GET);
    get_sink.insert(
        HTTP_IDEMPOTENCY_KEY_PARAM.to_string(),
        AbiValue::String("deliver-2026-05-12".to_string()),
    );
    assert!(
        provider
            .sink(&SinkRequest {
                provider: HTTP_WEBHOOK_PROVIDER_NAME.to_string(),
                endpoint: HTTP_WEBHOOK_SINK_ENDPOINT.to_string(),
                params: get_sink,
                input: data_payload(b"payload".to_vec()),
                limits: http_webhook_limits(),
                allowed_capabilities: http_webhook_capabilities(ProviderCapability::SinkWrite),
            })
            .is_err()
    );
}
