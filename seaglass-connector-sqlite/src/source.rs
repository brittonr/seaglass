/// Typed, bounded result of a SQLite source read.
#[derive(Debug, Clone)]
struct LocalSqliteSourceTable {
    bytes: Vec<u8>,
    schema: TableSchema,
    row_count: u64,
}

/// Open an approved database for reading only, with ATTACH disabled.
fn open_local_sqlite_read_only(path: &std::path::Path) -> RegistryResult<rusqlite::Connection> {
    let connection = rusqlite::Connection::open_with_flags(
        path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|error| local_endpoint_failed(LOCAL_SQLITE_SOURCE_FUNCTION, error))?;
    disable_local_sqlite_attach(LOCAL_SQLITE_SOURCE_FUNCTION, &connection)?;
    Ok(connection)
}

fn disable_local_sqlite_attach(
    function: &str,
    connection: &rusqlite::Connection,
) -> RegistryResult<()> {
    connection
        .set_limit(rusqlite::limits::Limit::SQLITE_LIMIT_ATTACHED, 0)
        .map(|_previous| ())
        .map_err(|error| local_endpoint_failed(function, error))
}

fn read_local_sqlite_source(plan: &LocalSqliteSourcePlan) -> RegistryResult<LocalSqliteSourceTable> {
    let path = plan.location.existing_file(LOCAL_SQLITE_SOURCE_FUNCTION)?;
    let connection = open_local_sqlite_read_only(&path)?;
    let sql = match &plan.shape {
        SqliteReadShape::Table { table, columns } => {
            local_sqlite_table_sql(&connection, table, columns)?
        }
        SqliteReadShape::Query { sql } => sql.clone(),
    };
    let columns = read_local_sqlite_columns(&connection, &sql, plan)?;
    encode_local_sqlite_columns(&plan.shape.diagnostic_owner(), &columns)
}

/// Prepare once, require a read-only statement, and materialize bounded rows.
fn read_local_sqlite_columns(
    connection: &rusqlite::Connection,
    sql: &str,
    plan: &LocalSqliteSourcePlan,
) -> RegistryResult<Vec<SqliteResultColumn>> {
    debug_assert!(!sql.trim().is_empty());
    let mut statement = connection
        .prepare(sql)
        .map_err(|error| local_endpoint_failed(LOCAL_SQLITE_SOURCE_FUNCTION, error))?;
    if !statement.readonly() {
        return Err(local_endpoint_denied(
            LOCAL_SQLITE_SOURCE_FUNCTION,
            "query must be a read-only SELECT",
        ));
    }
    let mut columns = local_sqlite_result_columns(&statement, &plan.text_columns)?;
    debug_assert_eq!(columns.len(), statement.column_count());
    let mut rows = statement
        .query([])
        .map_err(|error| local_endpoint_failed(LOCAL_SQLITE_SOURCE_FUNCTION, error))?;
    let mut budget = SqliteReadBudget::new(plan.limits);
    // One pass past the row limit lets `admit_row` refuse an oversized result.
    for _ in 0..=plan.limits.max_rows {
        let Some(row) = rows
            .next()
            .map_err(|error| local_endpoint_failed(LOCAL_SQLITE_SOURCE_FUNCTION, error))?
        else {
            break;
        };
        budget.admit_row()?;
        for (index, column) in columns.iter_mut().enumerate() {
            let value = row
                .get_ref(index)
                .map_err(|error| local_endpoint_failed(LOCAL_SQLITE_SOURCE_FUNCTION, error))?;
            let cell = SqliteCell::from_value(value);
            budget.admit_bytes(cell.decoded_bytes()?)?;
            column.cells.push(cell);
        }
    }
    Ok(columns)
}

fn local_sqlite_result_columns(
    statement: &rusqlite::Statement<'_>,
    text_columns: &[String],
) -> RegistryResult<Vec<SqliteResultColumn>> {
    let declared = statement.columns();
    if declared.is_empty() || declared.len() > LOCAL_SQLITE_MAX_COLUMNS {
        return Err(local_endpoint_denied(
            LOCAL_SQLITE_SOURCE_FUNCTION,
            "SQLite result must have between 1 and 256 columns",
        ));
    }
    let columns: Vec<SqliteResultColumn> = declared
        .iter()
        .map(|column| {
            let name = column.name().to_string();
            SqliteResultColumn {
                as_text: text_columns.contains(&name),
                affinity: SqliteAffinity::from_declared(column.decl_type()),
                name,
                cells: Vec::new(),
            }
        })
        .collect();
    debug_assert_eq!(columns.len(), declared.len());
    if let Some((index, repeated)) = columns.iter().enumerate().find(|(index, column)| {
        columns[..*index]
            .iter()
            .any(|earlier| earlier.name == column.name)
    }) {
        debug_assert!(index > 0);
        return Err(local_endpoint_denied(
            LOCAL_SQLITE_SOURCE_FUNCTION,
            format!(
                "SQLite result repeats column name {}; alias it in the query",
                repeated.name
            ),
        ));
    }
    if let Some(unknown) = text_columns
        .iter()
        .find(|name| !columns.iter().any(|column| &column.name == *name))
    {
        return Err(local_endpoint_denied(
            LOCAL_SQLITE_SOURCE_FUNCTION,
            format!("text_columns names {unknown}, which is not a result column"),
        ));
    }
    Ok(columns)
}

/// Row and decoded-byte budget applied while rows stream out of SQLite.
#[derive(Debug, Clone, Copy)]
struct SqliteReadBudget {
    limits: AbiLimits,
    rows: u64,
    bytes: u64,
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "budget refusals build owned registry diagnostics"
    )
)]
impl SqliteReadBudget {
    const fn new(limits: AbiLimits) -> Self {
        Self {
            limits,
            rows: 0,
            bytes: 0,
        }
    }

    fn admit_row(&mut self) -> RegistryResult<()> {
        self.rows = self.rows.saturating_add(1);
        if self.rows > self.limits.max_rows {
            return Err(local_endpoint_denied(
                LOCAL_SQLITE_SOURCE_FUNCTION,
                "SQLite result exceeds the payload row limit",
            ));
        }
        Ok(())
    }

    fn admit_bytes(&mut self, bytes: u64) -> RegistryResult<()> {
        self.bytes = self.bytes.saturating_add(bytes);
        if self.bytes > self.limits.max_payload_bytes {
            return Err(local_endpoint_denied(
                LOCAL_SQLITE_SOURCE_FUNCTION,
                "SQLite result exceeds the decoded payload byte limit",
            ));
        }
        Ok(())
    }
}

/// Map every column, then encode one Parquet payload; any refusal returns no payload.
fn encode_local_sqlite_columns(
    owner: &str,
    columns: &[SqliteResultColumn],
) -> RegistryResult<LocalSqliteSourceTable> {
    let height = columns.first().map_or(0, |column| column.cells.len());
    debug_assert!(columns.iter().all(|column| column.cells.len() == height));
    let mut polars_columns = Vec::with_capacity(columns.len());
    let mut fields = Vec::with_capacity(columns.len());
    for column in columns {
        let (polars_column, field) = sqlite_column_to_polars(owner, column)?;
        polars_columns.push(polars_column);
        fields.push(field);
    }
    let mut frame = polars::prelude::DataFrame::new(height, polars_columns)
        .map_err(|error| local_endpoint_failed(LOCAL_SQLITE_SOURCE_FUNCTION, error))?;
    let mut bytes = Vec::new();
    polars_io::prelude::ParquetWriter::new(&mut bytes)
        .with_compression(polars_io::prelude::ParquetCompression::Snappy)
        .finish(&mut frame)
        .map_err(|error| local_endpoint_failed(LOCAL_SQLITE_SOURCE_FUNCTION, error))?;
    Ok(LocalSqliteSourceTable {
        bytes,
        schema: TableSchema { fields },
        row_count: u64::try_from(height)
            .map_err(|error| local_endpoint_failed(LOCAL_SQLITE_SOURCE_FUNCTION, error))?,
    })
}

fn local_sqlite_source_response(
    request: &SourceRequest,
    plan: &LocalSqliteSourcePlan,
    table: LocalSqliteSourceTable,
) -> RegistryResult<SourceResponse> {
    debug_assert!(!table.schema.fields.is_empty());
    debug_assert_eq!(request.endpoint, LOCAL_SQLITE_SOURCE_ENDPOINT);
    let schema_hash = local_sqlite_schema_hash(LOCAL_SQLITE_SOURCE_FUNCTION, &table.schema)?;
    let payload = local_payload(
        DataPlaneFormat::Parquet,
        table.bytes,
        LOCAL_SQLITE_SOURCE_ARTIFACT,
        schema_hash,
        Some(table.row_count),
    );
    validate_data_plane_payload(&payload, plan.limits)
        .map_err(|error| local_endpoint_denied(LOCAL_SQLITE_SOURCE_FUNCTION, error.message))?;
    let mut receipt = local_endpoint_receipt(
        request,
        ExecutionMode::SourceRead,
        local_sqlite_source_capabilities(),
        Some(payload.schema_hash.clone()),
        Some(payload.data_hash.clone()),
        None,
        None,
    );
    receipt.endpoint_ref = Some(local_sqlite_receipt_ref(&SqliteReceiptRef {
        request_ref: format!("{}/{}", request.provider, request.endpoint),
        database: &plan.location.relative,
        identity: plan.shape.identity(),
        schema_hash: &payload.schema_hash,
        row_count: table.row_count,
        byte_count: payload.byte_count,
        write_mode: None,
    }));
    Ok(SourceResponse {
        output_schema: table.schema,
        receipt,
        output: payload,
    })
}
