#[test]
fn postgres_provider_rejects_missing_idempotency_and_unsupported_format_before_client_effects() {
    let provider = postgres_provider();
    let mut params = postgres_params();
    params.insert(
        POSTGRES_TABLE_PARAM.to_string(),
        AbiValue::String("people".to_string()),
    );
    params.insert(
        POSTGRES_WRITE_MODE_PARAM.to_string(),
        AbiValue::String(POSTGRES_WRITE_APPEND.to_string()),
    );
    params.insert(
        POSTGRES_CONFLICT_POLICY_PARAM.to_string(),
        AbiValue::String(POSTGRES_CONFLICT_ERROR.to_string()),
    );
    params.insert(
        POSTGRES_TRANSACTION_MODE_PARAM.to_string(),
        AbiValue::String(POSTGRES_TRANSACTION_SINGLE.to_string()),
    );
    let missing_idempotency = provider.sink(&SinkRequest {
        provider: POSTGRES_PROVIDER_NAME.to_string(),
        endpoint: POSTGRES_SINK_ENDPOINT.to_string(),
        params: params.clone(),
        input: postgres_row_payload(),
        limits: postgres_abi_limits(),
        allowed_capabilities: postgres_capabilities(ProviderCapability::SinkWrite),
    });
    assert!(missing_idempotency.is_err());

    params.insert(
        POSTGRES_IDEMPOTENCY_KEY_PARAM.to_string(),
        AbiValue::String("pg-format-idem".to_string()),
    );
    params.insert(
        POSTGRES_FORMAT_PARAM.to_string(),
        AbiValue::String("json".to_string()),
    );
    let unsupported_format = provider.sink(&SinkRequest {
        provider: POSTGRES_PROVIDER_NAME.to_string(),
        endpoint: POSTGRES_SINK_ENDPOINT.to_string(),
        params,
        input: postgres_row_payload(),
        limits: postgres_abi_limits(),
        allowed_capabilities: postgres_capabilities(ProviderCapability::SinkWrite),
    });
    assert!(unsupported_format.is_err());
    assert!(
        provider
            .client
            .writes
            .lock()
            .expect("write lock")
            .is_empty()
    );
}

#[test]
fn postgres_provider_reports_client_transaction_failure_without_success_receipt() {
    #[derive(Debug, Clone, Default)]
    struct UnavailableAdapter;
    impl PostgresClient for UnavailableAdapter {
        fn read(
            &self,
            _target: &PostgresRequestTarget<'_>,
            _query: &PostgresReadShape<'_>,
            _incremental: &PostgresIncrementalShape<'_>,
            _format: DataPlaneFormat,
        ) -> RegistryResult<PostgresMaterial> {
            unreachable!("sink-only transaction failure test")
        }
        fn discover_schema(
            &self,
            _target: &PostgresRequestTarget<'_>,
            _table: &str,
        ) -> RegistryResult<PostgresSchemaDiscovery> {
            unreachable!("sink-only transaction failure test")
        }
        fn write(
            &self,
            _target: &PostgresRequestTarget<'_>,
            _write: &PostgresWriteShape<'_>,
            _rows: &PostgresMaterializedRows,
        ) -> RegistryResult<PostgresMaterial> {
            Err(local_endpoint_failed(
                "postgres sink",
                "transaction rollback failed before commit",
            ))
        }
    }
    let provider = PostgresIoProvider::new(
        UnavailableAdapter,
        postgres_policy(),
        postgres_abi_limits(),
        vec![
            ProviderCapability::SinkWrite,
            ProviderCapability::Network,
            ProviderCapability::CredentialRef,
            ProviderCapability::TransactionalWrite,
        ],
    );

    let result = provider.sink(&SinkRequest {
        provider: POSTGRES_PROVIDER_NAME.to_string(),
        endpoint: POSTGRES_SINK_ENDPOINT.to_string(),
        params: postgres_upsert_params(),
        input: postgres_row_payload(),
        limits: postgres_abi_limits(),
        allowed_capabilities: postgres_capabilities(ProviderCapability::SinkWrite),
    });

    let error = result.expect_err("transaction failure must propagate without a receipt");
    assert!(matches!(
        &error,
        TransformRegistryError::LocalEndpointFailed { .. }
    ));
    assert!(error.to_string().contains("rollback failed"));
}

#[test]
fn postgres_provider_rejects_policy_violations_before_client_effects() {
    let provider = postgres_provider();
    let mut table_params = postgres_params();
    table_params.insert(
        POSTGRES_TABLE_PARAM.to_string(),
        AbiValue::String("people".to_string()),
    );
    assert!(
        provider
            .source(&postgres_source_request(
                table_params.clone(),
                vec![ProviderCapability::SourceRead, ProviderCapability::Network,],
            ))
            .is_err()
    );

    let mut denied_schema = table_params.clone();
    denied_schema.insert(
        POSTGRES_SCHEMA_PARAM.to_string(),
        AbiValue::String("private".to_string()),
    );
    assert!(
        provider
            .source(&postgres_source_request(
                denied_schema,
                postgres_capabilities(ProviderCapability::SourceRead),
            ))
            .is_err()
    );

    let mut mutation = postgres_params();
    mutation.insert(
        POSTGRES_QUERY_PARAM.to_string(),
        AbiValue::String("SELECT * FROM people; DROP TABLE people".to_string()),
    );
    assert!(
        provider
            .source(&postgres_source_request(
                mutation,
                postgres_capabilities(ProviderCapability::SourceRead),
            ))
            .is_err()
    );

    let mut raw_secret = table_params;
    raw_secret.insert(
        "connection_string".to_string(),
        AbiValue::String("[REDACTED]".to_string()),
    );
    assert!(
        provider
            .source(&postgres_source_request(
                raw_secret,
                postgres_capabilities(ProviderCapability::SourceRead),
            ))
            .is_err()
    );
    assert!(provider.client.reads.lock().expect("read lock").is_empty());
}
