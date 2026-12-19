/// Host-approved connection target named by one request; no credential material.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MysqlRequestTarget<'a> {
    pub endpoint: &'a str,
    pub database: &'a str,
    pub credential_ref: &'a str,
    pub tls_mode: &'a str,
}

/// MySQL wire column types the provider distinguishes when mapping results.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MysqlColumnType {
    TinyInt,
    SmallInt,
    MediumInt,
    Int,
    BigInt,
    Year,
    Float,
    Double,
    Decimal,
    /// CHAR, VARCHAR, TEXT, BLOB, ENUM, and SET families; the character set decides text vs bytes.
    String,
    Json,
    Date,
    DateTime,
    Timestamp,
    Time,
    Bit,
    Null,
    /// Geometry, vector, and other wire types without a Seaglass mapping.
    Unsupported,
}

/// One result column as reported by the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MysqlColumnMeta {
    pub name: String,
    pub column_type: MysqlColumnType,
    pub is_unsigned: bool,
    /// Character set 63 (`binary`): BINARY, VARBINARY, and BLOB columns.
    pub is_binary: bool,
}

/// Calendar value as sent by the binary protocol; zero dates keep their zero fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MysqlCalendarValue {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub micros: u32,
}

/// One result cell decoded from the binary protocol without coercion.
#[derive(Debug, Clone, PartialEq)]
pub enum MysqlCell {
    Null,
    Int(i64),
    UInt(u64),
    Float(f64),
    Bytes(Vec<u8>),
    Calendar(MysqlCalendarValue),
    /// TIME values (`-838:59:59` to `838:59:59`); never mapped implicitly.
    Time,
}

/// Bounded result of one read statement.
#[derive(Debug, Clone, PartialEq)]
pub struct MysqlResultSet {
    pub columns: Vec<MysqlColumnMeta>,
    pub rows: Vec<Vec<MysqlCell>>,
}

/// Read statement handed to the client seam with its row and byte budget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MysqlReadStatement {
    pub sql: String,
    pub max_rows: u64,
    pub max_bytes: u64,
}

/// Existing-table facts read from `information_schema` before any write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MysqlTableFacts {
    /// Stored table name (case as created).
    pub name: String,
    /// Storage engine, for example `InnoDB` or `MyISAM`.
    pub engine: String,
    /// Column names in ordinal order.
    pub columns: Vec<String>,
    /// Primary-key columns in key order; empty when the table has none.
    pub primary_key: Vec<String>,
}

/// One bound sink value; integers, floats, and text bind without SQL interpolation.
#[derive(Debug, Clone, PartialEq)]
pub enum MysqlBindValue {
    Null,
    Int(i64),
    UInt(u64),
    Double(f64),
    Bytes(Vec<u8>),
    Calendar(MysqlCalendarValue),
}

/// How the client seam must publish the rows of one sink write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MysqlPublish {
    /// Insert into the existing table inside one transaction.
    Append,
    /// Create the staging table, fill it in one transaction, then `RENAME TABLE` it into place.
    RenameStaging,
    /// As `RenameStaging`, but swap out the existing table and drop it afterwards.
    SwapStaging,
}

/// Fully planned sink write; every SQL string is built and quoted by the provider.
#[derive(Debug, Clone, PartialEq)]
pub struct MysqlWritePlan {
    pub publish: MysqlPublish,
    /// `CREATE TABLE` for the staging table; absent for appends.
    pub create_staging_sql: Option<String>,
    /// Parameterized `INSERT` executed once per row inside the data transaction.
    pub insert_sql: String,
    /// `RENAME TABLE` that publishes staged rows; absent for appends.
    pub publish_sql: Option<String>,
    /// `DROP TABLE` for the swapped-out table after a replace.
    pub drop_retired_sql: Option<String>,
    /// `DROP TABLE` run when a staged write fails before publishing.
    pub drop_staging_sql: Option<String>,
    pub rows: Vec<Vec<MysqlBindValue>>,
}

/// Testable MySQL client seam. Production shells own the network connection and
/// resolved credential material behind this trait; every policy check runs first.
pub trait MysqlClient {
    /// Return facts for an existing table, or `None` when it does not exist.
    fn describe_table(
        &self,
        target: &MysqlRequestTarget<'_>,
        table: &str,
    ) -> RegistryResult<Option<MysqlTableFacts>>;

    /// Run one read-only statement and return at most `max_rows + 1` rows.
    fn read(
        &self,
        target: &MysqlRequestTarget<'_>,
        statement: &MysqlReadStatement,
    ) -> RegistryResult<MysqlResultSet>;

    /// Execute a planned write and return the number of rows committed.
    fn write(&self, target: &MysqlRequestTarget<'_>, plan: MysqlWritePlan) -> RegistryResult<u64>;
}
