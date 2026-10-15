#[cfg(feature = "object-store-s3-adapter")]
#[test]
fn s3_object_store_provider_reads_and_writes_with_redacted_receipts() -> Result<(), String> {
    let provider = s3_provider();
    provider
        .client
        .insert("datasets/input.parquet", b"parquet-bytes".to_vec());
    let source = provider
        .source(&SourceRequest {
            provider: S3_OBJECT_STORE_PROVIDER_NAME.to_string(),
            endpoint: S3_OBJECT_STORE_SOURCE_ENDPOINT.to_string(),
            params: s3_params("datasets/input.parquet", TestObjectFormat("parquet")),
            limits: abi_limits(),
            allowed_capabilities: s3_capabilities(ProviderCapability::SourceRead),
        })
        .map_err(|error| error.to_string())?;
    assert_eq!(source.output.bytes, Some(b"parquet-bytes".to_vec()));
    assert_eq!(source.receipt.mode, ExecutionMode::SourceRead);
    let source_receipt =
        serde_json::to_string(&source.receipt).map_err(|error| error.to_string())?;
    assert!(!source_receipt.contains("cred://s3/test"));
    assert!(!source_receipt.contains("datasets/input.parquet"));

    let mut sink_params = s3_params("datasets/output.arrow", TestObjectFormat("arrow_ipc"));
    sink_params.insert(
        S3_WRITE_MODE_PARAM.to_string(),
        AbiValue::String(S3_WRITE_MODE_CREATE_NEW.to_string()),
    );
    sink_params.insert(
        S3_IDEMPOTENCY_KEY_PARAM.to_string(),
        AbiValue::String("idem-test-1".to_string()),
    );
    let sink = provider
        .sink(&SinkRequest {
            provider: S3_OBJECT_STORE_PROVIDER_NAME.to_string(),
            endpoint: S3_OBJECT_STORE_SINK_ENDPOINT.to_string(),
            params: sink_params,
            input: data_payload(b"payload".to_vec()),
            limits: abi_limits(),
            allowed_capabilities: s3_capabilities(ProviderCapability::SinkWrite),
        })
        .map_err(|error| error.to_string())?;
    assert_eq!(sink.receipt.mode, ExecutionMode::SinkWrite);
    assert!(sink.receipt.idempotency_key.is_some());
    let sink_receipt = serde_json::to_string(&sink.receipt).map_err(|error| error.to_string())?;
    assert!(!sink_receipt.contains("cred://s3/test"));
    assert!(!sink_receipt.contains("idem-test-1"));
    assert!(!sink_receipt.contains("datasets/output.arrow"));
    Ok(())
}
