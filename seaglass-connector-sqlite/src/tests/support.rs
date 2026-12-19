const TEST_MAX_NAME_BYTES: u32 = 64;
const TEST_MAX_PARAMETERS: u32 = 8;
const TEST_MAX_PLAN_DEPTH: u32 = 4;
const TEST_MAX_PLAN_STEPS: u32 = 8;
const TEST_MAX_PAYLOAD_BYTES: u64 = 1_048_576;
const TEST_MAX_ROWS: u64 = 16;
const TEST_MAX_ENDPOINT_BYTES: u32 = 64;
const TEST_DATABASE: &str = "data.sqlite";

fn default_limits() -> AbiLimits {
    AbiLimits {
        max_name_bytes: TEST_MAX_NAME_BYTES,
        max_parameters: TEST_MAX_PARAMETERS,
        max_plan_depth: TEST_MAX_PLAN_DEPTH,
        max_plan_steps: TEST_MAX_PLAN_STEPS,
        max_payload_bytes: TEST_MAX_PAYLOAD_BYTES,
        max_rows: TEST_MAX_ROWS,
        max_endpoint_bytes: TEST_MAX_ENDPOINT_BYTES,
    }
}

fn row_limits(max_rows: u64) -> AbiLimits {
    AbiLimits {
        max_rows,
        ..default_limits()
    }
}

fn byte_limits(max_payload_bytes: u64) -> AbiLimits {
    AbiLimits {
        max_payload_bytes,
        ..default_limits()
    }
}

fn all_capabilities() -> Vec<ProviderCapability> {
    vec![
        ProviderCapability::SourceRead,
        ProviderCapability::SinkWrite,
        ProviderCapability::FilesystemRead,
        ProviderCapability::FilesystemWrite,
    ]
}

/// Fresh per-test provider root under the process temp directory.
struct TestRoot {
    path: std::path::PathBuf,
}

impl TestRoot {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "seaglass-sqlite-{name}-{}",
            std::process::id()
        ));
        if path.exists() {
            std::fs::remove_dir_all(&path).expect("remove stale SQLite test root");
        }
        std::fs::create_dir_all(&path).expect("create SQLite test root");
        Self { path }
    }

    fn provider(&self) -> LocalSqliteIoProvider {
        LocalSqliteIoProvider::new(self.path.clone(), default_limits(), all_capabilities())
    }

    fn database(&self) -> std::path::PathBuf {
        self.path.join(TEST_DATABASE)
    }

    /// Create the test database by running setup SQL at test time.
    fn seed(&self, sql: &str) {
        let connection = rusqlite::Connection::open(self.database()).expect("open seed database");
        connection.execute_batch(sql).expect("seed SQLite database");
    }

    fn query_strings(&self, sql: &str) -> Vec<String> {
        let connection = rusqlite::Connection::open(self.database()).expect("open check database");
        let mut statement = connection.prepare(sql).expect("prepare check query");
        statement
            .query_map([], |row| row.get::<_, String>(0))
            .expect("run check query")
            .collect::<rusqlite::Result<Vec<_>>>()
            .expect("collect check rows")
    }
}

impl Drop for TestRoot {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_dir_all(&self.path) {
            eprintln!("could not remove SQLite test root: {error}");
        }
    }
}

fn param_string(value: &str) -> AbiValue {
    AbiValue::String(value.to_string())
}

fn param_list(values: &[&str]) -> AbiValue {
    AbiValue::Array(values.iter().map(|value| param_string(value)).collect())
}

fn source_params(entries: &[(&str, AbiValue)]) -> std::collections::BTreeMap<String, AbiValue> {
    [
        (LOCAL_SQLITE_PATH_PARAM, param_string(TEST_DATABASE)),
        (LOCAL_SQLITE_FORMAT_PARAM, param_string("parquet")),
    ]
    .into_iter()
    .chain(entries.iter().map(|(name, value)| (*name, value.clone())))
    .map(|(name, value)| (name.to_string(), value))
    .collect()
}

fn source_request(params: std::collections::BTreeMap<String, AbiValue>) -> SourceRequest {
    SourceRequest {
        provider: LOCAL_SQLITE_PROVIDER_NAME.to_string(),
        endpoint: LOCAL_SQLITE_SOURCE_ENDPOINT.to_string(),
        params,
        limits: default_limits(),
        allowed_capabilities: vec![
            ProviderCapability::SourceRead,
            ProviderCapability::FilesystemRead,
        ],
    }
}

fn table_request(table: &str) -> SourceRequest {
    source_request(source_params(&[(
        LOCAL_SQLITE_TABLE_PARAM,
        param_string(table),
    )]))
}

fn query_request(query: &str) -> SourceRequest {
    source_request(source_params(&[(
        LOCAL_SQLITE_QUERY_PARAM,
        param_string(query),
    )]))
}

fn decode_payload(payload: &DataPlanePayload) -> polars::prelude::DataFrame {
    read_local_sqlite_parquet(payload.bytes.as_deref().expect("inline payload bytes"))
        .expect("decode SQLite source parquet")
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

fn sample_frame() -> polars::prelude::DataFrame {
    polars::prelude::df!(
        "id" => [1_i64, 2, 3],
        "name" => ["ada", "grace", "linus"],
        "score" => [1.5_f64, 2.25, 3.0],
    )
    .expect("build sample frame")
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::ambiguous_params,
        reason = "test call sites read as table then write mode, matching the request parameters"
    )
)]
fn sink_request(table: &str, write_mode: &str, input: DataPlanePayload) -> SinkRequest {
    let mut params = std::collections::BTreeMap::new();
    params.insert(LOCAL_SQLITE_PATH_PARAM.to_string(), param_string(TEST_DATABASE));
    params.insert(LOCAL_SQLITE_FORMAT_PARAM.to_string(), param_string("parquet"));
    params.insert(LOCAL_SQLITE_TABLE_PARAM.to_string(), param_string(table));
    params.insert(LOCAL_SQLITE_WRITE_MODE_PARAM.to_string(), param_string(write_mode));
    SinkRequest {
        provider: LOCAL_SQLITE_PROVIDER_NAME.to_string(),
        endpoint: LOCAL_SQLITE_SINK_ENDPOINT.to_string(),
        params,
        input,
        limits: default_limits(),
        allowed_capabilities: vec![
            ProviderCapability::SinkWrite,
            ProviderCapability::FilesystemWrite,
        ],
    }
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
