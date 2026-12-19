#[test]
fn postgres_provider_writes_bounded_upsert_and_redacts_conflict_receipt() -> Result<(), String> {
    let provider = postgres_provider();
    let sink = provider
        .sink(&SinkRequest {
            provider: POSTGRES_PROVIDER_NAME.to_string(),
            endpoint: POSTGRES_SINK_ENDPOINT.to_string(),
            params: postgres_upsert_params(),
            input: postgres_row_payload(),
            limits: postgres_abi_limits(),
            allowed_capabilities: postgres_capabilities(ProviderCapability::SinkWrite),
        })
        .map_err(|error| error.to_string())?;
    let writes = provider.client.writes.lock().expect("write lock");
    assert_eq!(writes.len(), 1);
    assert!(writes[0].contains("upsert"));
    assert!(writes[0].contains("people:id"));
    assert_eq!(sink.receipt.mode, ExecutionMode::SinkWrite);
    let receipt = serde_json::to_string(&sink.receipt).map_err(|error| error.to_string())?;
    assert!(receipt.contains("conflict_action=update_columns"));
    assert!(!receipt.contains("people:id"));
    assert!(!receipt.contains("email,active"));
    assert!(!receipt.contains("pg-upsert-idem-fixture"));
    assert!(!receipt.contains("cred://postgres/analytics"));
    Ok(())
}

#[test]
fn postgres_provider_rejects_upsert_conflict_policy_violations_before_effects() {
    let provider = postgres_provider();
    let mut denied_target = postgres_upsert_params();
    denied_target.insert(
        POSTGRES_CONFLICT_TARGET_PARAM.to_string(),
        AbiValue::String("people:email".to_string()),
    );
    assert!(
        provider
            .sink(&SinkRequest {
                provider: POSTGRES_PROVIDER_NAME.to_string(),
                endpoint: POSTGRES_SINK_ENDPOINT.to_string(),
                params: denied_target,
                input: postgres_row_payload(),
                limits: postgres_abi_limits(),
                allowed_capabilities: postgres_capabilities(ProviderCapability::SinkWrite),
            })
            .is_err()
    );

    let mut denied_update_key = postgres_upsert_params();
    denied_update_key.insert(
        POSTGRES_UPDATE_COLUMNS_PARAM.to_string(),
        AbiValue::String("id,email".to_string()),
    );
    assert!(
        provider
            .sink(&SinkRequest {
                provider: POSTGRES_PROVIDER_NAME.to_string(),
                endpoint: POSTGRES_SINK_ENDPOINT.to_string(),
                params: denied_update_key,
                input: postgres_row_payload(),
                limits: postgres_abi_limits(),
                allowed_capabilities: postgres_capabilities(ProviderCapability::SinkWrite),
            })
            .is_err()
    );

    let mut missing_key = postgres_upsert_params();
    missing_key.insert(
        POSTGRES_KEY_COLUMNS_PARAM.to_string(),
        AbiValue::String("missing_id".to_string()),
    );
    assert!(
        provider
            .sink(&SinkRequest {
                provider: POSTGRES_PROVIDER_NAME.to_string(),
                endpoint: POSTGRES_SINK_ENDPOINT.to_string(),
                params: missing_key,
                input: postgres_row_payload(),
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

#[cfg(feature = "postgres-rust-adapter")]
#[test]
fn postgres_insert_statement_uses_bounded_on_conflict_sql() -> Result<(), String> {
    let rows = materialize_postgres_rows(&postgres_row_payload(), postgres_abi_limits())
        .map_err(|error| error.to_string())?;
    let params = postgres_upsert_params();
    let provider = postgres_provider();
    let write = provider
        .approved_write_shape(&params)
        .map_err(|error| error.to_string())?;
    validate_postgres_conflict_shape(&write, &rows).map_err(|error| error.to_string())?;
    let sql = postgres_insert_statement("\"public\".\"people\"", &rows.schema, &write)
        .map_err(|error| error.to_string())?;
    assert!(sql.contains("ON CONFLICT (\"id\") DO UPDATE SET"));
    assert!(sql.contains("\"email\" = EXCLUDED.\"email\""));
    assert!(sql.contains("VALUES ($1::bigint, $2::text, $3::boolean)"));
    Ok(())
}

#[test]
fn postgres_provider_rejects_sink_transaction_and_conflict_policy_violations() {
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
        AbiValue::String(POSTGRES_CONFLICT_ERROR.to_string()),
    );
    params.insert(
        POSTGRES_TRANSACTION_MODE_PARAM.to_string(),
        AbiValue::String(POSTGRES_TRANSACTION_SINGLE.to_string()),
    );
    assert!(
        provider
            .sink(&SinkRequest {
                provider: POSTGRES_PROVIDER_NAME.to_string(),
                endpoint: POSTGRES_SINK_ENDPOINT.to_string(),
                params: params.clone(),
                input: postgres_row_payload(),
                limits: postgres_abi_limits(),
                allowed_capabilities: postgres_capabilities(ProviderCapability::SinkWrite),
            })
            .is_err()
    );

    params.insert(
        POSTGRES_CONFLICT_POLICY_PARAM.to_string(),
        AbiValue::String(POSTGRES_CONFLICT_REPLACE.to_string()),
    );
    assert!(
        provider
            .sink(&SinkRequest {
                provider: POSTGRES_PROVIDER_NAME.to_string(),
                endpoint: POSTGRES_SINK_ENDPOINT.to_string(),
                params,
                input: postgres_row_payload(),
                limits: abi_limits(),
                allowed_capabilities: vec![
                    ProviderCapability::SinkWrite,
                    ProviderCapability::Network,
                    ProviderCapability::CredentialRef,
                ],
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
