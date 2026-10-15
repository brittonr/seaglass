#[cfg(feature = "duckdb-adapter")]
#[test]
fn local_duckdb_provider_cleans_temp_file_on_write_failure() {
    let root = local_file_test_root("duckdb-write-failure-cleanup");
    let _cleanup_before = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("create DuckDB provider root");
    let provider =
        LocalDuckDbIoProvider::new(root.clone(), duckdb_abi_limits(), local_file_capabilities());

    let result = provider.sink(&SinkRequest {
        provider: LOCAL_DUCKDB_PROVIDER_NAME.to_string(),
        endpoint: LOCAL_DUCKDB_SINK_ENDPOINT.to_string(),
        params: local_duckdb_sink_params!("target.duckdb", "missing_table", "append"),
        input: data_payload_with_format(DataPlaneFormat::Parquet, b"PAR1".to_vec()),
        limits: duckdb_abi_limits(),
        allowed_capabilities: vec![
            ProviderCapability::SinkWrite,
            ProviderCapability::FilesystemWrite,
        ],
    });

    assert!(result.is_err(), "append to missing table should fail");
    assert_eq!(duckdb_temp_file_count(&root), 0);
    let _cleanup_after = std::fs::remove_dir_all(&root);
}

#[cfg(feature = "duckdb-adapter")]
#[test]
fn local_duckdb_provider_sink_receipt_redacts_database_table_and_payload() {
    let root = local_file_test_root("duckdb-redacted-receipt");
    let _cleanup_before = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("create DuckDB provider root");
    let source_database_path = root.join("source.duckdb");
    let connection =
        duckdb::Connection::open(&source_database_path).expect("open source DuckDB database");
    connection
        .execute_batch(
            "CREATE TABLE people(id INTEGER, name VARCHAR); INSERT INTO people VALUES (1, 'Ada');",
        )
        .expect("seed source DuckDB table");
    drop(connection);
    let provider =
        LocalDuckDbIoProvider::new(root.clone(), duckdb_abi_limits(), local_file_capabilities());
    let mut source_params = local_duckdb_params("source.duckdb");
    source_params.insert(
        LOCAL_DUCKDB_TABLE_PARAM.to_string(),
        AbiValue::String("people".to_string()),
    );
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

    let sink = provider
        .sink(&SinkRequest {
            provider: LOCAL_DUCKDB_PROVIDER_NAME.to_string(),
            endpoint: LOCAL_DUCKDB_SINK_ENDPOINT.to_string(),
            params: local_duckdb_sink_params!("target.duckdb", "people_out", "overwrite"),
            input: source_response.output,
            limits: duckdb_abi_limits(),
            allowed_capabilities: vec![
                ProviderCapability::SinkWrite,
                ProviderCapability::FilesystemWrite,
            ],
        })
        .expect("write DuckDB sink payload");
    let receipt = serde_json::to_string(&sink.receipt).expect("serialize DuckDB receipt");

    assert!(receipt.contains("db_hash="));
    assert!(receipt.contains("identity_hash="));
    assert!(receipt.contains("write_mode=overwrite"));
    assert!(!receipt.contains(root.to_string_lossy().as_ref()));
    assert!(!receipt.contains("target.duckdb"));
    assert!(!receipt.contains("people_out"));
    assert!(!receipt.contains("Ada"));
    assert_eq!(duckdb_temp_file_count(&root), 0);
    let _cleanup_after = std::fs::remove_dir_all(&root);
}

#[cfg(feature = "duckdb-adapter")]
#[test]
fn local_duckdb_provider_denies_unsafe_query_before_execution() {
    let provider = LocalDuckDbIoProvider::new(
        local_file_test_root("duckdb-denied-query"),
        abi_limits(),
        local_file_capabilities(),
    );
    let mut params = local_duckdb_params("data.duckdb");
    let previous = params.insert(
        LOCAL_DUCKDB_QUERY_PARAM.to_string(),
        AbiValue::String("SELECT * FROM people; DROP TABLE people".to_string()),
    );
    assert!(previous.is_none());

    let result = provider.source(&SourceRequest {
        provider: LOCAL_DUCKDB_PROVIDER_NAME.to_string(),
        endpoint: LOCAL_DUCKDB_SOURCE_ENDPOINT.to_string(),
        params,
        limits: abi_limits(),
        allowed_capabilities: vec![
            ProviderCapability::SourceRead,
            ProviderCapability::FilesystemRead,
        ],
    });

    assert!(matches!(
        result,
        Err(TransformRegistryError::LocalEndpointDenied { function, reason })
            if function == "duckdb source" && reason.contains("read-only SELECT")
    ));
}

#[cfg(feature = "duckdb-adapter")]
fn local_duckdb_params(path: &str) -> std::collections::BTreeMap<String, AbiValue> {
    let mut params = std::collections::BTreeMap::new();
    let previous_path = params.insert(
        LOCAL_DUCKDB_PATH_PARAM.to_string(),
        AbiValue::String(path.to_string()),
    );
    let previous_format = params.insert(
        LOCAL_DUCKDB_FORMAT_PARAM.to_string(),
        AbiValue::String("parquet".to_string()),
    );
    assert!(previous_path.is_none());
    assert!(previous_format.is_none());
    params
}

#[cfg(feature = "duckdb-adapter")]
fn duckdb_temp_file_count(root: &std::path::Path) -> usize {
    std::fs::read_dir(root)
        .expect("DuckDB test root should be readable")
        .filter_map(Result::ok)
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with(".seaglass-duckdb-sink-")
        })
        .count()
}

#[cfg(feature = "duckdb-adapter")]
#[test]
fn local_duckdb_provider_denies_source_capability_and_extension_policy() {
    let provider = LocalDuckDbIoProvider::new(
        local_file_test_root("duckdb-negative-policy"),
        abi_limits(),
        local_file_capabilities(),
    );
    let mut source_params = local_duckdb_params("data.duckdb");
    let previous_source_query = source_params.insert(
        LOCAL_DUCKDB_QUERY_PARAM.to_string(),
        AbiValue::String("INSTALL httpfs".to_string()),
    );
    assert!(previous_source_query.is_none());
    let denied_extension_query = provider.source(&SourceRequest {
        provider: LOCAL_DUCKDB_PROVIDER_NAME.to_string(),
        endpoint: LOCAL_DUCKDB_SOURCE_ENDPOINT.to_string(),
        params: source_params,
        limits: abi_limits(),
        allowed_capabilities: vec![
            ProviderCapability::SourceRead,
            ProviderCapability::FilesystemRead,
        ],
    });
    assert!(denied_extension_query.is_err());

    let mut table_params = local_duckdb_params("data.duckdb");
    let previous_table = table_params.insert(
        LOCAL_DUCKDB_TABLE_PARAM.to_string(),
        AbiValue::String("people".to_string()),
    );
    assert!(previous_table.is_none());
    let denied_source_capability = provider.source(&SourceRequest {
        provider: LOCAL_DUCKDB_PROVIDER_NAME.to_string(),
        endpoint: LOCAL_DUCKDB_SOURCE_ENDPOINT.to_string(),
        params: table_params,
        limits: abi_limits(),
        allowed_capabilities: vec![ProviderCapability::SourceRead],
    });
    assert!(denied_source_capability.is_err());
}

#[cfg(feature = "duckdb-adapter")]
#[test]
fn local_duckdb_provider_denies_sink_payload_and_capability_policy() {
    const PAYLOAD_FILL_BYTE: u8 = 7;
    let provider = LocalDuckDbIoProvider::new(
        local_file_test_root("duckdb-negative-sink-policy"),
        abi_limits(),
        local_file_capabilities(),
    );
    let byte_count = abi_limits()
        .max_payload_bytes
        .checked_add(1)
        .expect("fixture payload bound must permit one excess byte");
    let payload_length_bytes =
        usize::try_from(byte_count).expect("fixture payload must fit in memory");
    let oversized_payload = DataPlanePayload {
        format: DataPlaneFormat::Parquet,
        bytes: Some(vec![PAYLOAD_FILL_BYTE; payload_length_bytes]),
        artifact_ref: None,
        byte_count,
        row_count: Some(1),
        schema_hash: "schema".to_string(),
        data_hash: "data".to_string(),
    };
    let oversized_sink = provider.sink(&SinkRequest {
        provider: LOCAL_DUCKDB_PROVIDER_NAME.to_string(),
        endpoint: LOCAL_DUCKDB_SINK_ENDPOINT.to_string(),
        params: local_duckdb_sink_params!("target.duckdb", "people", "overwrite"),
        input: oversized_payload,
        limits: abi_limits(),
        allowed_capabilities: vec![
            ProviderCapability::SinkWrite,
            ProviderCapability::FilesystemWrite,
        ],
    });
    assert!(oversized_sink.is_err());

    let unsupported_format = DataPlanePayload {
        format: DataPlaneFormat::ArrowIpc,
        bytes: Some(Vec::new()),
        artifact_ref: None,
        byte_count: 0,
        row_count: Some(0),
        schema_hash: "schema".to_string(),
        data_hash: "data".to_string(),
    };
    let denied_sink_capability = provider.sink(&SinkRequest {
        provider: LOCAL_DUCKDB_PROVIDER_NAME.to_string(),
        endpoint: LOCAL_DUCKDB_SINK_ENDPOINT.to_string(),
        params: local_duckdb_sink_params!("target.duckdb", "people", "overwrite"),
        input: unsupported_format,
        limits: abi_limits(),
        allowed_capabilities: vec![ProviderCapability::SinkWrite],
    });
    assert!(denied_sink_capability.is_err());
}
