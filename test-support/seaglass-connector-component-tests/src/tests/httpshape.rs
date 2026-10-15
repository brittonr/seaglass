#[cfg(feature = "http-webhook-adapter")]
const HTTP_MALFORMED_RESPONSE_STATUS: u16 = 200;

#[cfg(feature = "http-webhook-adapter")]
#[derive(Debug, Clone, Default)]
struct MalformedJsonStub;

#[cfg(feature = "http-webhook-adapter")]
impl HttpWebhookClient for MalformedJsonStub {
    fn read(
        &self,
        _target: &HttpWebhookRequestTarget<'_>,
        _format: DataPlaneFormat,
    ) -> RegistryResult<HttpWebhookMaterial> {
        Ok(HttpWebhookMaterial {
            bytes: b"not-json".to_vec(),
            status: HTTP_MALFORMED_RESPONSE_STATUS,
            row_count: None,
            schema_hash: "ignored".to_string(),
            response_ref: None,
            delivery_ref: None,
        })
    }

    fn deliver(
        &self,
        _target: &HttpWebhookRequestTarget<'_>,
        _input: &DataPlanePayload,
    ) -> RegistryResult<HttpWebhookMaterial> {
        unreachable!("source-only mismatch test")
    }
}

#[cfg(feature = "http-webhook-adapter")]
#[test]
fn http_webhook_rejects_schema_and_row_shape_mismatches() {
    let provider = http_webhook_provider();
    let mut schema_drift =
        http_webhook_params!("customers-export", "internal-api", HTTP_METHOD_GET);
    schema_drift.insert(
        HTTP_RESPONSE_SCHEMA_HASH_PARAM.to_string(),
        AbiValue::String(hash_redacted("id:number|renamed:string")),
    );
    assert!(
        provider
            .source(&SourceRequest {
                provider: HTTP_WEBHOOK_PROVIDER_NAME.to_string(),
                endpoint: HTTP_WEBHOOK_SOURCE_ENDPOINT.to_string(),
                params: schema_drift,
                limits: http_webhook_limits(),
                allowed_capabilities: http_webhook_capabilities(ProviderCapability::SourceRead),
            })
            .is_err()
    );

    let mut row_limit = http_webhook_params!("customers-export", "internal-api", HTTP_METHOD_GET);
    row_limit.insert(HTTP_RESPONSE_MAX_ROWS_PARAM.to_string(), AbiValue::I64(1));
    assert!(
        provider
            .source(&SourceRequest {
                provider: HTTP_WEBHOOK_PROVIDER_NAME.to_string(),
                endpoint: HTTP_WEBHOOK_SOURCE_ENDPOINT.to_string(),
                params: row_limit,
                limits: http_webhook_limits(),
                allowed_capabilities: http_webhook_capabilities(ProviderCapability::SourceRead),
            })
            .is_err()
    );
}

#[cfg(feature = "http-webhook-adapter")]
#[test]
fn http_webhook_rejects_malformed_json_shape() {
    let provider = HttpWebhookIoProvider::new(
        MalformedJsonStub,
        http_webhook_policy(),
        http_webhook_limits(),
        http_webhook_capabilities(ProviderCapability::SourceRead),
    );
    let result = provider.source(&SourceRequest {
        provider: HTTP_WEBHOOK_PROVIDER_NAME.to_string(),
        endpoint: HTTP_WEBHOOK_SOURCE_ENDPOINT.to_string(),
        params: http_webhook_params!("customers-export", "internal-api", HTTP_METHOD_GET),
        limits: http_webhook_limits(),
        allowed_capabilities: http_webhook_capabilities(ProviderCapability::SourceRead),
    });
    assert!(result.is_err());
}
