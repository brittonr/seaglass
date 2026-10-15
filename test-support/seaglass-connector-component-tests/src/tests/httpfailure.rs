#[cfg(feature = "http-webhook-adapter")]
#[derive(Debug, Clone, Default)]
struct RefusedResponseStub;

#[cfg(feature = "http-webhook-adapter")]
impl HttpWebhookClient for RefusedResponseStub {
    fn read(
        &self,
        _target: &HttpWebhookRequestTarget<'_>,
        _format: DataPlaneFormat,
    ) -> RegistryResult<HttpWebhookMaterial> {
        unreachable!("sink-only status test")
    }

    fn deliver(
        &self,
        _target: &HttpWebhookRequestTarget<'_>,
        input: &DataPlanePayload,
    ) -> RegistryResult<HttpWebhookMaterial> {
        Ok(HttpWebhookMaterial {
            bytes: Vec::new(),
            status: HTTP_REJECTED_STATUS,
            row_count: input.row_count,
            schema_hash: input.schema_hash.clone(),
            response_ref: Some("status-rejected-response".to_string()),
            delivery_ref: Some("status-rejected-delivery".to_string()),
        })
    }
}

#[cfg(feature = "http-webhook-adapter")]
#[derive(Debug, Clone, Default)]
struct UnavailableDeliveryStub;

#[cfg(feature = "http-webhook-adapter")]
impl HttpWebhookClient for UnavailableDeliveryStub {
    fn read(
        &self,
        _target: &HttpWebhookRequestTarget<'_>,
        _format: DataPlaneFormat,
    ) -> RegistryResult<HttpWebhookMaterial> {
        unreachable!("sink-only failure test")
    }

    fn deliver(
        &self,
        _target: &HttpWebhookRequestTarget<'_>,
        _input: &DataPlanePayload,
    ) -> RegistryResult<HttpWebhookMaterial> {
        Err(local_endpoint_failed("webhook sink", "client seam failed"))
    }
}

#[cfg(feature = "http-webhook-adapter")]
fn rejected_webhook_sink_request() -> SinkRequest {
    let mut params = http_webhook_params!("alerts-webhook", "ops-webhook", HTTP_METHOD_POST);
    params.insert(
        HTTP_IDEMPOTENCY_KEY_PARAM.to_string(),
        AbiValue::String("deliver-2026-05-12".to_string()),
    );
    SinkRequest {
        provider: HTTP_WEBHOOK_PROVIDER_NAME.to_string(),
        endpoint: HTTP_WEBHOOK_SINK_ENDPOINT.to_string(),
        params,
        input: data_payload(b"payload".to_vec()),
        limits: http_webhook_limits(),
        allowed_capabilities: http_webhook_capabilities(ProviderCapability::SinkWrite),
    }
}

#[cfg(feature = "http-webhook-adapter")]
#[test]
fn http_webhook_sink_rejects_unapproved_status() {
    let provider = HttpWebhookIoProvider::new(
        RefusedResponseStub,
        http_webhook_policy(),
        http_webhook_limits(),
        vec![
            ProviderCapability::SinkWrite,
            ProviderCapability::Network,
            ProviderCapability::CredentialRef,
        ],
    );
    let result = provider.sink(&rejected_webhook_sink_request());
    assert!(result.is_err());
}

#[cfg(feature = "http-webhook-adapter")]
#[test]
fn http_webhook_sink_reports_delivery_failure() {
    let provider = HttpWebhookIoProvider::new(
        UnavailableDeliveryStub,
        http_webhook_policy(),
        http_webhook_limits(),
        vec![
            ProviderCapability::SinkWrite,
            ProviderCapability::Network,
            ProviderCapability::CredentialRef,
        ],
    );
    let result = provider.sink(&rejected_webhook_sink_request());
    assert!(result.is_err());
}
