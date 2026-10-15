#[test]
fn postgres_row_codec_rejects_schema_drift_before_client_effects() {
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
    params.insert(
        POSTGRES_IDEMPOTENCY_KEY_PARAM.to_string(),
        AbiValue::String("pg-schema-drift-idem".to_string()),
    );
    let mut payload = postgres_row_payload();
    payload.schema_hash = "stale-schema-hash".to_string();
    assert!(
        provider
            .sink(&SinkRequest {
                provider: POSTGRES_PROVIDER_NAME.to_string(),
                endpoint: POSTGRES_SINK_ENDPOINT.to_string(),
                params,
                input: payload,
                limits: postgres_abi_limits(),
                allowed_capabilities: postgres_capabilities(ProviderCapability::SinkWrite),
            })
            .is_err()
    );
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
fn postgres_row_codec_rejects_nullability_and_unsupported_types() {
    let mut row = std::collections::BTreeMap::new();
    row.insert("id".to_string(), AbiValue::Null);
    row.insert("email".to_string(), AbiValue::Null);
    row.insert("active".to_string(), AbiValue::Bool(true));
    assert!(materialize_postgres_row(&postgres_row_schema(), row).is_err());

    let unsupported = TableSchema {
        fields: vec![FieldSchema {
            name: "blob".to_string(),
            data_type: AbiDataType::Binary,
            nullable: false,
        }],
    };
    assert!(validate_postgres_row_schema(&unsupported).is_err());
}

#[test]
fn postgres_provider_writes_with_explicit_transaction_policy() -> Result<(), String> {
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
    params.insert(
        POSTGRES_IDEMPOTENCY_KEY_PARAM.to_string(),
        AbiValue::String("pg-idem-fixture".to_string()),
    );
    let sink = provider
        .sink(&SinkRequest {
            provider: POSTGRES_PROVIDER_NAME.to_string(),
            endpoint: POSTGRES_SINK_ENDPOINT.to_string(),
            params,
            input: postgres_row_payload(),
            limits: postgres_abi_limits(),
            allowed_capabilities: postgres_capabilities(ProviderCapability::SinkWrite),
        })
        .map_err(|error| error.to_string())?;
    assert_eq!(sink.receipt.mode, ExecutionMode::SinkWrite);
    assert!(sink.receipt.transaction_ref.is_some());
    assert!(sink.receipt.idempotency_key.is_some());
    let receipt = serde_json::to_string(&sink.receipt).map_err(|error| error.to_string())?;
    assert!(!receipt.contains("cred://postgres/analytics"));
    assert!(!receipt.contains("pg-idem-fixture"));
    assert!(!receipt.contains("tx-commit-fixture"));
    Ok(())
}

#[test]
fn postgres_provider_overwrites_with_replace_transaction_policy() -> Result<(), String> {
    let provider = postgres_provider();
    let mut params = postgres_params();
    params.insert(
        POSTGRES_TABLE_PARAM.to_string(),
        AbiValue::String("people".to_string()),
    );
    params.insert(
        POSTGRES_WRITE_MODE_PARAM.to_string(),
        AbiValue::String(POSTGRES_WRITE_OVERWRITE.to_string()),
    );
    params.insert(
        POSTGRES_CONFLICT_POLICY_PARAM.to_string(),
        AbiValue::String(POSTGRES_CONFLICT_REPLACE.to_string()),
    );
    params.insert(
        POSTGRES_TRANSACTION_MODE_PARAM.to_string(),
        AbiValue::String(POSTGRES_TRANSACTION_SINGLE.to_string()),
    );
    params.insert(
        POSTGRES_IDEMPOTENCY_KEY_PARAM.to_string(),
        AbiValue::String("pg-overwrite-idem-fixture".to_string()),
    );

    let sink = provider
        .sink(&SinkRequest {
            provider: POSTGRES_PROVIDER_NAME.to_string(),
            endpoint: POSTGRES_SINK_ENDPOINT.to_string(),
            params,
            input: postgres_row_payload(),
            limits: postgres_abi_limits(),
            allowed_capabilities: postgres_capabilities(ProviderCapability::SinkWrite),
        })
        .map_err(|error| error.to_string())?;

    let writes = provider
        .client
        .writes
        .lock()
        .map_err(|error| error.to_string())?;
    assert_eq!(writes.len(), 1);
    assert!(writes[0].contains(POSTGRES_WRITE_OVERWRITE));
    assert!(writes[0].contains(POSTGRES_CONFLICT_REPLACE));
    let receipt = serde_json::to_string(&sink.receipt).map_err(|error| error.to_string())?;
    assert!(receipt.contains("write_mode=overwrite"));
    assert!(!receipt.contains("pg-overwrite-idem-fixture"));
    Ok(())
}
