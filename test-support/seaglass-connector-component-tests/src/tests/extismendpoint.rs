#[cfg(feature = "local-file-adapter")]
#[test]
fn endpoint_provider_trait_denies_local_source_policy_before_file_read() {
    let root = local_file_test_root("trait-denied-source-policy");
    std::fs::create_dir_all(&root).expect("create local provider root");
    let mut provider = LocalFileIoProvider::new(root, abi_limits(), local_file_capabilities());
    let endpoint_provider: &mut dyn ProviderEndpointProvider = &mut provider;
    let result = endpoint_provider.dispatch_source_endpoint(&SourceRequest {
        provider: LOCAL_FILE_PROVIDER_NAME.to_string(),
        endpoint: LOCAL_FILE_SOURCE_ENDPOINT.to_string(),
        params: local_file_params("missing.arrow"),
        limits: abi_limits(),
        allowed_capabilities: vec![ProviderCapability::SourceRead],
    });

    assert!(matches!(
        result,
        Err(TransformRegistryError::LocalEndpointDenied { .. })
    ));
}

#[cfg(feature = "extism-wasm-adapter")]
#[test]
fn extism_adapter_denies_endpoint_calls_without_policy() {
    let host = MockExtismHost::default()
        .with_json_response("source", &source_response(data_payload(vec![1, 2, 3])));
    let mut adapter = ExtismWasmProviderAdapter::new(
        host,
        abi_limits(),
        vec![ProviderCapability::PureTransformPlan],
    );
    let request = SourceRequest {
        provider: "fixture-extism".to_string(),
        endpoint: "fixture_endpoint".to_string(),
        params: std::collections::BTreeMap::new(),
        limits: abi_limits(),
        allowed_capabilities: vec![ProviderCapability::SourceRead],
    };

    let result = adapter.source(&request);

    assert!(matches!(
        result,
        Err(TransformRegistryError::ExtismEndpointDenied { .. })
    ));
    assert!(adapter.host().calls.is_empty());
}

#[cfg(feature = "extism-wasm-adapter")]
#[test]
fn extism_adapter_rejects_endpoint_receipt_capability_escalation() {
    let host = MockExtismHost::default().with_json_response(
        "sink",
        &sink_response(vec![
            ProviderCapability::SinkWrite,
            ProviderCapability::Network,
        ]),
    );
    let mut adapter = ExtismWasmProviderAdapter::new(
        host,
        abi_limits(),
        vec![ProviderCapability::SinkWrite, ProviderCapability::Network],
    );
    let request = SinkRequest {
        provider: "fixture-extism".to_string(),
        endpoint: "fixture_endpoint".to_string(),
        params: std::collections::BTreeMap::new(),
        input: data_payload(vec![1, 2, 3]),
        limits: abi_limits(),
        allowed_capabilities: vec![ProviderCapability::SinkWrite],
    };

    let result = adapter.sink(&request);

    assert!(matches!(
        result,
        Err(TransformRegistryError::ExtismInvalidPayload { .. })
    ));
    assert_eq!(adapter.host().calls, vec!["sink".to_string()]);
}

#[cfg(feature = "extism-wasm-adapter")]
#[test]
fn extism_adapter_rejects_endpoint_requests_with_ungranted_sensitive_capabilities() {
    for capability in [
        ProviderCapability::FilesystemRead,
        ProviderCapability::FilesystemWrite,
        ProviderCapability::Network,
        ProviderCapability::CredentialRef,
    ] {
        let host = MockExtismHost::default()
            .with_json_response("source", &source_response(data_payload(vec![1, 2, 3])));
        let mut adapter = ExtismWasmProviderAdapter::new(
            host,
            abi_limits(),
            vec![ProviderCapability::SourceRead],
        );
        let request = SourceRequest {
            provider: "fixture-extism".to_string(),
            endpoint: "fixture_endpoint".to_string(),
            params: std::collections::BTreeMap::new(),
            limits: abi_limits(),
            allowed_capabilities: vec![ProviderCapability::SourceRead, capability],
        };

        let result = adapter.source(&request);

        assert!(matches!(
            result,
            Err(TransformRegistryError::ExtismInvalidPayload { .. })
        ));
        assert!(adapter.host().calls.is_empty());
    }
}

#[cfg(feature = "extism-wasm-adapter")]
#[test]
fn extism_adapter_rejects_oversized_source_output_and_sink_input() {
    let host = MockExtismHost::default()
        .with_json_response("source", &source_response(data_payload(vec![0; 17])))
        .with_json_response("sink", &sink_response(vec![ProviderCapability::SinkWrite]));
    let mut adapter = ExtismWasmProviderAdapter::new(
        host,
        abi_limits(),
        vec![
            ProviderCapability::SourceRead,
            ProviderCapability::SinkWrite,
        ],
    );
    let source_request = SourceRequest {
        provider: "fixture-extism".to_string(),
        endpoint: "fixture_endpoint".to_string(),
        params: std::collections::BTreeMap::new(),
        limits: abi_limits(),
        allowed_capabilities: vec![ProviderCapability::SourceRead],
    };
    let sink_request = SinkRequest {
        provider: "fixture-extism".to_string(),
        endpoint: "fixture_endpoint".to_string(),
        params: std::collections::BTreeMap::new(),
        input: data_payload(vec![0; 17]),
        limits: abi_limits(),
        allowed_capabilities: vec![ProviderCapability::SinkWrite],
    };

    let source_result = adapter.source(&source_request);
    let sink_result = adapter.sink(&sink_request);

    assert!(matches!(
        source_result,
        Err(TransformRegistryError::ExtismInvalidPayload { .. })
    ));
    assert!(matches!(
        sink_result,
        Err(TransformRegistryError::ExtismInvalidPayload { .. })
    ));
    assert_eq!(adapter.host().calls, vec!["source".to_string()]);
}
