#[cfg(feature = "http-webhook-adapter")]
fn assert_webhook_sink_denied(
    provider: &HttpWebhookIoProvider<FakeHttpWebhookClient>,
    mut params: std::collections::BTreeMap<String, AbiValue>,
) {
    let previous = params.insert(
        HTTP_IDEMPOTENCY_KEY_PARAM.to_string(),
        AbiValue::String("deliver-2026-05-12".to_string()),
    );
    assert!(previous.is_none());
    let result = provider.sink(&SinkRequest {
        provider: HTTP_WEBHOOK_PROVIDER_NAME.to_string(),
        endpoint: HTTP_WEBHOOK_SINK_ENDPOINT.to_string(),
        params,
        input: data_payload(b"payload".to_vec()),
        limits: http_webhook_limits(),
        allowed_capabilities: http_webhook_capabilities(ProviderCapability::SinkWrite),
    });
    assert!(result.is_err());
}

#[cfg(feature = "http-webhook-adapter")]
#[test]
fn http_webhook_sink_rejects_unapproved_policy_before_delivery() {
    let client = FakeHttpWebhookClient::default();
    let deliveries = client.deliveries.clone();
    assert!(deliveries.lock().expect("deliveries lock").is_empty());
    let provider = http_webhook_provider_with_client(client);
    let bad_endpoint = http_webhook_params!("alerts-webhook", "foreign", HTTP_METHOD_POST);
    assert_webhook_sink_denied(&provider, bad_endpoint);

    let mut bad_content = http_webhook_params!("alerts-webhook", "ops-webhook", HTTP_METHOD_POST);
    bad_content.insert(
        HTTP_CONTENT_TYPE_PARAM.to_string(),
        AbiValue::String("text/plain".to_string()),
    );
    assert_webhook_sink_denied(&provider, bad_content);

    let mut bad_retry = http_webhook_params!("alerts-webhook", "ops-webhook", HTTP_METHOD_POST);
    bad_retry.insert(
        HTTP_RETRY_POLICY_PARAM.to_string(),
        AbiValue::String("unbounded".to_string()),
    );
    assert_webhook_sink_denied(&provider, bad_retry);

    let mut raw_url = http_webhook_params!("alerts-webhook", "ops-webhook", HTTP_METHOD_POST);
    raw_url.insert(
        "callback_url".to_string(),
        AbiValue::String("https://example.invalid/raw-token".to_string()),
    );
    assert_webhook_sink_denied(&provider, raw_url);
    assert_eq!(deliveries.lock().expect("deliveries lock").len(), 0);
}

#[cfg(feature = "http-webhook-adapter")]
#[test]
fn http_webhook_sink_rejects_missing_inline_bytes_before_delivery() {
    let client = FakeHttpWebhookClient::default();
    let deliveries = client.deliveries.clone();
    let provider = http_webhook_provider_with_client(client);
    let mut params = http_webhook_params!("alerts-webhook", "ops-webhook", HTTP_METHOD_POST);
    params.insert(
        HTTP_IDEMPOTENCY_KEY_PARAM.to_string(),
        AbiValue::String("deliver-2026-05-12".to_string()),
    );
    let mut payload = data_payload(b"payload".to_vec());
    payload.bytes = None;

    let result = provider.sink(&SinkRequest {
        provider: HTTP_WEBHOOK_PROVIDER_NAME.to_string(),
        endpoint: HTTP_WEBHOOK_SINK_ENDPOINT.to_string(),
        params,
        input: payload,
        limits: http_webhook_limits(),
        allowed_capabilities: http_webhook_capabilities(ProviderCapability::SinkWrite),
    });

    assert!(result.is_err());
    assert_eq!(deliveries.lock().expect("deliveries lock").len(), 0);
}

#[cfg(feature = "http-webhook-adapter")]
const HTTP_REJECTED_STATUS: u16 = 500;
