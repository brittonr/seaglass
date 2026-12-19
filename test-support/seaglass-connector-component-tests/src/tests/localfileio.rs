#[cfg(feature = "local-file-adapter")]
#[test]
fn local_file_provider_round_trips_bounded_artifacts() {
    let root = local_file_test_root("roundtrip");
    let _cleanup_before = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("create local provider root");
    let provider = LocalFileIoProvider::new(root.clone(), abi_limits(), local_file_capabilities());
    let mut params = local_file_params("nested/out.arrow");
    let previous = params.insert(
        LOCAL_FILE_SCHEMA_HASH_PARAM.to_string(),
        AbiValue::String("schema-hash".to_string()),
    );
    assert!(previous.is_none());

    let sink_response = provider
        .sink(&SinkRequest {
            provider: LOCAL_FILE_PROVIDER_NAME.to_string(),
            endpoint: LOCAL_FILE_SINK_ENDPOINT.to_string(),
            params: params.clone(),
            input: local_file_payload(b"abc".to_vec()),
            limits: abi_limits(),
            allowed_capabilities: local_file_capabilities(),
        })
        .expect("sink writes local artifact");
    let written = std::fs::read(root.join("nested/out.arrow")).expect("read written artifact");
    assert_eq!(written, b"abc");
    assert_eq!(sink_response.receipt.mode, ExecutionMode::SinkWrite);
    assert_eq!(
        sink_response.receipt.capabilities_used,
        vec![
            ProviderCapability::SinkWrite,
            ProviderCapability::FilesystemWrite
        ]
    );

    let source_response = provider
        .source(&SourceRequest {
            provider: LOCAL_FILE_PROVIDER_NAME.to_string(),
            endpoint: LOCAL_FILE_SOURCE_ENDPOINT.to_string(),
            params,
            limits: abi_limits(),
            allowed_capabilities: local_file_capabilities(),
        })
        .expect("source reads local artifact");
    assert_eq!(source_response.output.bytes, Some(b"abc".to_vec()));
    assert_eq!(source_response.output.byte_count, 3);
    assert_eq!(source_response.receipt.mode, ExecutionMode::SourceRead);
    assert_eq!(
        source_response.receipt.capabilities_used,
        vec![
            ProviderCapability::SourceRead,
            ProviderCapability::FilesystemRead
        ]
    );
    let _cleanup_after = std::fs::remove_dir_all(&root);
}

#[cfg(feature = "local-file-adapter")]
#[test]
fn local_file_provider_denies_tampered_payload_hash_before_publishing() {
    let root = local_file_test_root("tampered-payload-hash");
    let _cleanup_before = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("create local provider root");
    let provider = LocalFileIoProvider::new(root.clone(), abi_limits(), local_file_capabilities());
    let mut input = local_file_payload(b"abc".to_vec());
    input.data_hash = "forged-hash".to_string();

    let result = provider.sink(&SinkRequest {
        provider: LOCAL_FILE_PROVIDER_NAME.to_string(),
        endpoint: LOCAL_FILE_SINK_ENDPOINT.to_string(),
        params: local_file_params("blocked.arrow"),
        input,
        limits: abi_limits(),
        allowed_capabilities: local_file_capabilities(),
    });

    assert!(matches!(
        result,
        Err(TransformRegistryError::LocalEndpointDenied { function, reason })
            if function == "sink" && reason.contains("data hash")
    ));
    assert!(!root.join("blocked.arrow").exists());
    let _cleanup_after = std::fs::remove_dir_all(&root);
}

#[cfg(feature = "local-file-adapter")]
#[test]
fn local_file_provider_denies_filesystem_write_before_touching_disk() {
    let root = local_file_test_root("denied-write");
    let _cleanup_before = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("create local provider root");
    let provider = LocalFileIoProvider::new(
        root.clone(),
        abi_limits(),
        vec![ProviderCapability::SinkWrite],
    );

    let result = provider.sink(&SinkRequest {
        provider: LOCAL_FILE_PROVIDER_NAME.to_string(),
        endpoint: LOCAL_FILE_SINK_ENDPOINT.to_string(),
        params: local_file_params("blocked.arrow"),
        input: data_payload(b"abc".to_vec()),
        limits: abi_limits(),
        allowed_capabilities: vec![ProviderCapability::SinkWrite],
    });

    assert!(matches!(
        result,
        Err(TransformRegistryError::LocalEndpointDenied { function, reason })
            if function == "sink" && reason.contains("FilesystemWrite")
    ));
    assert!(!root.join("blocked.arrow").exists());
    let _cleanup_after = std::fs::remove_dir_all(&root);
}

#[cfg(feature = "local-file-adapter")]
#[test]
fn local_file_provider_rejects_path_escape_before_reading() {
    let root = local_file_test_root("path-escape");
    let _cleanup_before = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("create local provider root");
    let provider = LocalFileIoProvider::new(root.clone(), abi_limits(), local_file_capabilities());

    let result = provider.source(&SourceRequest {
        provider: LOCAL_FILE_PROVIDER_NAME.to_string(),
        endpoint: LOCAL_FILE_SOURCE_ENDPOINT.to_string(),
        params: local_file_params("../escape.arrow"),
        limits: abi_limits(),
        allowed_capabilities: local_file_capabilities(),
    });

    assert!(matches!(
        result,
        Err(TransformRegistryError::LocalEndpointDenied { function, reason })
            if function == "source" && reason.contains("relative")
    ));
    let _cleanup_after = std::fs::remove_dir_all(&root);
}
