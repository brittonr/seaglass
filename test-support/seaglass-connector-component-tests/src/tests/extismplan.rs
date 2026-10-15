#[cfg(feature = "extism-wasm-adapter")]
#[test]
fn extism_adapter_loads_metadata_validates_and_plans() {
    let host = MockExtismHost::default()
        .with_json_response(
            "metadata",
            &extism_manifest(vec![ProviderCapability::PureTransformPlan]),
        )
        .with_json_response(
            "validate",
            &ValidateResponse {
                valid: true,
                output_schema: Some(empty_schema()),
                diagnostics: Vec::new(),
                requested_capabilities: vec![ProviderCapability::PureTransformPlan],
            },
        )
        .with_json_response("plan", &plan_response());
    let mut adapter = ExtismWasmProviderAdapter::new(
        host,
        abi_limits(),
        vec![ProviderCapability::PureTransformPlan],
    );
    let request = PlanRequest {
        provider: "fixture-extism".to_string(),
        operation: "remove_fixture".to_string(),
        params: std::collections::BTreeMap::new(),
        input_schema: empty_schema(),
        limits: abi_limits(),
        allowed_capabilities: vec![ProviderCapability::PureTransformPlan],
    };
    let validate_request = ValidateRequest {
        provider: request.provider.clone(),
        operation: request.operation.clone(),
        params: std::collections::BTreeMap::new(),
        input_schema: empty_schema(),
        limits: abi_limits(),
        allowed_capabilities: vec![ProviderCapability::PureTransformPlan],
    };

    let manifest = adapter.load_manifest();
    let validation = adapter.validate_args(&validate_request);
    let plan = adapter.plan(&request);

    assert!(
        matches!(manifest, Ok(ref manifest) if manifest.provider.adapter == ProviderAdapterKind::ExtismWasm)
    );
    assert!(matches!(validation, Ok(ref response) if response.valid));
    assert!(matches!(plan, Ok(ref response) if response.plan.is_some()));
    assert_eq!(
        adapter.host().calls,
        vec![
            "metadata".to_string(),
            "validate".to_string(),
            "plan".to_string()
        ]
    );
}

#[cfg(feature = "extism-wasm-adapter")]
#[test]
fn extism_adapter_denies_run_without_materialized_policy() {
    let host = MockExtismHost::default()
        .with_json_response("run", &run_response(data_payload(vec![1, 2, 3])));
    let mut adapter = ExtismWasmProviderAdapter::new(
        host,
        abi_limits(),
        vec![ProviderCapability::PureTransformPlan],
    );
    let request = RunRequest {
        provider: "fixture-extism".to_string(),
        operation: "remove_fixture".to_string(),
        params: std::collections::BTreeMap::new(),
        input: data_payload(vec![1, 2, 3]),
        limits: abi_limits(),
        allowed_capabilities: vec![ProviderCapability::PureTransformPlan],
    };

    let result = adapter.run(&request);

    assert!(matches!(
        result,
        Err(TransformRegistryError::ExtismRunDenied { .. })
    ));
    assert!(adapter.host().calls.is_empty());
}

#[cfg(feature = "extism-wasm-adapter")]
#[test]
fn extism_adapter_allows_bounded_materialized_run() {
    let host = MockExtismHost::default()
        .with_json_response("run", &run_response(data_payload(vec![4, 5, 6])));
    let mut adapter = ExtismWasmProviderAdapter::new(
        host,
        abi_limits(),
        vec![
            ProviderCapability::PureTransformPlan,
            ProviderCapability::MaterializedRun,
        ],
    );
    let request = RunRequest {
        provider: "fixture-extism".to_string(),
        operation: "remove_fixture".to_string(),
        params: std::collections::BTreeMap::new(),
        input: data_payload(vec![1, 2, 3]),
        limits: abi_limits(),
        allowed_capabilities: vec![ProviderCapability::MaterializedRun],
    };

    let response = adapter.run(&request);

    assert!(matches!(response, Ok(ref response) if response.output.byte_count == 3));
    assert_eq!(adapter.host().calls, vec!["run".to_string()]);
}

#[cfg(feature = "extism-wasm-adapter")]
#[test]
fn extism_adapter_rejects_oversized_run_output() {
    let host = MockExtismHost::default()
        .with_json_response("run", &run_response(data_payload(vec![0; 17])));
    let mut adapter = ExtismWasmProviderAdapter::new(
        host,
        abi_limits(),
        vec![ProviderCapability::MaterializedRun],
    );
    let request = RunRequest {
        provider: "fixture-extism".to_string(),
        operation: "remove_fixture".to_string(),
        params: std::collections::BTreeMap::new(),
        input: data_payload(vec![1, 2, 3]),
        limits: abi_limits(),
        allowed_capabilities: vec![ProviderCapability::MaterializedRun],
    };

    let response = adapter.run(&request);

    assert!(matches!(
        response,
        Err(TransformRegistryError::ExtismInvalidPayload { .. })
    ));
    assert_eq!(adapter.host().calls, vec!["run".to_string()]);
}

#[cfg(feature = "extism-wasm-adapter")]
#[test]
fn extism_adapter_allows_source_and_sink_endpoint_calls() {
    let host = MockExtismHost::default()
        .with_json_response("source", &source_response(data_payload(vec![7, 8, 9])))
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
        input: data_payload(vec![1, 2, 3]),
        limits: abi_limits(),
        allowed_capabilities: vec![ProviderCapability::SinkWrite],
    };

    let source = adapter.source(&source_request);
    let sink = adapter.sink(&sink_request);

    assert!(matches!(source, Ok(ref response) if response.output.byte_count == 3));
    assert!(matches!(
        sink,
        Ok(ref response) if response.receipt.mode == ExecutionMode::SinkWrite
    ));
    assert_eq!(
        adapter.host().calls,
        vec!["source".to_string(), "sink".to_string()]
    );
}

#[cfg(feature = "extism-wasm-adapter")]
#[test]
fn endpoint_provider_trait_dispatches_extism_source_and_sink() {
    let host = MockExtismHost::default()
        .with_json_response(
            "metadata",
            &extism_manifest(vec![
                ProviderCapability::SourceRead,
                ProviderCapability::SinkWrite,
            ]),
        )
        .with_json_response("source", &source_response(data_payload(vec![7, 8, 9])))
        .with_json_response("sink", &sink_response(vec![ProviderCapability::SinkWrite]));
    let mut adapter = ExtismWasmProviderAdapter::new(
        host,
        abi_limits(),
        vec![
            ProviderCapability::SourceRead,
            ProviderCapability::SinkWrite,
        ],
    );
    let provider: &mut dyn ProviderEndpointProvider = &mut adapter;
    let manifest = provider
        .endpoint_manifest()
        .expect("trait manifest should load through adapter");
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
        input: data_payload(vec![1, 2, 3]),
        limits: abi_limits(),
        allowed_capabilities: vec![ProviderCapability::SinkWrite],
    };
    let source = provider.dispatch_source_endpoint(&source_request);
    let sink = provider.dispatch_sink_endpoint(&sink_request);

    assert_eq!(manifest.provider.name, "fixture-extism");
    assert_eq!(provider.endpoint_limits(), abi_limits());
    assert_eq!(
        provider.endpoint_allowed_capabilities(),
        [
            ProviderCapability::SourceRead,
            ProviderCapability::SinkWrite
        ]
    );
    assert!(matches!(source, Ok(ref response) if response.output.byte_count == 3));
    assert!(matches!(
        sink,
        Ok(ref response) if response.receipt.mode == ExecutionMode::SinkWrite
    ));
}
