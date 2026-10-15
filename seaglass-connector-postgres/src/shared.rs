#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "the pinned compiler does not support string matching in const functions"
    )
)]
fn postgres_shared_write_mode(write_mode: &str) -> Option<SharedSinkWriteMode> {
    match write_mode {
        POSTGRES_WRITE_APPEND => Some(SharedSinkWriteMode::Append),
        POSTGRES_WRITE_UPSERT => Some(SharedSinkWriteMode::Upsert),
        POSTGRES_WRITE_OVERWRITE => Some(SharedSinkWriteMode::TransactionalCommit),
        _ => None,
    }
}

#[cfg(feature = "postgres-rust-adapter")]
fn validate_postgres_rust_shared_sink_policy(
    target: &PostgresRequestTarget<'_>,
    write: &PostgresWriteShape<'_>,
    rows: &PostgresMaterializedRows,
    timeout_millis: Option<u64>,
) -> RegistryResult<()> {
    let write_mode = postgres_shared_write_mode(write.write_mode).ok_or_else(|| {
        local_endpoint_denied(
            "postgres rust adapter",
            "unsupported shared Postgres write mode",
        )
    })?;
    let facts = SharedSinkPolicyFacts {
        target: SharedSinkTargetFacts {
            kind: SharedSinkTargetKind::Postgres,
            identity: hash_redacted(&format!(
                "{}:{}:{}:{}",
                target.endpoint, target.database, target.schema, write.table
            )),
            authority_ref: Some(hash_sensitive_ref_redacted(target.credential_ref)),
        },
        format: SharedSinkFormat::TableRows,
        write_mode,
        allow_overwrite: write.write_mode == POSTGRES_WRITE_OVERWRITE,
        require_idempotency: false,
        idempotency_key: None,
        supports_retry: false,
        timeout_millis,
        transaction_ref: Some(hash_redacted(write.transaction_mode)),
        bounds: SharedSinkBoundsFacts {
            max_rows: Some(rows.row_count),
            max_bytes: None,
        },
        accepted_schema_columns: rows
            .schema
            .fields
            .iter()
            .map(|field| field.name.clone())
            .collect(),
        redaction_fields: vec![
            POSTGRES_ENDPOINT_PARAM.to_string(),
            POSTGRES_CREDENTIAL_REF_PARAM.to_string(),
        ],
    };
    debug_assert_eq!(facts.target.kind, SharedSinkTargetKind::Postgres);
    debug_assert_eq!(
        facts.accepted_schema_columns.len(),
        rows.schema.fields.len()
    );
    ensure_shared_sink_admitted("postgres rust adapter", &facts)
}

fn validate_postgres_shared_sink_policy(request: &SinkRequest) -> RegistryResult<()> {
    let endpoint = string_param(&request.params, POSTGRES_ENDPOINT_PARAM).unwrap_or_default();
    let database = string_param(&request.params, POSTGRES_DATABASE_PARAM).unwrap_or_default();
    let schema = string_param(&request.params, POSTGRES_SCHEMA_PARAM).unwrap_or_default();
    let table = string_param(&request.params, POSTGRES_TABLE_PARAM).unwrap_or_default();
    let is_authority_missing = endpoint.trim().is_empty() || database.trim().is_empty();
    let is_location_missing = schema.trim().is_empty() || table.trim().is_empty();
    let target_identity = if is_authority_missing || is_location_missing {
        String::new()
    } else {
        hash_redacted(&format!("{endpoint}:{database}:{schema}:{table}"))
    };
    let authority_ref = string_param(&request.params, POSTGRES_CREDENTIAL_REF_PARAM)
        .map(hash_sensitive_ref_redacted);
    let requested_write_mode = string_param(&request.params, POSTGRES_WRITE_MODE_PARAM);
    let write_mode = requested_write_mode
        .and_then(postgres_shared_write_mode)
        .unwrap_or(SharedSinkWriteMode::Append);
    let idempotency_key = string_param(&request.params, POSTGRES_IDEMPOTENCY_KEY_PARAM);
    let transaction_ref =
        string_param(&request.params, POSTGRES_TRANSACTION_MODE_PARAM).map(hash_redacted);
    let accepted_schema_columns = if request.input.schema_hash.trim().is_empty() {
        Vec::new()
    } else {
        vec![request.input.schema_hash.clone()]
    };
    let facts = SharedSinkPolicyFacts {
        target: SharedSinkTargetFacts {
            kind: SharedSinkTargetKind::Postgres,
            identity: target_identity,
            authority_ref,
        },
        format: SharedSinkFormat::TableRows,
        write_mode,
        allow_overwrite: requested_write_mode == Some(POSTGRES_WRITE_OVERWRITE),
        require_idempotency: true,
        idempotency_key: idempotency_key.map(hash_redacted),
        supports_retry: true,
        timeout_millis: Some(POSTGRES_SHARED_POLICY_TIMEOUT_MILLIS),
        transaction_ref,
        bounds: SharedSinkBoundsFacts {
            max_rows: request.input.row_count,
            max_bytes: Some(request.input.byte_count),
        },
        accepted_schema_columns,
        redaction_fields: vec![
            POSTGRES_ENDPOINT_PARAM.to_string(),
            POSTGRES_CREDENTIAL_REF_PARAM.to_string(),
        ],
    };
    debug_assert!(facts.require_idempotency);
    debug_assert_eq!(facts.target.kind, SharedSinkTargetKind::Postgres);
    ensure_shared_sink_admitted("postgres sink", &facts)
}
