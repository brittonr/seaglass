fn postgres_artifact_ref(
    target: &PostgresRequestTarget<'_>,
    read: &PostgresReadShape<'_>,
) -> String {
    let identity = match read {
        PostgresReadShape::Table { table } => format!("table={}", hash_redacted(table)),
        PostgresReadShape::Query { query_hash, .. } => format!("query_hash={query_hash}"),
    };
    format!(
        "postgres://endpoint_hash={}/database_hash={}/schema_hash={}/{identity}",
        hash_redacted(target.endpoint),
        hash_redacted(target.database),
        hash_redacted(target.schema),
    )
}

fn postgres_read_receipt_ref(read: Option<&PostgresReadShape<'_>>) -> String {
    read.map(|shape| match shape {
        PostgresReadShape::Table { table } => {
            format!("read_table_hash={}", hash_redacted(table))
        }
        PostgresReadShape::Query { query_hash, .. } => format!("read_query_hash={query_hash}"),
    })
    .unwrap_or_else(|| "read=none".to_string())
}

fn postgres_incremental_receipt_ref(incremental: Option<&PostgresIncrementalShape<'_>>) -> String {
    incremental
        .map(|shape| match shape {
            PostgresIncrementalShape::FullSnapshot => "incremental=full_snapshot".to_string(),
            PostgresIncrementalShape::CursorWindow { cursor, start, end } => format!(
                "incremental=cursor_window;cursor_hash={};order={};page_size={};max_pages={};policy_version_hash={};start_hash={};end_hash={}",
                hash_redacted(cursor.cursor_column),
                cursor.ordering,
                cursor.page_rows,
                cursor.max_pages,
                hash_redacted(cursor.policy_version),
                hash_redacted(start),
                hash_redacted(end),
            ),
            PostgresIncrementalShape::BookmarkResume {
                cursor,
                bookmark_hash,
            } => format!(
                "incremental=bookmark_resume;cursor_hash={};order={};page_size={};max_pages={};policy_version_hash={};bookmark_hash={bookmark_hash}",
                hash_redacted(cursor.cursor_column),
                cursor.ordering,
                cursor.page_rows,
                cursor.max_pages,
                hash_redacted(cursor.policy_version),
            ),
        })
        .unwrap_or_else(|| "incremental=none".to_string())
}

fn postgres_conflict_receipt_ref(conflict: Option<&PostgresConflictShape<'_>>) -> String {
    conflict
        .map(|conflict| {
            format!(
                "conflict_target_hash={};conflict_action={};key_hash={};update_hash={}",
                hash_redacted(conflict.target),
                conflict.action,
                hash_redacted(&conflict.key_columns.join(",")),
                hash_redacted(&conflict.update_columns.join(",")),
            )
        })
        .unwrap_or_else(|| "conflict=none".to_string())
}

fn postgres_write_receipt_ref(write: Option<&PostgresWriteShape<'_>>) -> String {
    write
        .map(|shape| {
            format!(
                "write_table_hash={};write_mode={};conflict_policy={};transaction_mode={};{}",
                hash_redacted(shape.table),
                shape.write_mode,
                shape.conflict_policy,
                shape.transaction_mode,
                postgres_conflict_receipt_ref(shape.conflict.as_ref()),
            )
        })
        .unwrap_or_else(|| "write=none".to_string())
}

struct PostgresReceiptFacts<'a, 'data> {
    target: &'a PostgresRequestTarget<'data>,
    read: Option<&'a PostgresReadShape<'data>>,
    write: Option<&'a PostgresWriteShape<'data>>,
    incremental: Option<&'a PostgresIncrementalShape<'data>>,
    transaction_ref: Option<&'a str>,
    input_data_hash: Option<&'a str>,
    byte_count: u64,
    row_count: Option<u64>,
}

fn postgres_receipt_endpoint_ref(facts: PostgresReceiptFacts<'_, '_>) -> String {
    let read_ref = postgres_read_receipt_ref(facts.read);
    let write_ref = postgres_write_receipt_ref(facts.write);
    let incremental_ref = postgres_incremental_receipt_ref(facts.incremental);
    debug_assert!(!facts.target.endpoint.is_empty());
    debug_assert!(!facts.target.database.is_empty());
    format!(
        "postgres;endpoint_hash={};database_hash={};schema_hash={};tls_mode={};{};{};{};transaction_hash={};input_hash={};bytes={};rows={}",
        hash_redacted(facts.target.endpoint),
        hash_redacted(facts.target.database),
        hash_redacted(facts.target.schema),
        facts.target.tls_mode,
        read_ref,
        write_ref,
        incremental_ref,
        facts
            .transaction_ref
            .map(hash_redacted)
            .unwrap_or_else(|| "none".to_string()),
        facts
            .input_data_hash
            .map(hash_redacted)
            .unwrap_or_else(|| "none".to_string()),
        facts.byte_count,
        facts
            .row_count
            .map(|rows| rows.to_string())
            .unwrap_or_else(|| "unknown".to_string()),
    )
}
