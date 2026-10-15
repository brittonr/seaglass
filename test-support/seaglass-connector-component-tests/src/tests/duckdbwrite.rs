#[cfg(feature = "duckdb-adapter")]
fn assert_duckdb_sink_receipts(
    root: &std::path::Path,
    sink_response: &SinkResponse,
    append_response: &SinkResponse,
) {
    const EXPECTED_MERGED_ROWS: i64 = 4;
    let target_connection =
        duckdb::Connection::open(root.join("target.duckdb")).expect("open target database");
    let row_count: i64 = target_connection
        .query_row("SELECT COUNT(*) FROM people_out", [], |row| row.get(0))
        .expect("count target rows");
    assert_eq!(row_count, EXPECTED_MERGED_ROWS);
    assert_eq!(sink_response.receipt.mode, ExecutionMode::SinkWrite);
    assert_eq!(append_response.receipt.mode, ExecutionMode::SinkWrite);
    let overwrite_ref = sink_response
        .receipt
        .endpoint_ref
        .as_deref()
        .unwrap_or_default();
    assert!(overwrite_ref.contains("db_hash="));
    assert!(overwrite_ref.contains("identity_hash="));
    assert!(overwrite_ref.contains("rows=2"));
    assert!(overwrite_ref.contains("bytes="));
    assert!(overwrite_ref.contains("write_mode=overwrite"));
    let append_ref = append_response
        .receipt
        .endpoint_ref
        .as_deref()
        .unwrap_or_default();
    assert!(append_ref.contains("write_mode=append"));
}

#[cfg(feature = "duckdb-adapter")]
#[test]
fn local_duckdb_provider_writes_bounded_parquet_payload_with_explicit_mode() {
    let root = local_file_test_root("duckdb-sink-table");
    let _cleanup_before = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("create DuckDB provider root");
    let source_database_path = root.join("source.duckdb");
    let connection =
        duckdb::Connection::open(&source_database_path).expect("open source DuckDB database");
    connection
            .execute_batch("CREATE TABLE people(id INTEGER, name VARCHAR); INSERT INTO people VALUES (1, 'Ada'), (2, 'Grace');")
            .expect("seed source DuckDB table");
    drop(connection);
    let provider =
        LocalDuckDbIoProvider::new(root.clone(), duckdb_abi_limits(), local_file_capabilities());
    let mut source_params = local_duckdb_params("source.duckdb");
    let previous_source_table = source_params.insert(
        LOCAL_DUCKDB_TABLE_PARAM.to_string(),
        AbiValue::String("people".to_string()),
    );
    assert!(previous_source_table.is_none());
    let source_response = provider
        .source(&SourceRequest {
            provider: LOCAL_DUCKDB_PROVIDER_NAME.to_string(),
            endpoint: LOCAL_DUCKDB_SOURCE_ENDPOINT.to_string(),
            params: source_params,
            limits: duckdb_abi_limits(),
            allowed_capabilities: vec![
                ProviderCapability::SourceRead,
                ProviderCapability::FilesystemRead,
            ],
        })
        .expect("read source table as payload");
    assert_eq!(source_response.output.format, DataPlaneFormat::Parquet);

    let sink_response = provider
        .sink(&SinkRequest {
            provider: LOCAL_DUCKDB_PROVIDER_NAME.to_string(),
            endpoint: LOCAL_DUCKDB_SINK_ENDPOINT.to_string(),
            params: local_duckdb_sink_params!("target.duckdb", "people_out", "overwrite"),
            input: source_response.output.clone(),
            limits: duckdb_abi_limits(),
            allowed_capabilities: vec![
                ProviderCapability::SinkWrite,
                ProviderCapability::FilesystemWrite,
            ],
        })
        .expect("overwrite target table from payload");
    let append_response = provider
        .sink(&SinkRequest {
            provider: LOCAL_DUCKDB_PROVIDER_NAME.to_string(),
            endpoint: LOCAL_DUCKDB_SINK_ENDPOINT.to_string(),
            params: local_duckdb_sink_params!("target.duckdb", "people_out", "append"),
            input: source_response.output,
            limits: duckdb_abi_limits(),
            allowed_capabilities: vec![
                ProviderCapability::SinkWrite,
                ProviderCapability::FilesystemWrite,
            ],
        })
        .expect("append target table from payload");
    assert_duckdb_sink_receipts(&root, &sink_response, &append_response);
    let _cleanup_after = std::fs::remove_dir_all(&root);
}

#[cfg(feature = "duckdb-adapter")]
#[test]
fn local_duckdb_provider_denies_invalid_table_and_mode() {
    let root = local_file_test_root("duckdb-invalid-sink-policy");
    let _cleanup_before = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("create DuckDB provider root");
    let provider =
        LocalDuckDbIoProvider::new(root.clone(), duckdb_abi_limits(), local_file_capabilities());
    let invalid_table = provider.sink(&SinkRequest {
        provider: LOCAL_DUCKDB_PROVIDER_NAME.to_string(),
        endpoint: LOCAL_DUCKDB_SINK_ENDPOINT.to_string(),
        params: local_duckdb_sink_params!("target.duckdb", "people;drop", "overwrite"),
        input: data_payload_with_format(DataPlaneFormat::Parquet, b"PAR1".to_vec()),
        limits: duckdb_abi_limits(),
        allowed_capabilities: vec![
            ProviderCapability::SinkWrite,
            ProviderCapability::FilesystemWrite,
        ],
    });
    assert!(matches!(
        invalid_table,
        Err(TransformRegistryError::LocalEndpointDenied { function, reason })
            if function == "duckdb sink" && reason.contains("simple DuckDB identifier")
    ));
    let invalid_mode = provider.sink(&SinkRequest {
        provider: LOCAL_DUCKDB_PROVIDER_NAME.to_string(),
        endpoint: LOCAL_DUCKDB_SINK_ENDPOINT.to_string(),
        params: local_duckdb_sink_params!("target.duckdb", "people", "merge"),
        input: data_payload_with_format(DataPlaneFormat::Parquet, b"PAR1".to_vec()),
        limits: duckdb_abi_limits(),
        allowed_capabilities: vec![
            ProviderCapability::SinkWrite,
            ProviderCapability::FilesystemWrite,
        ],
    });
    assert!(matches!(
        invalid_mode,
        Err(TransformRegistryError::LocalEndpointFailed { function, reason })
            if function == "duckdb sink" && reason.contains("write_mode")
    ));
    let _cleanup_after = std::fs::remove_dir_all(&root);
}

#[cfg(feature = "duckdb-adapter")]
#[test]
fn local_duckdb_provider_denies_invalid_schema_and_missing_bytes() {
    let root = local_file_test_root("duckdb-invalid-payload-policy");
    let _cleanup_before = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("create DuckDB provider root");
    let provider =
        LocalDuckDbIoProvider::new(root.clone(), duckdb_abi_limits(), local_file_capabilities());
    let mut invalid_schema_payload =
        data_payload_with_format(DataPlaneFormat::Parquet, b"PAR1".to_vec());
    invalid_schema_payload.schema_hash.clear();
    let invalid_schema = provider.sink(&SinkRequest {
        provider: LOCAL_DUCKDB_PROVIDER_NAME.to_string(),
        endpoint: LOCAL_DUCKDB_SINK_ENDPOINT.to_string(),
        params: local_duckdb_sink_params!("target.duckdb", "people", "overwrite"),
        input: invalid_schema_payload,
        limits: duckdb_abi_limits(),
        allowed_capabilities: vec![
            ProviderCapability::SinkWrite,
            ProviderCapability::FilesystemWrite,
        ],
    });
    assert!(matches!(
        invalid_schema,
        Err(TransformRegistryError::LocalEndpointDenied { function, reason })
            if function == "duckdb sink" && reason.contains("SchemaRequired")
    ));
    let mut missing_bytes_payload =
        data_payload_with_format(DataPlaneFormat::Parquet, b"PAR1".to_vec());
    missing_bytes_payload.bytes = None;
    let missing_bytes = provider.sink(&SinkRequest {
        provider: LOCAL_DUCKDB_PROVIDER_NAME.to_string(),
        endpoint: LOCAL_DUCKDB_SINK_ENDPOINT.to_string(),
        params: local_duckdb_sink_params!("target.duckdb", "people", "overwrite"),
        input: missing_bytes_payload,
        limits: duckdb_abi_limits(),
        allowed_capabilities: vec![
            ProviderCapability::SinkWrite,
            ProviderCapability::FilesystemWrite,
        ],
    });
    assert!(matches!(
        missing_bytes,
        Err(TransformRegistryError::LocalEndpointFailed { function, reason })
            if function == "duckdb sink" && reason.contains("inline payload bytes")
    ));
    assert_eq!(duckdb_temp_file_count(&root), 0);
    let _cleanup_after = std::fs::remove_dir_all(&root);
}
