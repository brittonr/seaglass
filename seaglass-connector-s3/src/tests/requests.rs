fn inventory_request(params: std::collections::BTreeMap<String, AbiValue>) -> SourceRequest {
    SourceRequest {
        provider: S3_OBJECT_STORE_PROVIDER_NAME.to_string(),
        endpoint: S3_OBJECT_STORE_INVENTORY_ENDPOINT.to_string(),
        params,
        limits: s3_inventory_abi_limits(),
        allowed_capabilities: s3_capabilities(ProviderCapability::SourceRead),
    }
}

fn incremental_request(params: std::collections::BTreeMap<String, AbiValue>) -> SourceRequest {
    SourceRequest {
        endpoint: S3_OBJECT_STORE_INCREMENTAL_READ_ENDPOINT.to_string(),
        ..inventory_request(params)
    }
}

fn sink_request(
    params: std::collections::BTreeMap<String, AbiValue>,
    input: DataPlanePayload,
    allowed_capabilities: Vec<ProviderCapability>,
) -> SinkRequest {
    SinkRequest {
        provider: S3_OBJECT_STORE_PROVIDER_NAME.to_string(),
        endpoint: S3_OBJECT_STORE_SINK_ENDPOINT.to_string(),
        params,
        input,
        limits: abi_limits(),
        allowed_capabilities,
    }
}

fn admitted_sink_params(key: &str) -> std::collections::BTreeMap<String, AbiValue> {
    let mut params = s3_params(key, TestObjectFormat("arrow_ipc"));
    params.insert(
        S3_WRITE_MODE_PARAM.to_string(),
        AbiValue::String(S3_WRITE_MODE_CREATE_NEW.to_string()),
    );
    params.insert(
        S3_IDEMPOTENCY_KEY_PARAM.to_string(),
        AbiValue::String("s3-policy-idem".to_string()),
    );
    params
}
