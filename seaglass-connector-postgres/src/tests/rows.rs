fn postgres_row_schema() -> TableSchema {
    TableSchema {
        fields: vec![
            FieldSchema {
                name: "id".to_string(),
                data_type: AbiDataType::Int64,
                nullable: false,
            },
            FieldSchema {
                name: "email".to_string(),
                data_type: AbiDataType::Utf8,
                nullable: true,
            },
            FieldSchema {
                name: "active".to_string(),
                data_type: AbiDataType::Boolean,
                nullable: false,
            },
        ],
    }
}

fn postgres_row_payload() -> DataPlanePayload {
    let schema = postgres_row_schema();
    let mut first = std::collections::BTreeMap::new();
    first.insert("id".to_string(), AbiValue::I64(1));
    first.insert(
        "email".to_string(),
        AbiValue::String("person@example.invalid".to_string()),
    );
    first.insert("active".to_string(), AbiValue::Bool(true));
    let mut second = std::collections::BTreeMap::new();
    second.insert("id".to_string(), AbiValue::I64(2));
    second.insert("email".to_string(), AbiValue::Null);
    second.insert("active".to_string(), AbiValue::Bool(false));
    let envelope = serde_json::json!({
        "schema": schema,
        "rows": [first, second],
    });
    let bytes = serde_json::to_vec(&envelope).expect("postgres row envelope serializes");
    let payload = local_payload(
        DataPlaneFormat::ArrowIpc,
        bytes,
        "local://postgres-row-codec-fixture",
        postgres_schema_hash(&postgres_row_schema()).expect("schema hash"),
        Some(2),
    );
    assert_eq!(payload.row_count, Some(2));
    assert!(payload.byte_count > 0);
    payload
}

fn postgres_provider() -> PostgresIoProvider<FakePostgresClient> {
    PostgresIoProvider::new(
        FakePostgresClient::default(),
        postgres_policy(),
        postgres_abi_limits(),
        vec![
            ProviderCapability::SourceRead,
            ProviderCapability::SinkWrite,
            ProviderCapability::Network,
            ProviderCapability::CredentialRef,
            ProviderCapability::TransactionalWrite,
        ],
    )
}
