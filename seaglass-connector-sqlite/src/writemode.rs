// Sink write modes and the shared sink policy checks.

/// Explicit SQLite sink write modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LocalSqliteWriteMode {
    CreateNew,
    Replace,
    Append,
}

impl LocalSqliteWriteMode {
    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "new internal write modes must receive explicit wire semantics"
        )
    )]
    const fn as_str(self) -> &'static str {
        match self {
            Self::CreateNew => "create_new",
            Self::Replace => "replace",
            Self::Append => "append",
        }
    }

    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "new internal write modes must map to an explicit shared sink mode"
        )
    )]
    const fn shared(self) -> SharedSinkWriteMode {
        match self {
            Self::CreateNew => SharedSinkWriteMode::Create,
            Self::Replace => SharedSinkWriteMode::Overwrite,
            Self::Append => SharedSinkWriteMode::Append,
        }
    }
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "BTreeMap lookup and owned diagnostic construction are not const-compatible"
    )
)]
fn local_sqlite_write_mode(
    params: &std::collections::BTreeMap<String, AbiValue>,
) -> RegistryResult<LocalSqliteWriteMode> {
    match string_param(params, LOCAL_SQLITE_WRITE_MODE_PARAM) {
        Some("create_new") => Ok(LocalSqliteWriteMode::CreateNew),
        Some("replace") => Ok(LocalSqliteWriteMode::Replace),
        Some("append") => Ok(LocalSqliteWriteMode::Append),
        Some(_) => Err(local_endpoint_denied(
            LOCAL_SQLITE_SINK_FUNCTION,
            "write_mode must be create_new, replace, or append",
        )),
        None => Err(local_endpoint_failed(
            LOCAL_SQLITE_SINK_FUNCTION,
            "missing required write_mode parameter",
        )),
    }
}

fn validate_local_sqlite_shared_sink_policy(
    request: &SinkRequest,
    location: &SqliteDatabaseLocation,
    table: &str,
    write_mode: LocalSqliteWriteMode,
) -> RegistryResult<()> {
    debug_assert!(!table.is_empty());
    debug_assert!(!location.relative.is_empty());
    let shared_write_mode = write_mode.shared();
    let accepted_schema_columns = if request.input.schema_hash.trim().is_empty() {
        Vec::new()
    } else {
        vec![request.input.schema_hash.clone()]
    };
    let facts = SharedSinkPolicyFacts {
        target: SharedSinkTargetFacts {
            kind: SharedSinkTargetKind::LocalSqlite,
            identity: hash_redacted(&format!("{}:{table}", location.relative)),
            authority_ref: Some(hash_redacted(&location.root.to_string_lossy())),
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
        timeout_millis: None,
        transaction_ref: None,
        bounds: SharedSinkBoundsFacts {
            max_rows: request.input.row_count,
            max_bytes: Some(request.input.byte_count),
        },
        accepted_schema_columns,
        redaction_fields: vec![
            LOCAL_SQLITE_PATH_PARAM.to_string(),
            LOCAL_SQLITE_TABLE_PARAM.to_string(),
        ],
    };
    ensure_shared_sink_admitted(LOCAL_SQLITE_SINK_FUNCTION, &facts)
}
