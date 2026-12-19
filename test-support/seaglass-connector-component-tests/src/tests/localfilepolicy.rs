#[cfg(feature = "local-file-adapter")]
#[test]
fn local_file_provider_writes_parquet_payload_and_redacts_receipt() {
    let root = local_file_test_root("parquet-sink");
    let _cleanup_before = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("create local provider root");
    let provider = LocalFileIoProvider::new(root.clone(), abi_limits(), local_file_capabilities());

    let response = provider
        .sink(&SinkRequest {
            provider: LOCAL_FILE_PROVIDER_NAME.to_string(),
            endpoint: LOCAL_FILE_SINK_ENDPOINT.to_string(),
            params: local_file_params_with_format!("nested/out.parquet", "parquet"),
            input: local_file_payload_with_format(DataPlaneFormat::Parquet, b"PAR1".to_vec()),
            limits: abi_limits(),
            allowed_capabilities: local_file_capabilities(),
        })
        .expect("parquet local artifact sink should write");

    assert_eq!(
        std::fs::read(root.join("nested/out.parquet")).unwrap(),
        b"PAR1"
    );
    let endpoint_ref = response.receipt.endpoint_ref.as_deref().expect("redacted endpoint");
    let data_hash = blake3::hash(b"PAR1").to_hex().to_string();
    assert!(endpoint_ref.contains("path_hash="));
    assert!(endpoint_ref.contains(&data_hash));
    assert!(!endpoint_ref.contains("nested/out.parquet"));
    assert!(!endpoint_ref.contains("schema-hash"));
    assert_eq!(response.receipt.output_data_hash.as_deref(), Some(data_hash.as_str()));
    assert!(response.receipt.input_schema_hash.is_none());
    assert!(response.receipt.output_schema_hash.is_none());
    assert!(!endpoint_ref.contains(root.to_string_lossy().as_ref()));
    assert!(!endpoint_ref.contains("PAR1"));
    let _cleanup_after = std::fs::remove_dir_all(&root);
}

#[cfg(feature = "local-file-adapter")]
#[test]
fn local_file_provider_rejects_unsupported_sink_format_before_writing() {
    let root = local_file_test_root("unsupported-sink-format");
    let _cleanup_before = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("create local provider root");
    let provider = LocalFileIoProvider::new(root.clone(), abi_limits(), local_file_capabilities());

    let result = provider.sink(&SinkRequest {
        provider: LOCAL_FILE_PROVIDER_NAME.to_string(),
        endpoint: LOCAL_FILE_SINK_ENDPOINT.to_string(),
        params: local_file_params_with_format!("blocked.csv", "csv"),
        input: data_payload(b"abc".to_vec()),
        limits: abi_limits(),
        allowed_capabilities: local_file_capabilities(),
    });

    assert!(matches!(
        result,
        Err(TransformRegistryError::LocalEndpointFailed { function, reason })
            if function == "sink" && reason.contains("unsupported")
    ));
    assert!(!root.join("blocked.csv").exists());
    let _cleanup_after = std::fs::remove_dir_all(&root);
}

#[cfg(feature = "local-file-adapter")]
#[test]
fn local_file_provider_rejects_format_mismatch_before_writing() {
    let root = local_file_test_root("format-mismatch");
    let _cleanup_before = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("create local provider root");
    let provider = LocalFileIoProvider::new(root.clone(), abi_limits(), local_file_capabilities());

    let result = provider.sink(&SinkRequest {
        provider: LOCAL_FILE_PROVIDER_NAME.to_string(),
        endpoint: LOCAL_FILE_SINK_ENDPOINT.to_string(),
        params: local_file_params_with_format!("blocked.parquet", "parquet"),
        input: data_payload(b"abc".to_vec()),
        limits: abi_limits(),
        allowed_capabilities: local_file_capabilities(),
    });

    assert!(matches!(
        result,
        Err(TransformRegistryError::LocalEndpointDenied { function, reason })
            if function == "sink" && reason.contains("format must match")
    ));
    assert!(!root.join("blocked.parquet").exists());
    let _cleanup_after = std::fs::remove_dir_all(&root);
}

#[cfg(feature = "local-file-adapter")]
#[test]
fn local_file_provider_preserves_existing_sink_without_overwrite_policy() {
    let root = local_file_test_root("preserve-existing-sink");
    let _cleanup_before = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("create local provider root");
    std::fs::write(root.join("existing.arrow"), b"existing").expect("seed existing artifact");
    let provider = LocalFileIoProvider::new(root.clone(), abi_limits(), local_file_capabilities());

    let result = provider.sink(&SinkRequest {
        provider: LOCAL_FILE_PROVIDER_NAME.to_string(),
        endpoint: LOCAL_FILE_SINK_ENDPOINT.to_string(),
        params: local_file_params("existing.arrow"),
        input: local_file_payload(b"replacement".to_vec()),
        limits: abi_limits(),
        allowed_capabilities: local_file_capabilities(),
    });

    assert!(matches!(
        result,
        Err(TransformRegistryError::LocalEndpointDenied { function, reason })
            if function == "sink" && reason.contains("refuses an existing artifact")
    ));
    assert_eq!(
        std::fs::read(root.join("existing.arrow")).unwrap(),
        b"existing"
    );
    let _cleanup_after = std::fs::remove_dir_all(&root);
}

#[cfg(feature = "local-file-adapter")]
#[test]
fn local_file_provider_rejects_blank_sink_path_during_shared_admission() {
    let root = local_file_test_root("blank-sink-path");
    let _cleanup_before = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("create local provider root");
    let provider = LocalFileIoProvider::new(root.clone(), abi_limits(), local_file_capabilities());

    let result = provider.sink(&SinkRequest {
        provider: LOCAL_FILE_PROVIDER_NAME.to_string(),
        endpoint: LOCAL_FILE_SINK_ENDPOINT.to_string(),
        params: local_file_params(""),
        input: data_payload(b"abc".to_vec()),
        limits: abi_limits(),
        allowed_capabilities: local_file_capabilities(),
    });

    assert!(matches!(
        result,
        Err(TransformRegistryError::LocalEndpointDenied { function, reason })
            if function == "local file sink" && reason.contains("MissingTargetIdentity")
    ));
    assert!(std::fs::read_dir(&root).unwrap().next().is_none());
    let _cleanup_after = std::fs::remove_dir_all(&root);
}

#[cfg(feature = "local-file-adapter")]
#[test]
fn local_file_provider_rejects_oversized_source_payload() {
    let root = local_file_test_root("oversized-source");
    let _cleanup_before = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("create local provider root");
    let fixture_path = root.join("too-large.arrow");
    std::fs::write(&fixture_path, b"0123456789abcdefg").expect("write oversized fixture");
    let fixture_bytes = std::fs::metadata(&fixture_path)
        .expect("read oversized fixture metadata")
        .len();
    assert!(fixture_bytes > abi_limits().max_payload_bytes);
    let provider = LocalFileIoProvider::new(root.clone(), abi_limits(), local_file_capabilities());

    let result = provider.source(&SourceRequest {
        provider: LOCAL_FILE_PROVIDER_NAME.to_string(),
        endpoint: LOCAL_FILE_SOURCE_ENDPOINT.to_string(),
        params: local_file_params("too-large.arrow"),
        limits: abi_limits(),
        allowed_capabilities: local_file_capabilities(),
    });

    assert!(matches!(
        result,
        Err(TransformRegistryError::LocalEndpointDenied { function, reason })
            if function == "source" && reason.contains("max_payload_bytes")
    ));
    let _cleanup_after = std::fs::remove_dir_all(&root);
}
