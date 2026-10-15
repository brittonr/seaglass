/// Material returned by the host-configured Postgres client seam.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostgresMaterial {
    pub bytes: Vec<u8>,
    pub row_count: Option<u64>,
    pub schema_hash: String,
    pub transaction_ref: Option<String>,
    pub bookmark_ref: Option<String>,
    pub cursor_ref: Option<String>,
}

/// Bounded schema-discovery response returned by the Postgres client seam.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct PostgresSchemaDiscovery {
    pub schema: TableSchema,
    pub schema_hash: String,
    pub table_identity_hash: String,
}

/// A row-codec materialization result that has been validated before DB writes.
#[derive(Debug, Clone, PartialEq)]
pub struct PostgresMaterializedRows {
    pub schema: TableSchema,
    pub rows: Vec<PostgresMaterializedRow>,
    pub row_count: u64,
    pub schema_hash: String,
    pub data_hash: String,
}

/// One deterministic Postgres row ordered by `PostgresMaterializedRows::schema`.
#[derive(Debug, Clone, PartialEq)]
pub struct PostgresMaterializedRow {
    pub values: Vec<PostgresRowValue>,
}

/// Bounded scalar vocabulary accepted by the first Postgres sink row codec.
#[derive(Debug, Clone, PartialEq)]
pub enum PostgresRowValue {
    Null,
    Bool(bool),
    I64(i64),
    F64(f64),
    String(String),
}

#[derive(Debug, serde::Deserialize)]
struct PostgresRowEnvelope {
    schema: TableSchema,
    rows: Vec<std::collections::BTreeMap<String, AbiValue>>,
}

/// Testable Postgres client seam. Production shells own network and resolved
/// credential material outside this trait.
pub trait PostgresClient {
    fn read(
        &self,
        target: &PostgresRequestTarget<'_>,
        query: &PostgresReadShape<'_>,
        incremental: &PostgresIncrementalShape<'_>,
        format: DataPlaneFormat,
    ) -> RegistryResult<PostgresMaterial>;

    fn discover_schema(
        &self,
        target: &PostgresRequestTarget<'_>,
        table: &str,
    ) -> RegistryResult<PostgresSchemaDiscovery>;

    fn write(
        &self,
        target: &PostgresRequestTarget<'_>,
        write: &PostgresWriteShape<'_>,
        rows: &PostgresMaterializedRows,
    ) -> RegistryResult<PostgresMaterial>;
}
