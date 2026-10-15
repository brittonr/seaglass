#[cfg(feature = "duckdb-adapter")]
#[test]
fn local_duckdb_provider_manifest_registers_source_and_sink_endpoints() {
    let provider = LocalDuckDbIoProvider::new(
        local_file_test_root("duckdb-manifest"),
        abi_limits(),
        local_file_capabilities(),
    );
    let manifest = provider.manifest();

    assert_eq!(manifest.provider.name, LOCAL_DUCKDB_PROVIDER_NAME);
    assert_eq!(manifest.provider.adapter, ProviderAdapterKind::StaticNative);
    assert!(manifest.operations.is_empty());
    assert_eq!(manifest.source_endpoints.len(), 1);
    assert_eq!(manifest.sink_endpoints.len(), 1);
    assert_eq!(
        manifest.source_endpoints[0].name,
        LOCAL_DUCKDB_SOURCE_ENDPOINT
    );
    assert_eq!(manifest.source_endpoints[0].mode, EndpointMode::Source);
    assert_eq!(manifest.sink_endpoints[0].name, LOCAL_DUCKDB_SINK_ENDPOINT);
    assert_eq!(manifest.sink_endpoints[0].mode, EndpointMode::Sink);
    assert!(manifest.source_endpoints[0].sink_declaration.is_none());
    assert!(manifest.sink_endpoints[0].sink_declaration.is_some());
    assert_eq!(
        manifest.source_endpoints[0].capabilities,
        vec![
            ProviderCapability::SourceRead,
            ProviderCapability::FilesystemRead
        ]
    );
    assert_eq!(
        manifest.sink_endpoints[0].capabilities,
        vec![
            ProviderCapability::SinkWrite,
            ProviderCapability::FilesystemWrite
        ]
    );

    let mut registry = AbiProviderRegistry::new();
    let register_result = registry.register_manifest(manifest);
    let resolved_source =
        registry.resolve_source_endpoint(LOCAL_DUCKDB_PROVIDER_NAME, LOCAL_DUCKDB_SOURCE_ENDPOINT);
    let resolved_sink =
        registry.resolve_sink_endpoint(LOCAL_DUCKDB_PROVIDER_NAME, LOCAL_DUCKDB_SINK_ENDPOINT);

    assert!(register_result.is_ok());
    assert!(matches!(
        resolved_source,
        Some((ref manifest, ref endpoint))
            if manifest.provider.name == LOCAL_DUCKDB_PROVIDER_NAME
                && endpoint.name == LOCAL_DUCKDB_SOURCE_ENDPOINT
    ));
    assert!(matches!(
        resolved_sink,
        Some((ref manifest, ref endpoint))
            if manifest.provider.name == LOCAL_DUCKDB_PROVIDER_NAME
                && endpoint.name == LOCAL_DUCKDB_SINK_ENDPOINT
    ));
}

#[cfg(feature = "duckdb-adapter")]
#[test]
fn local_duckdb_provider_denies_path_escape_before_execution() {
    let provider = LocalDuckDbIoProvider::new(
        local_file_test_root("duckdb-path-escape"),
        abi_limits(),
        local_file_capabilities(),
    );

    let source_result = provider.source(&SourceRequest {
        provider: LOCAL_DUCKDB_PROVIDER_NAME.to_string(),
        endpoint: LOCAL_DUCKDB_SOURCE_ENDPOINT.to_string(),
        params: local_duckdb_params("../escape.duckdb"),
        limits: abi_limits(),
        allowed_capabilities: vec![
            ProviderCapability::SourceRead,
            ProviderCapability::FilesystemRead,
        ],
    });
    let sink_result = provider.sink(&SinkRequest {
        provider: LOCAL_DUCKDB_PROVIDER_NAME.to_string(),
        endpoint: LOCAL_DUCKDB_SINK_ENDPOINT.to_string(),
        params: local_duckdb_sink_params!("/tmp/escape.duckdb", "people", "append"),
        input: data_payload(b"abc".to_vec()),
        limits: abi_limits(),
        allowed_capabilities: vec![
            ProviderCapability::SinkWrite,
            ProviderCapability::FilesystemWrite,
        ],
    });

    assert!(matches!(
        source_result,
        Err(TransformRegistryError::LocalEndpointDenied { function, reason })
            if function == "duckdb source" && reason.contains("relative path")
    ));
    assert!(matches!(
        sink_result,
        Err(TransformRegistryError::LocalEndpointDenied { function, reason })
            if function == "duckdb sink" && reason.contains("relative path")
    ));
}

#[cfg(feature = "duckdb-adapter")]
#[test]
fn local_duckdb_provider_reads_bounded_table_as_parquet() {
    let root = local_file_test_root("duckdb-source-table");
    let _cleanup_before = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("create DuckDB provider root");
    let database_path = root.join("data.duckdb");
    let connection = duckdb::Connection::open(&database_path).expect("open test DuckDB database");
    connection
            .execute_batch("CREATE TABLE people(id INTEGER, name VARCHAR); INSERT INTO people VALUES (1, 'Ada'), (2, 'Grace');")
            .expect("seed test DuckDB table");
    drop(connection);
    let provider =
        LocalDuckDbIoProvider::new(root.clone(), duckdb_abi_limits(), local_file_capabilities());
    let mut params = local_duckdb_params("data.duckdb");
    let previous = params.insert(
        LOCAL_DUCKDB_TABLE_PARAM.to_string(),
        AbiValue::String("people".to_string()),
    );
    assert!(previous.is_none());

    let result = provider
        .source(&SourceRequest {
            provider: LOCAL_DUCKDB_PROVIDER_NAME.to_string(),
            endpoint: LOCAL_DUCKDB_SOURCE_ENDPOINT.to_string(),
            params,
            limits: duckdb_abi_limits(),
            allowed_capabilities: vec![
                ProviderCapability::SourceRead,
                ProviderCapability::FilesystemRead,
            ],
        })
        .expect("read local DuckDB table");

    assert_eq!(result.output.format, DataPlaneFormat::Parquet);
    assert_eq!(result.output.row_count, Some(2));
    assert!(result.output.byte_count > 0);
    assert!(
        result
            .output
            .bytes
            .as_ref()
            .is_some_and(|bytes| bytes.starts_with(b"PAR1"))
    );
    assert_eq!(result.receipt.mode, ExecutionMode::SourceRead);
    assert_eq!(
        result.receipt.capabilities_used,
        vec![
            ProviderCapability::SourceRead,
            ProviderCapability::FilesystemRead
        ]
    );
    let source_ref = result.receipt.endpoint_ref.as_deref().unwrap_or_default();
    assert!(source_ref.contains("db_hash="));
    assert!(source_ref.contains("identity_hash="));
    assert!(source_ref.contains("rows=2"));
    assert!(source_ref.contains("bytes="));
    assert!(source_ref.contains("write_mode=read"));
    let _cleanup_after = std::fs::remove_dir_all(&root);
}
