/// Receipt material; raw endpoint, database, table, and query values are hashed here.
#[derive(Debug, Clone)]
struct MysqlReceiptFacts<'a> {
    target: &'a MysqlRequestTarget<'a>,
    /// Already-hashed table or query identity.
    identity: String,
    schema_hash: &'a str,
    row_count: u64,
    byte_count: u64,
    write_mode: Option<MysqlWriteMode>,
}

fn mysql_receipt_ref(facts: &MysqlReceiptFacts<'_>) -> String {
    debug_assert!(!facts.target.endpoint.is_empty());
    debug_assert!(!facts.identity.is_empty());
    format!(
        "mysql;endpoint_hash={};database_hash={};{};tls_mode={};schema_hash={};rows={};bytes={};write_mode={}",
        hash_redacted(facts.target.endpoint),
        hash_redacted(facts.target.database),
        facts.identity,
        facts.target.tls_mode,
        facts.schema_hash,
        facts.row_count,
        facts.byte_count,
        facts.write_mode.map_or("read", MysqlWriteMode::as_str),
    )
}

fn mysql_schema_hash(function: &str, schema: &TableSchema) -> RegistryResult<String> {
    serde_json::to_string(schema)
        .map(|encoded| hash_redacted(&encoded))
        .map_err(|error| local_endpoint_failed(function, error))
}

fn mysql_sink_response(
    request: &SinkRequest,
    plan: &MysqlSinkPlan,
    rows_written: u64,
) -> RegistryResult<SinkResponse> {
    if rows_written != plan.rows.row_count {
        return Err(local_endpoint_failed(
            MYSQL_SINK_FUNCTION,
            format!(
                "MySQL client reported {rows_written} committed rows for a {}-row payload",
                plan.rows.row_count
            ),
        ));
    }
    let target = plan.target.as_request();
    let mut receipt = local_endpoint_receipt(
        request,
        ExecutionMode::SinkWrite,
        mysql_sink_capabilities(),
        Some(plan.rows.schema_hash.clone()),
        Some(plan.rows.data_hash.clone()),
        Some(plan.rows.schema_hash.clone()),
        Some(plan.rows.data_hash.clone()),
    );
    receipt.endpoint_ref = Some(mysql_receipt_ref(&MysqlReceiptFacts {
        target: &target,
        identity: format!("table_hash={}", hash_redacted(&plan.table)),
        schema_hash: &plan.rows.schema_hash,
        row_count: rows_written,
        byte_count: plan.rows.byte_count,
        write_mode: Some(plan.write_mode),
    }));
    receipt.credential_ref_hash = Some(hash_sensitive_ref_redacted(target.credential_ref));
    receipt.transaction_ref = Some(format!(
        "mysql-tx:{}",
        hash_redacted(&format!(
            "{}:{}:{}:{}:{}",
            target.endpoint,
            target.database,
            plan.table,
            plan.write_mode.as_str(),
            plan.rows.data_hash
        ))
    ));
    debug_assert_eq!(rows_written, plan.rows.row_count);
    Ok(SinkResponse { receipt })
}
