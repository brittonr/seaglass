/// Receipt material; raw values are hashed before they leave this module.
#[derive(Debug, Clone)]
struct SqliteReceiptRef<'a> {
    request_ref: String,
    database: &'a str,
    identity: &'a str,
    schema_hash: &'a str,
    row_count: u64,
    byte_count: u64,
    write_mode: Option<&'a str>,
}

fn local_sqlite_hash(value: &str) -> String {
    let hash = blake3::hash(value.as_bytes()).to_hex().to_string();
    hash[..LOCAL_SQLITE_HASH_PREFIX_HEX_CHARS].to_string()
}

/// Endpoint reference carrying only hashed database/table/query identities.
fn local_sqlite_receipt_ref(material: &SqliteReceiptRef<'_>) -> String {
    debug_assert!(!material.database.is_empty());
    debug_assert!(!material.identity.is_empty());
    format!(
        "{};db_hash={};identity_hash={};schema_hash={};rows={};bytes={};write_mode={}",
        material.request_ref,
        local_sqlite_hash(material.database),
        local_sqlite_hash(material.identity),
        material.schema_hash,
        material.row_count,
        material.byte_count,
        material.write_mode.unwrap_or("read"),
    )
}

fn local_sqlite_schema_hash(function: &str, schema: &TableSchema) -> RegistryResult<String> {
    serde_json::to_string(schema)
        .map(|encoded| hash_redacted(&encoded))
        .map_err(|error| local_endpoint_failed(function, error))
}

fn local_sqlite_sink_response(
    request: &SinkRequest,
    plan: &LocalSqliteSinkPlan,
    outcome: &LocalSqliteSinkOutcome,
) -> RegistryResult<SinkResponse> {
    debug_assert_eq!(outcome.rows_written, plan.rows.row_count);
    let mut receipt = local_endpoint_receipt(
        request,
        ExecutionMode::SinkWrite,
        local_sqlite_sink_capabilities(),
        Some(plan.rows.schema_hash.clone()),
        Some(plan.rows.data_hash.clone()),
        Some(plan.rows.schema_hash.clone()),
        Some(plan.rows.data_hash.clone()),
    );
    receipt.endpoint_ref = Some(local_sqlite_receipt_ref(&SqliteReceiptRef {
        request_ref: format!("{}/{}", request.provider, request.endpoint),
        database: &plan.location.relative,
        identity: &plan.table,
        schema_hash: &plan.rows.schema_hash,
        row_count: outcome.rows_written,
        byte_count: plan.rows.byte_count,
        write_mode: Some(plan.write_mode.as_str()),
    }));
    receipt.transaction_ref = Some(format!(
        "sqlite-tx:{}",
        local_sqlite_hash(&format!(
            "{}:{}:{}:{}",
            plan.location.relative,
            plan.table,
            plan.write_mode.as_str(),
            plan.rows.data_hash
        ))
    ));
    Ok(SinkResponse { receipt })
}
