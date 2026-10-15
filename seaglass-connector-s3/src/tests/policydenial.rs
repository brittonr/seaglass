#[cfg(feature = "object-store-s3-adapter")]
#[test]
fn s3_object_store_provider_rejects_policy_violations_before_client_effects() {
    let provider = s3_provider();
    let request = SourceRequest {
        provider: S3_OBJECT_STORE_PROVIDER_NAME.to_string(),
        endpoint: S3_OBJECT_STORE_SOURCE_ENDPOINT.to_string(),
        params: s3_params("datasets/input.parquet", TestObjectFormat("parquet")),
        limits: abi_limits(),
        allowed_capabilities: vec![ProviderCapability::SourceRead, ProviderCapability::Network],
    };
    assert!(provider.source(&request).is_err());

    let mut denied_endpoint = s3_params("datasets/input.parquet", TestObjectFormat("parquet"));
    denied_endpoint.insert(
        S3_ENDPOINT_PARAM.to_string(),
        AbiValue::String("https://evil.example".to_string()),
    );
    assert!(
        provider
            .source(&SourceRequest {
                params: denied_endpoint,
                allowed_capabilities: s3_capabilities(ProviderCapability::SourceRead),
                ..request.clone()
            })
            .is_err()
    );

    assert!(
        provider
            .source(&SourceRequest {
                params: s3_params("../escape.parquet", TestObjectFormat("parquet")),
                allowed_capabilities: s3_capabilities(ProviderCapability::SourceRead),
                ..request.clone()
            })
            .is_err()
    );
    assert!(
        provider
            .source(&SourceRequest {
                params: s3_params("datasets/input.csv", TestObjectFormat("csv")),
                allowed_capabilities: s3_capabilities(ProviderCapability::SourceRead),
                ..request.clone()
            })
            .is_err()
    );
    let mut raw_secret = s3_params("datasets/input.parquet", TestObjectFormat("parquet"));
    raw_secret.insert(
        "secret_access_key".to_string(),
        AbiValue::String("[REDACTED]".to_string()),
    );
    assert!(
        provider
            .source(&SourceRequest {
                params: raw_secret,
                allowed_capabilities: s3_capabilities(ProviderCapability::SourceRead),
                ..request
            })
            .is_err()
    );
}
