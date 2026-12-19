#[cfg(feature = "duckdb-adapter")]
fn validate_duckdb_sink_payload_identity(payload: &DataPlanePayload) -> RegistryResult<()> {
    if payload.schema_hash.trim().is_empty() || payload.data_hash.trim().is_empty() {
        return Err(local_endpoint_denied(
            "duckdb sink",
            "DuckDB sink payload must carry schema and data hashes",
        ));
    }
    Ok(())
}

#[cfg(feature = "duckdb-adapter")]
fn write_duckdb_sink_temp_file(path: &std::path::Path, bytes: &[u8]) -> RegistryResult<()> {
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| local_endpoint_failed("duckdb sink", error))?;
    let write_result = {
        use std::io::Write;
        file.write_all(bytes).and_then(|()| file.sync_all())
    };
    drop(file);
    if let Err(error) = write_result {
        if path.exists() {
            cleanup_duckdb_sink_temp_file(path)?;
        }
        return Err(local_endpoint_failed("duckdb sink", error));
    }
    Ok(())
}

#[cfg(feature = "duckdb-adapter")]
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new internal write modes must receive an explicit DuckDB statement"
    )
)]
fn execute_local_duckdb_sink_write(
    database_path: &std::path::Path,
    input_path: &std::path::Path,
    table: DuckDbSinkTable<'_>,
    write_mode: LocalDuckDbWriteMode,
    storage_version: LocalDuckDbStorageVersion,
) -> RegistryResult<LocalDuckDbVersionFacts> {
    debug_assert!(!database_path.as_os_str().is_empty());
    debug_assert!(table.identifier.starts_with('"') && table.identifier.ends_with('"'));
    let mut connection =
        open_local_duckdb_database(LOCAL_DUCKDB_SINK_FUNCTION, database_path, storage_version)?;
    let versions = local_duckdb_version_facts(LOCAL_DUCKDB_SINK_FUNCTION, &connection)?;
    let input_literal = sql_string_literal(input_path.to_string_lossy().as_ref());
    let transaction = connection
        .transaction()
        .map_err(|error| local_endpoint_failed(LOCAL_DUCKDB_SINK_FUNCTION, error))?;
    let table_identifier = table.identifier;
    let write_sql = match write_mode {
        LocalDuckDbWriteMode::Append => {
            ensure_duckdb_append_column_set_matches(&transaction, table, &input_literal)?;
            format!(
                "INSERT INTO {table_identifier} BY NAME SELECT * FROM read_parquet('{input_literal}')"
            )
        }
        LocalDuckDbWriteMode::Overwrite => format!(
            "CREATE OR REPLACE TABLE {table_identifier} AS SELECT * FROM read_parquet('{input_literal}')"
        ),
    };
    transaction
        .execute_batch(&write_sql)
        .map_err(|error| local_endpoint_failed(LOCAL_DUCKDB_SINK_FUNCTION, error))?;
    transaction
        .commit()
        .map_err(|error| local_endpoint_failed(LOCAL_DUCKDB_SINK_FUNCTION, error))?;
    Ok(versions)
}

/// A sink table name validated by `duckdb_identifier_for` plus its quoted
/// SQL identifier.
#[cfg(feature = "duckdb-adapter")]
#[derive(Debug, Clone, Copy)]
struct DuckDbSinkTable<'a> {
    name: &'a str,
    identifier: &'a str,
}

/// Refuse an append whose payload column names differ from the destination
/// table's. Runs inside the write transaction, before the insert.
#[cfg(feature = "duckdb-adapter")]
fn ensure_duckdb_append_column_set_matches(
    connection: &duckdb::Connection,
    table: DuckDbSinkTable<'_>,
    input_literal: &str,
) -> RegistryResult<()> {
    debug_assert!(duckdb_identifier_for(DuckDbIdentifierContext::Sink, table.name).is_ok());

    let table_columns = duckdb_column_names(
        connection,
        &format!("SELECT name FROM pragma_table_info('{}') ORDER BY cid", table.name),
    )?;
    let payload_columns = duckdb_column_names(
        connection,
        &format!(
            "SELECT column_name FROM (DESCRIBE SELECT * FROM read_parquet('{input_literal}'))"
        ),
    )?;
    match duckdb_append_column_set_mismatch(&table_columns, &payload_columns) {
        None => Ok(()),
        Some(mismatch) => Err(mismatch.into_registry_error(LOCAL_DUCKDB_SINK_FUNCTION)),
    }
}

#[cfg(feature = "duckdb-adapter")]
fn duckdb_column_names(connection: &duckdb::Connection, sql: &str) -> RegistryResult<Vec<String>> {
    let mut statement = connection
        .prepare(sql)
        .map_err(|error| local_endpoint_failed(LOCAL_DUCKDB_SINK_FUNCTION, error))?;
    let names = statement
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|error| local_endpoint_failed(LOCAL_DUCKDB_SINK_FUNCTION, error))?;
    names
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| local_endpoint_failed(LOCAL_DUCKDB_SINK_FUNCTION, error))
}

/// Compare column names exactly (case-sensitive); `None` means the sets match.
#[cfg(feature = "duckdb-adapter")]
fn duckdb_append_column_set_mismatch(
    table_columns: &[String],
    payload_columns: &[String],
) -> Option<LocalDuckDbError> {
    let table_set: std::collections::BTreeSet<&str> =
        table_columns.iter().map(String::as_str).collect();
    let mut payload_set = std::collections::BTreeSet::new();
    let mut duplicated_set = std::collections::BTreeSet::new();
    for name in payload_columns {
        if !payload_set.insert(name.as_str()) {
            duplicated_set.insert(name.as_str());
        }
    }
    debug_assert!(table_set.len() <= table_columns.len());
    debug_assert!(payload_set.len() <= payload_columns.len());
    let missing_from_payload: Vec<String> = table_set
        .difference(&payload_set)
        .map(|name| (*name).to_string())
        .collect();
    let unexpected_in_payload: Vec<String> = payload_set
        .difference(&table_set)
        .map(|name| (*name).to_string())
        .collect();
    if missing_from_payload.is_empty()
        && unexpected_in_payload.is_empty()
        && duplicated_set.is_empty()
    {
        return None;
    }
    Some(LocalDuckDbError::AppendColumnSetMismatch {
        missing_from_payload,
        unexpected_in_payload,
        duplicated_in_payload: duplicated_set.into_iter().map(str::to_string).collect(),
    })
}

#[cfg(feature = "duckdb-adapter")]
fn cleanup_duckdb_sink_temp_file(path: &std::path::Path) -> RegistryResult<()> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(local_endpoint_failed("duckdb sink", error)),
    }
}