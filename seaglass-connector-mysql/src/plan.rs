/// Approved target parameters borrowed from one request.
#[derive(Debug, Clone, Copy)]
struct MysqlTargetParams<'a> {
    endpoint: &'a str,
    database: &'a str,
    credential_ref: &'a str,
    tls_mode: &'a str,
}

impl MysqlTargetParams<'_> {
    fn owned(self) -> MysqlOwnedTarget {
        MysqlOwnedTarget {
            endpoint: self.endpoint.to_string(),
            database: self.database.to_string(),
            credential_ref: self.credential_ref.to_string(),
            tls_mode: self.tls_mode.to_string(),
        }
    }
}

/// Approved target kept with a plan after request validation.
#[derive(Debug, Clone, PartialEq, Eq)]
struct MysqlOwnedTarget {
    endpoint: String,
    database: String,
    credential_ref: String,
    tls_mode: String,
}

impl MysqlOwnedTarget {
    fn as_request(&self) -> MysqlRequestTarget<'_> {
        MysqlRequestTarget {
            endpoint: &self.endpoint,
            database: &self.database,
            credential_ref: &self.credential_ref,
            tls_mode: &self.tls_mode,
        }
    }
}

/// What a source request reads: one approved table (optionally projected) or one approved query.
#[derive(Debug, Clone, PartialEq, Eq)]
enum MysqlReadShape {
    Table { table: String, columns: Vec<String> },
    Query { sql: String, query_hash: String },
}

impl MysqlReadShape {
    /// Hash-only identity for receipts.
    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "each read shape must name its own receipt identity"
        )
    )]
    fn receipt_identity(&self) -> String {
        match self {
            Self::Table { table, .. } => format!("table_hash={}", hash_redacted(table)),
            Self::Query { query_hash, .. } => format!("query_hash={query_hash}"),
        }
    }

    /// Owner named in type-mapping diagnostics.
    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "each read shape must name its own diagnostic owner"
        )
    )]
    fn diagnostic_owner(&self) -> String {
        match self {
            Self::Table { table, .. } => format!("table {table}"),
            Self::Query { .. } => "query result".to_string(),
        }
    }
}

/// How zero or partial dates (`0000-00-00`, `2024-00-10`) are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MysqlZeroDates {
    Error,
    Null,
}

/// Request-level read mapping options.
#[derive(Debug, Clone, PartialEq, Eq)]
struct MysqlReadOptions {
    boolean_columns: Vec<String>,
    zero_dates: MysqlZeroDates,
}

#[derive(Debug, Clone)]
struct MysqlSourcePlan {
    target: MysqlOwnedTarget,
    shape: MysqlReadShape,
    options: MysqlReadOptions,
    limits: AbiLimits,
}

#[derive(Debug, Clone)]
struct MysqlSinkPlan {
    target: MysqlOwnedTarget,
    table: String,
    write_mode: MysqlWriteMode,
    rows: MysqlSinkRows,
}

fn mysql_read_options(
    params: &std::collections::BTreeMap<String, AbiValue>,
) -> RegistryResult<MysqlReadOptions> {
    let boolean_columns =
        mysql_identifier_list(MYSQL_SOURCE_FUNCTION, params, MYSQL_BOOLEAN_COLUMNS_PARAM)?;
    let zero_dates = match string_param(params, MYSQL_ZERO_DATES_PARAM) {
        None | Some(MYSQL_ZERO_DATES_ERROR) => MysqlZeroDates::Error,
        Some(MYSQL_ZERO_DATES_NULL) => MysqlZeroDates::Null,
        Some(_) => {
            return Err(local_endpoint_denied(
                MYSQL_SOURCE_FUNCTION,
                "zero_dates must be error or null",
            ))
        }
    };
    debug_assert!(boolean_columns.len() <= MYSQL_MAX_COLUMNS);
    Ok(MysqlReadOptions {
        boolean_columns,
        zero_dates,
    })
}

fn mysql_write_mode(
    params: &std::collections::BTreeMap<String, AbiValue>,
) -> RegistryResult<MysqlWriteMode> {
    match string_param(params, MYSQL_WRITE_MODE_PARAM) {
        Some(MYSQL_WRITE_CREATE_NEW) => Ok(MysqlWriteMode::CreateNew),
        Some(MYSQL_WRITE_REPLACE) => Ok(MysqlWriteMode::Replace),
        Some(MYSQL_WRITE_APPEND) => Ok(MysqlWriteMode::Append),
        Some(_) => Err(local_endpoint_denied(
            MYSQL_SINK_FUNCTION,
            "write_mode must be create_new, replace, or append",
        )),
        None => Err(local_endpoint_failed(
            MYSQL_SINK_FUNCTION,
            "missing required write_mode parameter",
        )),
    }
}

/// Deterministic, bounded table read: projected columns ordered by the primary
/// key (or by every projected column when the table has none).
fn mysql_table_read_sql(
    database: &str,
    facts: &MysqlTableFacts,
    requested: &[String],
    max_rows: u64,
) -> RegistryResult<String> {
    let projection = if requested.is_empty() {
        facts.columns.clone()
    } else {
        requested
            .iter()
            .map(|name| {
                facts
                    .columns
                    .iter()
                    .find(|column| column.eq_ignore_ascii_case(name))
                    .cloned()
                    .ok_or_else(|| {
                        local_endpoint_failed(
                            MYSQL_SOURCE_FUNCTION,
                            format!("MySQL table {} has no column {name}", facts.name),
                        )
                    })
            })
            .collect::<RegistryResult<Vec<String>>>()?
    };
    if projection.is_empty() || projection.len() > MYSQL_MAX_COLUMNS {
        return Err(local_endpoint_denied(
            MYSQL_SOURCE_FUNCTION,
            "MySQL result must have between 1 and 256 columns",
        ));
    }
    let order = if facts.primary_key.is_empty() {
        &projection
    } else {
        &facts.primary_key
    };
    let quoted = |names: &[String]| {
        names
            .iter()
            .map(|name| quote_mysql_identifier(name))
            .collect::<Vec<_>>()
            .join(", ")
    };
    debug_assert!(!order.is_empty());
    Ok(format!(
        "SELECT {} FROM {}.{} ORDER BY {} LIMIT {}",
        quoted(&projection),
        quote_mysql_identifier(database),
        quote_mysql_identifier(&facts.name),
        quoted(order),
        max_rows.saturating_add(1)
    ))
}

const MYSQL_SHARED_POLICY_TIMEOUT_MILLIS: u64 = 30_000;

fn validate_mysql_shared_sink_policy(
    request: &SinkRequest,
    target: &MysqlTargetParams<'_>,
    table: &str,
    write_mode: MysqlWriteMode,
) -> RegistryResult<()> {
    debug_assert!(!table.is_empty());
    debug_assert!(!target.endpoint.is_empty());
    let shared_write_mode = write_mode.shared();
    let accepted_schema_columns = if request.input.schema_hash.trim().is_empty() {
        Vec::new()
    } else {
        vec![request.input.schema_hash.clone()]
    };
    let facts = SharedSinkPolicyFacts {
        target: SharedSinkTargetFacts {
            kind: SharedSinkTargetKind::MySql,
            identity: hash_redacted(&format!("{}:{}:{table}", target.endpoint, target.database)),
            authority_ref: Some(hash_sensitive_ref_redacted(target.credential_ref)),
        },
        format: match request.input.format {
            DataPlaneFormat::ArrowIpc => SharedSinkFormat::ArrowIpc,
            DataPlaneFormat::Parquet => SharedSinkFormat::Parquet,
        },
        write_mode: shared_write_mode,
        allow_overwrite: shared_write_mode == SharedSinkWriteMode::Overwrite,
        require_idempotency: false,
        idempotency_key: None,
        supports_retry: false,
        timeout_millis: Some(MYSQL_SHARED_POLICY_TIMEOUT_MILLIS),
        transaction_ref: None,
        bounds: SharedSinkBoundsFacts {
            max_rows: request.input.row_count,
            max_bytes: Some(request.input.byte_count),
        },
        accepted_schema_columns,
        redaction_fields: vec![
            MYSQL_ENDPOINT_PARAM.to_string(),
            MYSQL_CREDENTIAL_REF_PARAM.to_string(),
        ],
    };
    ensure_shared_sink_admitted(MYSQL_SINK_FUNCTION, &facts)
}
