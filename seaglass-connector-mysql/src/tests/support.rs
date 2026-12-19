const TEST_ENDPOINT: &str = "mysql://warehouse.internal:3306";
const TEST_DATABASE: &str = "analytics";
const TEST_TABLE: &str = "people";
const TEST_CREDENTIAL_REF: &str = "cred://mysql/analytics";
const TEST_MAX_ROWS: u64 = 16;
const TEST_MAX_PAYLOAD_BYTES: u64 = 1_048_576;
const TEST_SECRET: &str = "hunter2-host-owned-material";

fn default_limits() -> AbiLimits {
    AbiLimits {
        max_name_bytes: 64,
        max_parameters: 16,
        max_plan_depth: 4,
        max_plan_steps: 8,
        max_payload_bytes: TEST_MAX_PAYLOAD_BYTES,
        max_rows: TEST_MAX_ROWS,
        max_endpoint_bytes: 64,
    }
}

fn row_limits(max_rows: u64) -> AbiLimits {
    AbiLimits {
        max_rows,
        ..default_limits()
    }
}

fn all_capabilities() -> Vec<ProviderCapability> {
    vec![
        ProviderCapability::SourceRead,
        ProviderCapability::SinkWrite,
        ProviderCapability::Network,
        ProviderCapability::CredentialRef,
        ProviderCapability::TransactionalWrite,
    ]
}

fn test_policy() -> MysqlConnectorPolicy {
    MysqlConnectorPolicy {
        allowed_endpoints: vec![TEST_ENDPOINT.to_string()],
        allowed_databases: vec![TEST_DATABASE.to_string()],
        allowed_tables: vec![TEST_TABLE.to_string(), "events".to_string()],
        allowed_query_hashes: vec![hash_redacted(APPROVED_QUERY)],
        allowed_credential_refs: vec![TEST_CREDENTIAL_REF.to_string()],
        allowed_tls_modes: vec![MYSQL_TLS_REQUIRE.to_string()],
        allowed_write_modes: vec![
            MYSQL_WRITE_CREATE_NEW.to_string(),
            MYSQL_WRITE_REPLACE.to_string(),
            MYSQL_WRITE_APPEND.to_string(),
        ],
    }
}

const APPROVED_QUERY: &str = "SELECT id, name FROM people WHERE id > 1 ORDER BY id DESC";

/// Fake seam: canned table facts and result, plus a record of every call.
#[derive(Debug, Default)]
struct FakeMysqlClient {
    tables: Vec<MysqlTableFacts>,
    result: Option<MysqlResultSet>,
    calls: std::cell::RefCell<Vec<String>>,
    reads: std::cell::RefCell<Vec<MysqlReadStatement>>,
    writes: std::cell::RefCell<Vec<MysqlWritePlan>>,
}

impl MysqlClient for FakeMysqlClient {
    fn describe_table(
        &self,
        target: &MysqlRequestTarget<'_>,
        table: &str,
    ) -> RegistryResult<Option<MysqlTableFacts>> {
        self.calls.borrow_mut().push(format!("describe:{}:{table}", target.database));
        Ok(self.tables.iter().find(|facts| facts.name == table).cloned())
    }

    fn read(
        &self,
        target: &MysqlRequestTarget<'_>,
        statement: &MysqlReadStatement,
    ) -> RegistryResult<MysqlResultSet> {
        self.calls.borrow_mut().push(format!("read:{}", target.database));
        self.reads.borrow_mut().push(statement.clone());
        self.result
            .clone()
            .ok_or_else(|| local_endpoint_failed("fake mysql", "no canned result"))
    }

    fn write(&self, target: &MysqlRequestTarget<'_>, plan: MysqlWritePlan) -> RegistryResult<u64> {
        self.calls.borrow_mut().push(format!("write:{}", target.database));
        let rows = u64::try_from(plan.rows.len()).map_err(|error| local_endpoint_failed("fake mysql", error))?;
        self.writes.borrow_mut().push(plan);
        Ok(rows)
    }
}

fn provider(client: FakeMysqlClient) -> MysqlIoProvider<FakeMysqlClient> {
    MysqlIoProvider::new(client, test_policy(), default_limits(), all_capabilities())
}

fn table_facts(name: &str, engine: &str, columns: &[&str]) -> MysqlTableFacts {
    MysqlTableFacts {
        name: name.to_string(),
        engine: engine.to_string(),
        columns: columns.iter().map(ToString::to_string).collect(),
        primary_key: columns.first().map(ToString::to_string).into_iter().collect(),
    }
}

fn column(name: &str, column_type: MysqlColumnType) -> MysqlColumnMeta {
    MysqlColumnMeta {
        name: name.to_string(),
        column_type,
        is_unsigned: false,
        is_binary: false,
    }
}

fn text(value: &str) -> MysqlCell {
    MysqlCell::Bytes(value.as_bytes().to_vec())
}

fn calendar(year: u16, month: u8, day: u8) -> MysqlCalendarValue {
    MysqlCalendarValue {
        year,
        month,
        day,
        hour: 0,
        minute: 0,
        second: 0,
        micros: 0,
    }
}

fn param(value: &str) -> AbiValue {
    AbiValue::String(value.to_string())
}

fn param_list(values: &[&str]) -> AbiValue {
    AbiValue::Array(values.iter().map(|value| param(value)).collect())
}

fn target_params(entries: &[(&str, AbiValue)]) -> std::collections::BTreeMap<String, AbiValue> {
    [
        (MYSQL_ENDPOINT_PARAM, param(TEST_ENDPOINT)),
        (MYSQL_DATABASE_PARAM, param(TEST_DATABASE)),
        (MYSQL_CREDENTIAL_REF_PARAM, param(TEST_CREDENTIAL_REF)),
        (MYSQL_TLS_MODE_PARAM, param(MYSQL_TLS_REQUIRE)),
        (MYSQL_FORMAT_PARAM, param("parquet")),
    ]
    .into_iter()
    .chain(entries.iter().map(|(name, value)| (*name, value.clone())))
    .map(|(name, value)| (name.to_string(), value))
    .collect()
}

fn source_request(params: std::collections::BTreeMap<String, AbiValue>) -> SourceRequest {
    SourceRequest {
        provider: MYSQL_PROVIDER_NAME.to_string(),
        endpoint: MYSQL_SOURCE_ENDPOINT.to_string(),
        params,
        limits: default_limits(),
        allowed_capabilities: vec![
            ProviderCapability::SourceRead,
            ProviderCapability::Network,
            ProviderCapability::CredentialRef,
        ],
    }
}

fn table_request(table: &str) -> SourceRequest {
    source_request(target_params(&[(MYSQL_TABLE_PARAM, param(table))]))
}

fn sink_request(write_mode: &str, input: DataPlanePayload) -> SinkRequest {
    SinkRequest {
        provider: MYSQL_PROVIDER_NAME.to_string(),
        endpoint: MYSQL_SINK_ENDPOINT.to_string(),
        params: target_params(&[
            (MYSQL_TABLE_PARAM, param(TEST_TABLE)),
            (MYSQL_WRITE_MODE_PARAM, param(write_mode)),
        ]),
        input,
        limits: default_limits(),
        allowed_capabilities: vec![
            ProviderCapability::SinkWrite,
            ProviderCapability::Network,
            ProviderCapability::CredentialRef,
            ProviderCapability::TransactionalWrite,
        ],
    }
}

fn decode_payload(payload: &DataPlanePayload) -> polars::prelude::DataFrame {
    read_mysql_parquet(payload.bytes.as_deref().expect("inline payload bytes"))
        .expect("decode MySQL source parquet")
}

fn frame_payload(frame: &mut polars::prelude::DataFrame) -> DataPlanePayload {
    let mut bytes = Vec::new();
    polars_io::prelude::ParquetWriter::new(&mut bytes)
        .with_compression(polars_io::prelude::ParquetCompression::Snappy)
        .finish(frame)
        .expect("encode test parquet payload");
    let rows = u64::try_from(frame.height()).expect("test frame height");
    local_payload(
        DataPlaneFormat::Parquet,
        bytes,
        "test-input.parquet",
        "test-schema-hash".to_string(),
        Some(rows),
    )
}

fn denied_reason(result: RegistryResult<impl std::fmt::Debug>) -> String {
    match result {
        Err(TransformRegistryError::LocalEndpointDenied { reason, .. }) => reason,
        other => panic!("expected a local endpoint denial, got {other:?}"),
    }
}

fn failed_reason(result: RegistryResult<impl std::fmt::Debug>) -> String {
    match result {
        Err(TransformRegistryError::LocalEndpointFailed { reason, .. }) => reason,
        other => panic!("expected a local endpoint failure, got {other:?}"),
    }
}
