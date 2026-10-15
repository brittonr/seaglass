fn postgres_query_hash() -> String {
    hash_redacted("SELECT id FROM people")
}

fn postgres_policy() -> PostgresConnectorPolicy {
    let base = PostgresBasePolicy {
        allowed_endpoints: vec!["postgres://warehouse.internal:5432".to_string()],
        allowed_databases: vec!["analytics".to_string()],
        allowed_schemas: vec!["public".to_string()],
        allowed_tables: vec!["people".to_string()],
        allowed_query_hashes: vec![postgres_query_hash()],
        allowed_credential_refs: vec!["cred://postgres/analytics".to_string()],
        allowed_tls_modes: vec![POSTGRES_TLS_REQUIRE.to_string()],
        allowed_write_modes: vec![
            POSTGRES_WRITE_APPEND.to_string(),
            POSTGRES_WRITE_OVERWRITE.to_string(),
        ],
        allowed_conflict_policies: vec![
            POSTGRES_CONFLICT_ERROR.to_string(),
            POSTGRES_CONFLICT_REPLACE.to_string(),
        ],
        allowed_transaction_modes: vec![POSTGRES_TRANSACTION_SINGLE.to_string()],
    };
    let incremental = PostgresIncrementalPolicy {
        allowed_incremental_modes: vec![
            POSTGRES_INCREMENTAL_FULL.to_string(),
            POSTGRES_INCREMENTAL_CURSOR.to_string(),
            POSTGRES_INCREMENTAL_BOOKMARK.to_string(),
        ],
        allowed_cursor_columns: vec!["id".to_string(), "updated_at".to_string()],
        allowed_cursor_orderings: vec![POSTGRES_CURSOR_ORDER_ASC.to_string()],
        allowed_cursor_policy_versions: vec!["pg-cursor-policy-v1".to_string()],
        allowed_bookmark_hashes: vec![hash_redacted("pg-bookmark:people:2026-05-12T00:00:00Z")],
        max_cursor_page_rows: 100,
        max_cursor_pages: 1,
        max_schema_fields: 8,
    };
    let mut policy = PostgresConnectorPolicy::with_incremental_policy(base, incremental);
    policy
        .allowed_write_modes
        .push(POSTGRES_WRITE_UPSERT.to_string());
    policy
        .allowed_conflict_policies
        .push(POSTGRES_CONFLICT_UPSERT.to_string());
    policy
        .allowed_conflict_targets
        .push("people:id".to_string());
    policy
        .allowed_conflict_actions
        .push(POSTGRES_CONFLICT_ACTION_UPDATE.to_string());
    policy
        .allowed_conflict_actions
        .push(POSTGRES_CONFLICT_ACTION_NOTHING.to_string());
    policy.allowed_key_columns.push("id".to_string());
    policy.allowed_update_columns.push("email".to_string());
    policy.allowed_update_columns.push("active".to_string());
    assert!(
        policy
            .allowed_write_modes
            .contains(&POSTGRES_WRITE_UPSERT.to_string())
    );
    assert!(!policy.allowed_key_columns.is_empty());
    policy
}

fn postgres_abi_limits() -> AbiLimits {
    AbiLimits {
        max_payload_bytes: 1_048_576,
        max_endpoint_bytes: 256,
        max_parameters: 20,
        ..abi_limits()
    }
}

fn postgres_capabilities(mode: ProviderCapability) -> Vec<ProviderCapability> {
    let mut capabilities = vec![
        mode,
        ProviderCapability::Network,
        ProviderCapability::CredentialRef,
    ];
    if mode == ProviderCapability::SinkWrite {
        capabilities.push(ProviderCapability::TransactionalWrite);
    }
    capabilities
}

fn postgres_source_request(
    params: std::collections::BTreeMap<String, AbiValue>,
    allowed_capabilities: Vec<ProviderCapability>,
) -> SourceRequest {
    SourceRequest {
        provider: POSTGRES_PROVIDER_NAME.to_string(),
        endpoint: POSTGRES_SOURCE_ENDPOINT.to_string(),
        params,
        limits: postgres_abi_limits(),
        allowed_capabilities,
    }
}

fn postgres_params() -> std::collections::BTreeMap<String, AbiValue> {
    let mut params = std::collections::BTreeMap::new();
    params.insert(
        POSTGRES_ENDPOINT_PARAM.to_string(),
        AbiValue::String("postgres://warehouse.internal:5432".to_string()),
    );
    params.insert(
        POSTGRES_DATABASE_PARAM.to_string(),
        AbiValue::String("analytics".to_string()),
    );
    params.insert(
        POSTGRES_SCHEMA_PARAM.to_string(),
        AbiValue::String("public".to_string()),
    );
    params.insert(
        POSTGRES_CREDENTIAL_REF_PARAM.to_string(),
        AbiValue::String("cred://postgres/analytics".to_string()),
    );
    params.insert(
        POSTGRES_TLS_MODE_PARAM.to_string(),
        AbiValue::String(POSTGRES_TLS_REQUIRE.to_string()),
    );
    params.insert(
        POSTGRES_FORMAT_PARAM.to_string(),
        AbiValue::String("arrow_ipc".to_string()),
    );
    assert!(params.contains_key(POSTGRES_ENDPOINT_PARAM));
    assert!(params.contains_key(POSTGRES_CREDENTIAL_REF_PARAM));
    params
}

fn postgres_cursor_params(mode: &str) -> std::collections::BTreeMap<String, AbiValue> {
    let mut params = postgres_params();
    params.insert(
        POSTGRES_TABLE_PARAM.to_string(),
        AbiValue::String("people".to_string()),
    );
    params.insert(
        POSTGRES_INCREMENTAL_MODE_PARAM.to_string(),
        AbiValue::String(mode.to_string()),
    );
    params.insert(
        POSTGRES_CURSOR_COLUMN_PARAM.to_string(),
        AbiValue::String("updated_at".to_string()),
    );
    params.insert(
        POSTGRES_CURSOR_ORDER_PARAM.to_string(),
        AbiValue::String(POSTGRES_CURSOR_ORDER_ASC.to_string()),
    );
    params.insert(
        POSTGRES_CURSOR_PAGE_SIZE_PARAM.to_string(),
        AbiValue::I64(50),
    );
    params.insert(
        POSTGRES_CURSOR_MAX_PAGES_PARAM.to_string(),
        AbiValue::I64(1),
    );
    params.insert(
        POSTGRES_CURSOR_POLICY_VERSION_PARAM.to_string(),
        AbiValue::String("pg-cursor-policy-v1".to_string()),
    );
    assert!(params.contains_key(POSTGRES_INCREMENTAL_MODE_PARAM));
    assert!(params.contains_key(POSTGRES_CURSOR_PAGE_SIZE_PARAM));
    params
}

fn postgres_upsert_params() -> std::collections::BTreeMap<String, AbiValue> {
    let mut params = postgres_params();
    params.insert(
        POSTGRES_TABLE_PARAM.to_string(),
        AbiValue::String("people".to_string()),
    );
    params.insert(
        POSTGRES_WRITE_MODE_PARAM.to_string(),
        AbiValue::String(POSTGRES_WRITE_UPSERT.to_string()),
    );
    params.insert(
        POSTGRES_CONFLICT_POLICY_PARAM.to_string(),
        AbiValue::String(POSTGRES_CONFLICT_UPSERT.to_string()),
    );
    params.insert(
        POSTGRES_TRANSACTION_MODE_PARAM.to_string(),
        AbiValue::String(POSTGRES_TRANSACTION_SINGLE.to_string()),
    );
    params.insert(
        POSTGRES_CONFLICT_TARGET_PARAM.to_string(),
        AbiValue::String("people:id".to_string()),
    );
    params.insert(
        POSTGRES_KEY_COLUMNS_PARAM.to_string(),
        AbiValue::String("id".to_string()),
    );
    params.insert(
        POSTGRES_CONFLICT_ACTION_PARAM.to_string(),
        AbiValue::String(POSTGRES_CONFLICT_ACTION_UPDATE.to_string()),
    );
    params.insert(
        POSTGRES_UPDATE_COLUMNS_PARAM.to_string(),
        AbiValue::String("email,active".to_string()),
    );
    params.insert(
        POSTGRES_IDEMPOTENCY_KEY_PARAM.to_string(),
        AbiValue::String("pg-upsert-idem-fixture".to_string()),
    );
    assert!(params.contains_key(POSTGRES_WRITE_MODE_PARAM));
    assert!(params.contains_key(POSTGRES_CONFLICT_TARGET_PARAM));
    params
}
