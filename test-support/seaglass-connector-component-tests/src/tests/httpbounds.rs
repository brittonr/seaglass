#[cfg(feature = "http-webhook-adapter")]
const HTTP_OVERSIZED_PAYLOAD_BYTES: usize = 2048;
#[cfg(feature = "http-webhook-adapter")]
const HTTP_FIXTURE_BYTE: u8 = 7;
#[cfg(feature = "http-webhook-adapter")]
const HTTP_OK_STATUS: u16 = 200;

#[cfg(feature = "http-webhook-adapter")]
#[derive(Debug, Clone, Default)]
struct BoundedResponseStub;

#[cfg(feature = "http-webhook-adapter")]
impl HttpWebhookClient for BoundedResponseStub {
    fn read(
        &self,
        _target: &HttpWebhookRequestTarget<'_>,
        _format: DataPlaneFormat,
    ) -> RegistryResult<HttpWebhookMaterial> {
        Ok(HttpWebhookMaterial {
            bytes: vec![HTTP_FIXTURE_BYTE; HTTP_OVERSIZED_PAYLOAD_BYTES],
            status: HTTP_OK_STATUS,
            row_count: None,
            schema_hash: "schema".to_string(),
            response_ref: None,
            delivery_ref: None,
        })
    }

    fn deliver(
        &self,
        _target: &HttpWebhookRequestTarget<'_>,
        _input: &DataPlanePayload,
    ) -> RegistryResult<HttpWebhookMaterial> {
        unreachable!("sink payload policy should fail before client effects")
    }
}

#[cfg(feature = "http-webhook-adapter")]
#[test]
fn http_webhook_rejects_oversized_response_and_sink_payload() {
    let provider = HttpWebhookIoProvider::new(
        BoundedResponseStub,
        http_webhook_policy(),
        http_webhook_limits(),
        vec![
            ProviderCapability::SourceRead,
            ProviderCapability::SinkWrite,
            ProviderCapability::Network,
            ProviderCapability::CredentialRef,
        ],
    );
    assert!(
        provider
            .source(&SourceRequest {
                provider: HTTP_WEBHOOK_PROVIDER_NAME.to_string(),
                endpoint: HTTP_WEBHOOK_SOURCE_ENDPOINT.to_string(),
                params: http_webhook_params!("customers-export", "internal-api", HTTP_METHOD_GET),
                limits: http_webhook_limits(),
                allowed_capabilities: http_webhook_capabilities(ProviderCapability::SourceRead),
            })
            .is_err()
    );

    let mut sink_params = http_webhook_params!("alerts-webhook", "ops-webhook", HTTP_METHOD_POST);
    sink_params.insert(
        HTTP_IDEMPOTENCY_KEY_PARAM.to_string(),
        AbiValue::String("deliver-2026-05-12".to_string()),
    );
    let mut payload = data_payload(vec![HTTP_FIXTURE_BYTE; HTTP_OVERSIZED_PAYLOAD_BYTES]);
    payload.byte_count = u64::try_from(HTTP_OVERSIZED_PAYLOAD_BYTES)
        .expect("HTTP fixture payload length must fit in u64");
    assert!(
        provider
            .sink(&SinkRequest {
                provider: HTTP_WEBHOOK_PROVIDER_NAME.to_string(),
                endpoint: HTTP_WEBHOOK_SINK_ENDPOINT.to_string(),
                params: sink_params,
                input: payload,
                limits: http_webhook_limits(),
                allowed_capabilities: http_webhook_capabilities(ProviderCapability::SinkWrite),
            })
            .is_err()
    );
}
