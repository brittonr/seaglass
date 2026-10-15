#[cfg(feature = "http-webhook-adapter")]
#[derive(Debug, Clone, Default)]
struct FakeHttpWebhookClient {
    deliveries: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
}

#[cfg(feature = "http-webhook-adapter")]
impl HttpWebhookClient for FakeHttpWebhookClient {
    fn read(
        &self,
        target: &HttpWebhookRequestTarget<'_>,
        _format: DataPlaneFormat,
    ) -> RegistryResult<HttpWebhookMaterial> {
        Ok(HttpWebhookMaterial {
            bytes: br#"[{"id":1,"name":"Ada"},{"id":2,"name":"Grace"}]"#.to_vec(),
            status: 200,
            row_count: Some(2),
            schema_hash: hash_redacted(&format!(
                "{}:{}:{}",
                target.template_id, target.endpoint_id, target.content_type
            )),
            response_ref: Some("response-fixture-1".to_string()),
            delivery_ref: None,
        })
    }

    fn deliver(
        &self,
        target: &HttpWebhookRequestTarget<'_>,
        input: &DataPlanePayload,
    ) -> RegistryResult<HttpWebhookMaterial> {
        self.deliveries
            .lock()
            .expect("fake http delivery lock")
            .push(format!(
                "{}|{}|{}|{}|{}",
                target.template_id,
                target.endpoint_id,
                target.method,
                target.content_type,
                input.byte_count,
            ));
        Ok(HttpWebhookMaterial {
            bytes: Vec::new(),
            status: 202,
            row_count: input.row_count,
            schema_hash: input.schema_hash.clone(),
            response_ref: Some("webhook-response-fixture".to_string()),
            delivery_ref: Some("delivery-fixture-1".to_string()),
        })
    }
}

#[cfg(feature = "http-webhook-adapter")]
fn http_webhook_policy() -> HttpWebhookConnectorPolicy {
    HttpWebhookConnectorPolicy::new(HttpWebhookPolicyOptions {
        allowed_templates: vec!["customers-export".to_string(), "alerts-webhook".to_string()],
        allowed_endpoints: vec!["internal-api".to_string(), "ops-webhook".to_string()],
        allowed_methods: vec![HTTP_METHOD_GET.to_string(), HTTP_METHOD_POST.to_string()],
        allowed_content_types: vec![
            "application/json".to_string(),
            "application/x-ndjson".to_string(),
        ],
        allowed_credential_refs: vec!["cred://http/internal-api".to_string()],
        allowed_retry_policies: vec![HTTP_RETRY_NONE.to_string(), HTTP_RETRY_BOUNDED.to_string()],
        allowed_response_shapes: vec!["customers-json-v1".to_string()],
        allowed_response_envelopes: vec![
            HTTP_ENVELOPE_JSON_ARRAY.to_string(),
            HTTP_ENVELOPE_JSON_OBJECT_ROWS.to_string(),
            HTTP_ENVELOPE_NDJSON.to_string(),
            HTTP_ENVELOPE_CSV_HEADER.to_string(),
        ],
        allowed_response_contracts: vec!["customers-contract-v1".to_string()],
        allowed_pagination_modes: vec![
            HTTP_PAGINATION_NONE.to_string(),
            HTTP_PAGINATION_PAGE_TOKEN.to_string(),
            HTTP_PAGINATION_CURSOR.to_string(),
        ],
        allowed_page_handles: vec!["page-handle:customers:2".to_string()],
        accepted_statuses: vec![200, 202],
        max_request_bytes: 1024,
        max_response_bytes: 1024,
        max_shape_rows: 8,
        max_shaped_bytes: 1024,
        require_idempotency_key: true,
    })
}

#[cfg(feature = "http-webhook-adapter")]
fn http_webhook_limits() -> AbiLimits {
    AbiLimits {
        max_payload_bytes: 2048,
        max_endpoint_bytes: 256,
        max_parameters: 20,
        ..abi_limits()
    }
}

#[cfg(feature = "http-webhook-adapter")]
fn http_webhook_capabilities(mode: ProviderCapability) -> Vec<ProviderCapability> {
    vec![
        mode,
        ProviderCapability::Network,
        ProviderCapability::CredentialRef,
    ]
}

#[cfg(feature = "http-webhook-adapter")]
struct HttpWebhookFixture<'a> {
    template: &'a str,
    endpoint: &'a str,
    method: &'a str,
}

#[cfg(feature = "http-webhook-adapter")]
fn build_http_webhook_params(
    fixture: HttpWebhookFixture<'_>,
) -> std::collections::BTreeMap<String, AbiValue> {
    let mut params = std::collections::BTreeMap::new();
    params.insert(
        HTTP_TEMPLATE_PARAM.to_string(),
        AbiValue::String(fixture.template.to_string()),
    );
    params.insert(
        HTTP_ENDPOINT_PARAM.to_string(),
        AbiValue::String(fixture.endpoint.to_string()),
    );
    params.insert(
        HTTP_METHOD_PARAM.to_string(),
        AbiValue::String(fixture.method.to_string()),
    );
    params.insert(
        HTTP_CONTENT_TYPE_PARAM.to_string(),
        AbiValue::String("application/json".to_string()),
    );
    params.insert(
        HTTP_FORMAT_PARAM.to_string(),
        AbiValue::String("arrow_ipc".to_string()),
    );
    params.insert(
        HTTP_CREDENTIAL_REF_PARAM.to_string(),
        AbiValue::String("cred://http/internal-api".to_string()),
    );
    params.insert(
        HTTP_RETRY_POLICY_PARAM.to_string(),
        AbiValue::String(HTTP_RETRY_BOUNDED.to_string()),
    );
    params.insert(HTTP_TIMEOUT_MS_PARAM.to_string(), AbiValue::I64(1500));
    params.insert(
        HTTP_RESPONSE_SHAPE_PARAM.to_string(),
        AbiValue::String("customers-json-v1".to_string()),
    );
    params.insert(
        HTTP_RESPONSE_ENVELOPE_PARAM.to_string(),
        AbiValue::String(HTTP_ENVELOPE_JSON_ARRAY.to_string()),
    );
    params.insert(
        HTTP_RESPONSE_SCHEMA_HASH_PARAM.to_string(),
        AbiValue::String(hash_redacted("id:number|name:string")),
    );
    params.insert(HTTP_RESPONSE_MAX_ROWS_PARAM.to_string(), AbiValue::I64(8));
    params.insert(
        HTTP_RESPONSE_CONTRACT_PARAM.to_string(),
        AbiValue::String("customers-contract-v1".to_string()),
    );
    params.insert(
        HTTP_PAGINATION_MODE_PARAM.to_string(),
        AbiValue::String(HTTP_PAGINATION_NONE.to_string()),
    );
    assert!(params.contains_key(HTTP_TEMPLATE_PARAM));
    assert!(params.contains_key(HTTP_ENDPOINT_PARAM));
    params
}

#[cfg(feature = "http-webhook-adapter")]
macro_rules! http_webhook_params {
    ($template:expr, $endpoint:expr, $method:expr) => {
        build_http_webhook_params(HttpWebhookFixture {
            template: $template,
            endpoint: $endpoint,
            method: $method,
        })
    };
}

#[cfg(feature = "http-webhook-adapter")]
fn http_webhook_provider() -> HttpWebhookIoProvider<FakeHttpWebhookClient> {
    http_webhook_provider_with_client(FakeHttpWebhookClient::default())
}

#[cfg(feature = "http-webhook-adapter")]
fn http_webhook_provider_with_client(
    client: FakeHttpWebhookClient,
) -> HttpWebhookIoProvider<FakeHttpWebhookClient> {
    HttpWebhookIoProvider::new(
        client,
        http_webhook_policy(),
        http_webhook_limits(),
        vec![
            ProviderCapability::SourceRead,
            ProviderCapability::SinkWrite,
            ProviderCapability::Network,
            ProviderCapability::CredentialRef,
        ],
    )
}
