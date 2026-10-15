#[cfg(feature = "object-store-s3-adapter")]
#[test]
fn s3_object_store_provider_writes_parquet_create_new_and_overwrite() -> Result<(), String> {
    let provider = s3_provider();
    let mut create_params = s3_params("datasets/sink.parquet", TestObjectFormat("parquet"));
    create_params.insert(
        S3_WRITE_MODE_PARAM.to_string(),
        AbiValue::String(S3_WRITE_MODE_CREATE_NEW.to_string()),
    );
    create_params.insert(
        S3_IDEMPOTENCY_KEY_PARAM.to_string(),
        AbiValue::String("s3-create-idem".to_string()),
    );
    let create = provider
        .sink(&SinkRequest {
            provider: S3_OBJECT_STORE_PROVIDER_NAME.to_string(),
            endpoint: S3_OBJECT_STORE_SINK_ENDPOINT.to_string(),
            params: create_params,
            input: data_payload_with_format(DataPlaneFormat::Parquet, b"first".to_vec()),
            limits: abi_limits(),
            allowed_capabilities: s3_capabilities(ProviderCapability::SinkWrite),
        })
        .map_err(|error| error.to_string())?;
    assert!(create.receipt.idempotency_key.is_some());

    let mut overwrite_params = s3_params("datasets/sink.parquet", TestObjectFormat("parquet"));
    overwrite_params.insert(
        S3_WRITE_MODE_PARAM.to_string(),
        AbiValue::String(S3_WRITE_MODE_OVERWRITE.to_string()),
    );
    overwrite_params.insert(
        S3_IDEMPOTENCY_KEY_PARAM.to_string(),
        AbiValue::String("s3-overwrite-idem".to_string()),
    );
    let overwrite = provider
        .sink(&SinkRequest {
            provider: S3_OBJECT_STORE_PROVIDER_NAME.to_string(),
            endpoint: S3_OBJECT_STORE_SINK_ENDPOINT.to_string(),
            params: overwrite_params,
            input: data_payload_with_format(DataPlaneFormat::Parquet, b"second".to_vec()),
            limits: abi_limits(),
            allowed_capabilities: s3_capabilities(ProviderCapability::SinkWrite),
        })
        .map_err(|error| error.to_string())?;
    let object = provider
        .client
        .get_object(approved_object_target("datasets/sink.parquet"))
        .map_err(|error| error.to_string())?;
    assert_eq!(object.bytes, b"second".to_vec());
    let receipt = serde_json::to_string(&overwrite.receipt).map_err(|error| error.to_string())?;
    assert!(!receipt.contains("s3-overwrite-idem"));
    assert!(!receipt.contains("etag-written"));
    assert!(!receipt.contains("version-written"));
    assert!(!receipt.contains("datasets/sink.parquet"));
    assert!(receipt.contains("write_mode=overwrite"));
    Ok(())
}
