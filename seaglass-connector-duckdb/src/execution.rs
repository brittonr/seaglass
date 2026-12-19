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
    storage_version: LocalDuckDbStorageVersion,
}

#[cfg(feature = "duckdb-adapter")]
#[derive(Debug, Clone)]
struct LocalDuckDbSourceOutcome {
    bytes: Vec<u8>,
    row_count: Option<u64>,
    versions: LocalDuckDbVersionFacts,
}

/// Bundled DuckDB library version and the opened database's storage version,
/// recorded in source and sink receipts.
#[cfg(feature = "duckdb-adapter")]
#[derive(Debug, Clone, PartialEq, Eq)]
struct LocalDuckDbVersionFacts {
    library_version: String,
    storage_version: String,
}

/// Open a local database file under the connector's storage version policy.
///
/// `storage_compatibility_version` only decides the format of a file DuckDB
/// creates; an existing file keeps its header's version. An open that fails
/// because the file's storage version is unreadable maps to a typed
/// [`LocalDuckDbError`].
#[cfg(feature = "duckdb-adapter")]
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::explicit_defaults,
        reason = "DuckDB Config has private fields and exposes Default as its only public constructor; storage compatibility is set explicitly"
    )
)]
fn open_local_duckdb_database(
    function: &str,
    database_path: &std::path::Path,
    storage_version: LocalDuckDbStorageVersion,
) -> RegistryResult<duckdb::Connection> {
    let config = duckdb::Config::default()
        .with("storage_compatibility_version", storage_version.as_str())
        .map_err(|error| local_endpoint_failed(function, error))?;
    duckdb::Connection::open_with_flags(database_path, config).map_err(|error| {
        let message = error.to_string();
        match classify_duckdb_storage_version_error(&message) {
            Some(typed) => typed.into_registry_error(function),
            None => local_endpoint_failed(function, message),
        }
    })
}

#[cfg(feature = "duckdb-adapter")]
fn local_duckdb_version_facts(
    function: &str,
    connection: &duckdb::Connection,
) -> RegistryResult<LocalDuckDbVersionFacts> {
    let library_version = connection
        .version()
        .map_err(|error| local_endpoint_failed(function, error))?;
    let storage_version = read_duckdb_storage_version(connection)
        .map_err(|error| local_endpoint_failed(function, error))?;
    Ok(LocalDuckDbVersionFacts {
        library_version: receipt_version_token(
            function,
            LocalDuckDbVersionFact::LIBRARY,
            Some(library_version),
        )?,
        storage_version: receipt_version_token(
            function,
            LocalDuckDbVersionFact::STORAGE,
            storage_version,
        )?,
    })
}

#[cfg(feature = "duckdb-adapter")]
fn read_duckdb_storage_version(connection: &duckdb::Connection) -> duckdb::Result<Option<String>> {
    connection.query_row(
        "SELECT tags['storage_version'] FROM duckdb_databases() \
         WHERE database_name = current_database()",
        [],
        |row| row.get(0),
    )
}

#[cfg(feature = "duckdb-adapter")]
#[derive(Debug, Clone, Copy)]
struct LocalDuckDbVersionFact(&'static str);

#[cfg(feature = "duckdb-adapter")]
impl LocalDuckDbVersionFact {
    const LIBRARY: Self = Self("library");
    const STORAGE: Self = Self("storage");
}

/// Accept only plain version tokens (`v1.5.5`, `v1.0.0+`) so a receipt's
/// `key=value;` material cannot be forged by an unexpected DuckDB string.
#[cfg(feature = "duckdb-adapter")]
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "owned version strings, iterator validation, and formatted registry errors require runtime evaluation"
    )
)]
fn receipt_version_token(
    function: &str,
    fact: LocalDuckDbVersionFact,
    value: Option<String>,
) -> RegistryResult<String> {
    const MAX_VERSION_TOKEN_BYTES: usize = 32;
    match value {
        Some(token)
            if !token.is_empty()
                && token.len() <= MAX_VERSION_TOKEN_BYTES
                && token.chars().all(|character| {
                    character.is_ascii_alphanumeric() || matches!(character, '.' | '+' | '-')
                }) =>
        {
            Ok(token)
        }
        Some(_) | None => {
            Err(LocalDuckDbError::VersionFactUnavailable { fact: fact.0 }
                .into_registry_error(function))
        }
    }
}

#[cfg(feature = "duckdb-adapter")]
fn execute_local_duckdb_source_plan(
    plan: &LocalDuckDbSourcePlan,
) -> RegistryResult<LocalDuckDbSourceOutcome> {
    debug_assert_eq!(plan.format, DataPlaneFormat::Parquet);
    debug_assert!(!plan.sql.trim().is_empty());
    let connection = open_local_duckdb_database(
        LOCAL_DUCKDB_SOURCE_FUNCTION,
        &plan.database_path,
        plan.storage_version,
    )?;
    let versions = local_duckdb_version_facts(LOCAL_DUCKDB_SOURCE_FUNCTION, &connection)?;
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
    Ok(LocalDuckDbSourceOutcome {
        bytes,
        row_count,
        versions,
    })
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
        versions: &outcome.versions,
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

