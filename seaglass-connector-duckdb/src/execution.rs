#[cfg(feature = "duckdb-adapter")]
#[derive(Debug, Clone)]
struct LocalDuckDbSourcePlan {
    database_path: std::path::PathBuf,
    sql: String,
    format: DataPlaneFormat,
    output_path: std::path::PathBuf,
    output_artifact_name: String,
    schema_hash: String,
    limits: AbiLimits,
}

#[cfg(feature = "duckdb-adapter")]
#[derive(Debug, Clone)]
struct LocalDuckDbSourceOutcome {
    bytes: Vec<u8>,
    row_count: Option<u64>,
}

#[cfg(feature = "duckdb-adapter")]
fn execute_local_duckdb_source_plan(
    plan: &LocalDuckDbSourcePlan,
) -> RegistryResult<LocalDuckDbSourceOutcome> {
    let connection = duckdb::Connection::open(&plan.database_path)
        .map_err(|error| local_endpoint_failed(LOCAL_DUCKDB_SOURCE_FUNCTION, error))?;
    let output_literal = sql_string_literal(plan.output_path.to_string_lossy().as_ref());
    let copy_sql = format!(
        "COPY ({}) TO '{}' (FORMAT PARQUET)",
        plan.sql, output_literal
    );
    connection
        .execute_batch(&copy_sql)
        .map_err(|error| local_endpoint_failed(LOCAL_DUCKDB_SOURCE_FUNCTION, error))?;
    let bytes = std::fs::read(&plan.output_path)
        .map_err(|error| local_endpoint_failed(LOCAL_DUCKDB_SOURCE_FUNCTION, error))?;
    let _cleanup = std::fs::remove_file(&plan.output_path);
    let row_count = local_duckdb_row_count(&connection, &plan.sql)?;
    Ok(LocalDuckDbSourceOutcome { bytes, row_count })
}

#[cfg(feature = "duckdb-adapter")]
fn local_duckdb_source_response(
    request: &SourceRequest,
    plan: &LocalDuckDbSourcePlan,
    outcome: LocalDuckDbSourceOutcome,
) -> RegistryResult<SourceResponse> {
    debug_assert_eq!(request.provider, LOCAL_DUCKDB_PROVIDER_NAME);
    debug_assert_eq!(request.endpoint, LOCAL_DUCKDB_SOURCE_ENDPOINT);

    let payload = local_payload(
        plan.format,
        outcome.bytes,
        &plan.output_artifact_name,
        plan.schema_hash.clone(),
        outcome.row_count,
    );
    validate_data_plane_payload(&payload, plan.limits)
        .map_err(|error| local_endpoint_failed(LOCAL_DUCKDB_SOURCE_FUNCTION, error.message))?;
    let mut receipt = local_endpoint_receipt(
        request,
        ExecutionMode::SourceRead,
        vec![
            ProviderCapability::SourceRead,
            ProviderCapability::FilesystemRead,
        ],
        Some(payload.schema_hash.clone()),
        Some(payload.data_hash.clone()),
        None,
        None,
    );
    receipt.endpoint_ref = Some(duckdb_receipt_endpoint_ref(DuckDbReceiptRef {
        provider: &request.provider,
        endpoint: &request.endpoint,
        database_path: &plan.database_path,
        identity: &plan.sql,
        row_count: payload.row_count,
        byte_count: payload.byte_count,
        write_mode: None,
    }));
    Ok(SourceResponse {
        output_schema: TableSchema { fields: Vec::new() },
        receipt,
        output: payload,
    })
}

#[cfg(feature = "duckdb-adapter")]
fn local_duckdb_output_artifact_name(output_path: &std::path::Path) -> String {
    output_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(LOCAL_DUCKDB_SOURCE_FALLBACK_ARTIFACT)
        .to_string()
}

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
    table_identifier: &str,
    write_mode: LocalDuckDbWriteMode,
) -> RegistryResult<()> {
    let connection = duckdb::Connection::open(database_path)
        .map_err(|error| local_endpoint_failed("duckdb sink", error))?;
    let input_literal = sql_string_literal(input_path.to_string_lossy().as_ref());
    let write_sql = match write_mode {
        LocalDuckDbWriteMode::Append => {
            format!("INSERT INTO {table_identifier} SELECT * FROM read_parquet('{input_literal}')")
        }
        LocalDuckDbWriteMode::Overwrite => format!(
            "CREATE OR REPLACE TABLE {table_identifier} AS SELECT * FROM read_parquet('{input_literal}')"
        ),
    };
    connection
        .execute_batch(&write_sql)
        .map_err(|error| local_endpoint_failed("duckdb sink", error))
}

#[cfg(feature = "duckdb-adapter")]
fn cleanup_duckdb_sink_temp_file(path: &std::path::Path) -> RegistryResult<()> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(local_endpoint_failed("duckdb sink", error)),
    }
}
