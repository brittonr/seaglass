/// SQLite storage type chosen for one payload column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SqliteSinkType {
    Integer,
    Real,
    Text,
    Blob,
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "every sink type must name its declared SQLite column type"
    )
)]
impl SqliteSinkType {
    const fn declared(self) -> &'static str {
        match self {
            Self::Integer => "INTEGER",
            Self::Real => "REAL",
            Self::Text => "TEXT",
            Self::Blob => "BLOB",
        }
    }

    /// Whether an existing column's affinity stores this payload type unchanged.
    fn accepts_affinity(self, affinity: SqliteAffinity) -> bool {
        matches!(
            (self, affinity),
            (Self::Integer, SqliteAffinity::Integer | SqliteAffinity::Numeric)
                | (Self::Real, SqliteAffinity::Real | SqliteAffinity::Numeric)
                | (Self::Text, SqliteAffinity::Text)
                | (Self::Blob, SqliteAffinity::Blob | SqliteAffinity::Untyped)
        )
    }
}

/// One decoded payload column ready for binding.
#[derive(Debug, Clone)]
struct SqliteSinkColumn {
    name: String,
    sink_type: SqliteSinkType,
    values: Vec<rusqlite::types::Value>,
}

/// Decoded, validated sink payload; nothing here touches the database.
#[derive(Debug, Clone)]
struct SqliteSinkRows {
    columns: Vec<SqliteSinkColumn>,
    row_count: u64,
    schema_hash: String,
    data_hash: String,
    byte_count: u64,
}

#[derive(Debug, Clone)]
struct LocalSqliteSinkPlan {
    location: SqliteDatabaseLocation,
    table: String,
    write_mode: LocalSqliteWriteMode,
    rows: SqliteSinkRows,
}

fn decode_local_sqlite_sink_payload(
    input: &DataPlanePayload,
    limits: AbiLimits,
) -> RegistryResult<SqliteSinkRows> {
    validate_data_plane_payload(input, limits)
        .map_err(|error| local_endpoint_denied(LOCAL_SQLITE_SINK_FUNCTION, error.message))?;
    if input.schema_hash.trim().is_empty() || input.data_hash.trim().is_empty() {
        return Err(local_endpoint_denied(
            LOCAL_SQLITE_SINK_FUNCTION,
            "SQLite sink payload must carry schema and data hashes",
        ));
    }
    let bytes = input.bytes.as_ref().ok_or_else(|| {
        local_endpoint_failed(LOCAL_SQLITE_SINK_FUNCTION, "SQLite sink requires inline payload bytes")
    })?;
    if blake3::hash(bytes).to_hex().as_str() != input.data_hash {
        return Err(local_endpoint_denied(
            LOCAL_SQLITE_SINK_FUNCTION,
            "SQLite sink payload bytes do not match the declared data hash",
        ));
    }
    let frame = read_local_sqlite_parquet(bytes)?;
    let row_count = u64::try_from(frame.height())
        .map_err(|error| local_endpoint_failed(LOCAL_SQLITE_SINK_FUNCTION, error))?;
    if row_count > limits.max_rows || input.row_count.is_some_and(|rows| rows != row_count) {
        return Err(local_endpoint_denied(
            LOCAL_SQLITE_SINK_FUNCTION,
            "SQLite sink payload rows exceed the limit or differ from the declared row count",
        ));
    }
    let columns = local_sqlite_sink_columns(&frame)?;
    debug_assert!(columns.iter().all(|column| column.values.len() == frame.height()));
    Ok(SqliteSinkRows {
        columns,
        row_count,
        schema_hash: input.schema_hash.clone(),
        data_hash: input.data_hash.clone(),
        byte_count: input.byte_count,
    })
}

fn read_local_sqlite_parquet(bytes: &[u8]) -> RegistryResult<polars::prelude::DataFrame> {
    use polars_io::prelude::SerReader;

    polars_io::prelude::ParquetReader::new(std::io::Cursor::new(bytes))
        .finish()
        .map_err(|error| local_endpoint_failed(LOCAL_SQLITE_SINK_FUNCTION, error))
}

fn local_sqlite_sink_columns(
    frame: &polars::prelude::DataFrame,
) -> RegistryResult<Vec<SqliteSinkColumn>> {
    debug_assert!(frame.columns().iter().all(|column| column.len() == frame.height()));
    if frame.width() == 0 || frame.width() > LOCAL_SQLITE_MAX_COLUMNS {
        return Err(local_endpoint_denied(
            LOCAL_SQLITE_SINK_FUNCTION,
            "SQLite sink payload must have between 1 and 256 columns",
        ));
    }
    let mut columns: Vec<SqliteSinkColumn> = Vec::with_capacity(frame.width());
    for column in frame.columns() {
        let name = column.name().to_string();
        validate_sqlite_identifier(
            LOCAL_SQLITE_SINK_FUNCTION,
            SqliteIdentifier {
                label: "payload column",
                value: &name,
            },
        )?;
        if columns
            .iter()
            .any(|existing| existing.name.eq_ignore_ascii_case(&name))
        {
            return Err(local_endpoint_denied(
                LOCAL_SQLITE_SINK_FUNCTION,
                format!("SQLite sink payload repeats column {name}"),
            ));
        }
        columns.push(local_sqlite_sink_column(name, column.as_materialized_series())?);
    }
    debug_assert_eq!(columns.len(), frame.width());
    Ok(columns)
}

/// Map one Polars column to SQLite values; unsupported types are refused, not cast.
fn local_sqlite_sink_column(
    name: String,
    series: &polars::prelude::Series,
) -> RegistryResult<SqliteSinkColumn> {
    use polars::prelude::DataType;

    debug_assert!(!name.is_empty());
    debug_assert_eq!(series.name().as_str(), name);
    let (sink_type, values) = match series.dtype() {
        DataType::Boolean => (
            SqliteSinkType::Integer,
            sink_values(sink_polars(series.bool())?.iter(), |value| {
                rusqlite::types::Value::Integer(i64::from(value))
            }),
        ),
        DataType::Int8
        | DataType::Int16
        | DataType::Int32
        | DataType::Int64
        | DataType::UInt8
        | DataType::UInt16
        | DataType::UInt32 => {
            let widened = sink_polars(series.strict_cast(&DataType::Int64))?;
            (
                SqliteSinkType::Integer,
                sink_values(sink_polars(widened.i64())?.iter(), rusqlite::types::Value::Integer),
            )
        }
        DataType::UInt64 => (
            SqliteSinkType::Integer,
            unsigned_sink_values(&name, sink_polars(series.u64())?)?,
        ),
        DataType::Float32 | DataType::Float64 => {
            let widened = sink_polars(series.strict_cast(&DataType::Float64))?;
            (
                SqliteSinkType::Real,
                float_sink_values(&name, sink_polars(widened.f64())?)?,
            )
        }
        DataType::String => (
            SqliteSinkType::Text,
            sink_values(sink_polars(series.str())?.iter(), |value| {
                rusqlite::types::Value::Text(value.to_string())
            }),
        ),
        DataType::Binary => (
            SqliteSinkType::Blob,
            sink_values(sink_polars(series.binary())?.iter(), |value| {
                rusqlite::types::Value::Blob(value.to_vec())
            }),
        ),
        other => {
            return Err(local_endpoint_denied(
                LOCAL_SQLITE_SINK_FUNCTION,
                format!(
                    "SQLite sink column {name} has type {other}; cast it to String, Int64, Float64, Boolean, or Binary first"
                ),
            ))
        }
    };
    Ok(SqliteSinkColumn {
        name,
        sink_type,
        values,
    })
}

fn sink_polars<T>(result: polars::prelude::PolarsResult<T>) -> RegistryResult<T> {
    result.map_err(|error| local_endpoint_failed(LOCAL_SQLITE_SINK_FUNCTION, error))
}

fn sink_values<T>(
    values: impl Iterator<Item = Option<T>>,
    convert: impl Fn(T) -> rusqlite::types::Value,
) -> Vec<rusqlite::types::Value> {
    values
        .map(|value| value.map_or(rusqlite::types::Value::Null, &convert))
        .collect()
}

/// SQLite integers are signed 64-bit; larger unsigned values are refused.
fn unsigned_sink_values(
    name: &str,
    chunked: &polars::prelude::UInt64Chunked,
) -> RegistryResult<Vec<rusqlite::types::Value>> {
    chunked
        .iter()
        .enumerate()
        .map(|(row, value)| match value {
            None => Ok(rusqlite::types::Value::Null),
            Some(number) => i64::try_from(number)
                .map(rusqlite::types::Value::Integer)
                .map_err(|_| {
                    local_endpoint_denied(
                        LOCAL_SQLITE_SINK_FUNCTION,
                        format!(
                            "SQLite sink column {name} row {} exceeds the signed 64-bit integer range",
                            row.saturating_add(1)
                        ),
                    )
                }),
        })
        .collect()
}

/// SQLite stores NaN as NULL, so NaN is refused instead of silently nulled.
fn float_sink_values(
    name: &str,
    chunked: &polars::prelude::Float64Chunked,
) -> RegistryResult<Vec<rusqlite::types::Value>> {
    chunked
        .iter()
        .enumerate()
        .map(|(row, value)| match value {
            None => Ok(rusqlite::types::Value::Null),
            Some(number) if number.is_nan() => Err(local_endpoint_denied(
                LOCAL_SQLITE_SINK_FUNCTION,
                format!(
                    "SQLite sink column {name} row {} is NaN, which SQLite would store as NULL",
                    row.saturating_add(1)
                ),
            )),
            Some(number) => Ok(rusqlite::types::Value::Real(number)),
        })
        .collect()
}
