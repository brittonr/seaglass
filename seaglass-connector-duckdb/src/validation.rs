#[cfg(feature = "duckdb-adapter")]
#[derive(Debug, Clone, Copy)]
enum DuckDbIdentifierContext {
    Source,
    Sink,
}

#[cfg(feature = "duckdb-adapter")]
impl DuckDbIdentifierContext {
    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "new internal identifier contexts must receive an explicit diagnostic owner"
        )
    )]
    const fn function(self) -> &'static str {
        match self {
            Self::Source => LOCAL_DUCKDB_SOURCE_FUNCTION,
            Self::Sink => LOCAL_DUCKDB_SINK_FUNCTION,
        }
    }
}

#[cfg(feature = "duckdb-adapter")]
fn duckdb_identifier(identifier: &str) -> RegistryResult<String> {
    duckdb_identifier_for(DuckDbIdentifierContext::Source, identifier)
}

#[cfg(feature = "duckdb-adapter")]
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "stable character iteration and owned diagnostic construction are not const-compatible"
    )
)]
fn duckdb_identifier_for(
    context: DuckDbIdentifierContext,
    identifier: &str,
) -> RegistryResult<String> {
    let has_valid_start = identifier
        .chars()
        .next()
        .is_some_and(|character| character == '_' || character.is_ascii_alphabetic());
    let has_valid_characters = identifier
        .chars()
        .all(|character| character == '_' || character.is_ascii_alphanumeric());
    let is_valid = has_valid_start
        && has_valid_characters
        && identifier.len() <= LOCAL_DUCKDB_MAX_IDENTIFIER_BYTES;
    if !is_valid {
        return Err(local_endpoint_denied(
            context.function(),
            "table must be a simple DuckDB identifier",
        ));
    }
    Ok(format!("\"{}\"", identifier.replace('"', "\"\"")))
}

#[cfg(feature = "duckdb-adapter")]
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "BTreeMap lookup and owned diagnostic construction are not const-compatible"
    )
)]
fn local_duckdb_write_mode(
    params: &std::collections::BTreeMap<String, AbiValue>,
) -> RegistryResult<LocalDuckDbWriteMode> {
    match string_param(params, LOCAL_DUCKDB_WRITE_MODE_PARAM) {
        Some("append") => Ok(LocalDuckDbWriteMode::Append),
        Some("overwrite") => Ok(LocalDuckDbWriteMode::Overwrite),
        Some(_) => Err(local_endpoint_failed(
            "duckdb sink",
            "write_mode must be append or overwrite",
        )),
        None => Err(local_endpoint_failed(
            "duckdb sink",
            "missing required write_mode parameter",
        )),
    }
}

#[cfg(feature = "duckdb-adapter")]
fn has_forbidden_duckdb_token(query: &str) -> bool {
    const FORBIDDEN_TOKEN_COUNT: usize = 13;
    const FORBIDDEN_TOKENS: [&str; FORBIDDEN_TOKEN_COUNT] = [
        "attach", "install", "load", "copy", "pragma", "create", "insert", "update", "delete",
        "drop", "alter", "export", "import",
    ];
    FORBIDDEN_TOKENS.iter().any(|token| query.contains(token))
}

#[cfg(feature = "duckdb-adapter")]
fn validate_duckdb_read_query(query: &str) -> RegistryResult<String> {
    let trimmed = query.trim();
    let lowered = trimmed.to_ascii_lowercase();
    let has_read_prefix = lowered.starts_with("select ") || lowered.starts_with("with ");
    let is_denied = trimmed.is_empty()
        || trimmed.contains(';')
        || !has_read_prefix
        || has_forbidden_duckdb_token(&lowered);
    if is_denied {
        return Err(local_endpoint_denied(
            "duckdb source",
            "query must be a constrained single-statement read-only SELECT",
        ));
    }
    Ok(trimmed.to_string())
}

#[cfg(feature = "duckdb-adapter")]
fn sql_string_literal(value: &str) -> String {
    value.replace('\'', "''")
}

#[cfg(feature = "duckdb-adapter")]
fn local_duckdb_schema_hash(
    params: &std::collections::BTreeMap<String, AbiValue>,
    sql: &str,
) -> String {
    local_hash_json(&(params, sql))
}

#[cfg(feature = "duckdb-adapter")]
fn local_duckdb_row_count(
    connection: &duckdb::Connection,
    sql: &str,
) -> RegistryResult<Option<u64>> {
    let count_sql = format!("SELECT COUNT(*) FROM ({sql}) AS seaglass_count_source");
    let count: i64 = connection
        .query_row(&count_sql, [], |row| row.get(0))
        .map_err(|error| local_endpoint_failed("duckdb source", error))?;
    u64::try_from(count)
        .map(Some)
        .map_err(|error| local_endpoint_failed("duckdb source", error))
}
