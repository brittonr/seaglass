fn assert_resolved_credentials_are_redacted() {
    let credentials = S3ResolvedCredentials::new(
        "credential-id-for-debug-test",
        "credential-material-for-debug-test",
        Some("session-material-for-debug-test".to_string()),
    );
    let credentials_debug = format!("{credentials:?}");
    assert!(!credentials_debug.contains("credential-id-for-debug-test"));
    assert!(!credentials_debug.contains("credential-material-for-debug-test"));
    assert!(!credentials_debug.contains("session-material-for-debug-test"));
    assert!(credentials_debug.contains("[REDACTED]"));
}

#[cfg(feature = "object-store-s3-adapter")]
#[test]
fn s3_object_store_client_reads_writes_and_redacts_host_credentials() -> Result<(), String> {
    let client = ObjectStoreS3Client::in_memory("https://minio.local", "approved-bucket")
        .map_err(|error| error.to_string())?;
    let provider = S3ObjectStoreIoProvider::new(
        client,
        s3_policy(),
        abi_limits(),
        vec![
            ProviderCapability::SourceRead,
            ProviderCapability::SinkWrite,
            ProviderCapability::Network,
            ProviderCapability::CredentialRef,
        ],
    );
    assert_resolved_credentials_are_redacted();

    let mut sink_params = s3_params(
        "datasets/from-object-store.arrow",
        TestObjectFormat("arrow_ipc"),
    );
    sink_params.insert(
        S3_WRITE_MODE_PARAM.to_string(),
        AbiValue::String(S3_WRITE_MODE_CREATE_NEW.to_string()),
    );
    sink_params.insert(
        S3_IDEMPOTENCY_KEY_PARAM.to_string(),
        AbiValue::String("object-store-idem-fixture".to_string()),
    );
    provider
        .sink(&SinkRequest {
            provider: S3_OBJECT_STORE_PROVIDER_NAME.to_string(),
            endpoint: S3_OBJECT_STORE_SINK_ENDPOINT.to_string(),
            params: sink_params,
            input: data_payload(b"object".to_vec()),
            limits: abi_limits(),
            allowed_capabilities: s3_capabilities(ProviderCapability::SinkWrite),
        })
        .map_err(|error| error.to_string())?;
    assert!(
        provider
            .client
            .get_object(S3ObjectTarget {
                endpoint: "https://evil.example",
                bucket: "approved-bucket",
                key: "datasets/from-object-store.arrow",
            })
            .is_err()
    );
    let source = provider
        .source(&SourceRequest {
            provider: S3_OBJECT_STORE_PROVIDER_NAME.to_string(),
            endpoint: S3_OBJECT_STORE_SOURCE_ENDPOINT.to_string(),
            params: s3_params(
                "datasets/from-object-store.arrow",
                TestObjectFormat("arrow_ipc"),
            ),
            limits: abi_limits(),
            allowed_capabilities: s3_capabilities(ProviderCapability::SourceRead),
        })
        .map_err(|error| error.to_string())?;
    assert_eq!(source.output.bytes, Some(b"object".to_vec()));
    Ok(())
}
