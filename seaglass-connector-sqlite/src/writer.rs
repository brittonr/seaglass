/// Committed sink write facts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LocalSqliteSinkOutcome {
    rows_written: u64,
}

/// Existing destination table: stored name plus visible column affinities.
#[derive(Debug, Clone)]
struct SqliteExistingTable {
    name: String,
    columns: Vec<(String, SqliteAffinity)>,
}

/// Write the whole payload in one IMMEDIATE transaction, or leave the file as it was.
fn write_local_sqlite_sink(plan: &LocalSqliteSinkPlan) -> RegistryResult<LocalSqliteSinkOutcome> {
    debug_assert!(!plan.table.is_empty());
    debug_assert!(!plan.rows.columns.is_empty());
    let target = plan.location.writable_file(LOCAL_SQLITE_SINK_FUNCTION)?;
    if plan.write_mode == LocalSqliteWriteMode::Append && !target.existed {
        return Err(local_endpoint_failed(
            LOCAL_SQLITE_SINK_FUNCTION,
            "append requires an existing database and table",
        ));
    }
    let result = write_local_sqlite_transaction(&target, plan);
    match (result, target.existed) {
        (Err(error), false) => match remove_created_local_sqlite_database(&target.path) {
            Ok(()) => Err(error),
            Err(cleanup) => Err(local_endpoint_failed(
                LOCAL_SQLITE_SINK_FUNCTION,
                format!("{error}; removing the database file this write created also failed: {cleanup}"),
            )),
        },
        (result, _) => result,
    }
}

fn write_local_sqlite_transaction(
    target: &SqliteWritableFile,
    plan: &LocalSqliteSinkPlan,
) -> RegistryResult<LocalSqliteSinkOutcome> {
    debug_assert!(!plan.table.is_empty());
    debug_assert!(target.path.is_absolute());
    let mut flags =
        rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX;
    if !target.existed {
        flags |= rusqlite::OpenFlags::SQLITE_OPEN_CREATE;
    }
    let mut connection = rusqlite::Connection::open_with_flags(&target.path, flags)
        .map_err(|error| local_endpoint_failed(LOCAL_SQLITE_SINK_FUNCTION, error))?;
    disable_local_sqlite_attach(LOCAL_SQLITE_SINK_FUNCTION, &connection)?;
    let transaction = connection
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|error| local_endpoint_failed(LOCAL_SQLITE_SINK_FUNCTION, error))?;
    let existing = local_sqlite_existing_table(&transaction, &plan.table)?;
    prepare_local_sqlite_destination(&transaction, plan, existing)?;
    let rows_written = insert_local_sqlite_rows(&transaction, plan)?;
    transaction
        .commit()
        .map_err(|error| local_endpoint_failed(LOCAL_SQLITE_SINK_FUNCTION, error))?;
    Ok(LocalSqliteSinkOutcome { rows_written })
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "each write mode must spell out its existing-table behavior"
    )
)]
fn prepare_local_sqlite_destination(
    transaction: &rusqlite::Transaction<'_>,
    plan: &LocalSqliteSinkPlan,
    existing: Option<SqliteExistingTable>,
) -> RegistryResult<()> {
    match (plan.write_mode, existing) {
        (LocalSqliteWriteMode::CreateNew, Some(_)) => Err(local_endpoint_denied(
            LOCAL_SQLITE_SINK_FUNCTION,
            "create_new refuses an existing table; use replace or append",
        )),
        (LocalSqliteWriteMode::CreateNew, None) | (LocalSqliteWriteMode::Replace, None) => {
            create_local_sqlite_table(transaction, &plan.table, &plan.rows)
        }
        (LocalSqliteWriteMode::Replace, Some(table)) => {
            execute_local_sqlite_statement(
                transaction,
                &format!("DROP TABLE {}", quote_sqlite_identifier(&table.name)),
            )?;
            create_local_sqlite_table(transaction, &plan.table, &plan.rows)
        }
        (LocalSqliteWriteMode::Append, None) => Err(local_endpoint_failed(
            LOCAL_SQLITE_SINK_FUNCTION,
            format!("append requires an existing table {}", plan.table),
        )),
        (LocalSqliteWriteMode::Append, Some(table)) => {
            validate_local_sqlite_append_schema(&table, &plan.rows)
        }
    }
}

fn local_sqlite_existing_table(
    transaction: &rusqlite::Transaction<'_>,
    table: &str,
) -> RegistryResult<Option<SqliteExistingTable>> {
    debug_assert!(!table.is_empty());
    debug_assert!(!transaction.is_autocommit());
    let found: Option<(String, String)> = transaction
        .query_row(
            "SELECT name, coalesce(sql, '') FROM sqlite_schema WHERE type = 'table' AND lower(name) = lower(?1)",
            [table],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map(Some)
        .or_else(|error| match error {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            other => Err(other),
        })
        .map_err(|error| local_endpoint_failed(LOCAL_SQLITE_SINK_FUNCTION, error))?;
    let Some((name, create_sql)) = found else {
        return Ok(None);
    };
    if create_sql
        .trim_start()
        .to_ascii_lowercase()
        .starts_with("create virtual")
    {
        return Err(local_endpoint_denied(
            LOCAL_SQLITE_SINK_FUNCTION,
            "virtual tables are not supported",
        ));
    }
    let mut statement = transaction
        .prepare("SELECT name, type FROM pragma_table_xinfo(?1) WHERE hidden = 0 ORDER BY cid")
        .map_err(|error| local_endpoint_failed(LOCAL_SQLITE_SINK_FUNCTION, error))?;
    let columns = statement
        .query_map([&name], |row| {
            let declared: String = row.get(1)?;
            Ok((row.get(0)?, SqliteAffinity::from_declared(Some(&declared))))
        })
        .and_then(Iterator::collect::<rusqlite::Result<Vec<_>>>)
        .map_err(|error| local_endpoint_failed(LOCAL_SQLITE_SINK_FUNCTION, error))?;
    Ok(Some(SqliteExistingTable { name, columns }))
}

fn create_local_sqlite_table(
    transaction: &rusqlite::Transaction<'_>,
    table: &str,
    rows: &SqliteSinkRows,
) -> RegistryResult<()> {
    debug_assert!(!table.is_empty());
    debug_assert!(!rows.columns.is_empty());
    let column_list = rows
        .columns
        .iter()
        .map(|column| {
            format!(
                "{} {}",
                quote_sqlite_identifier(&column.name),
                column.sink_type.declared()
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    execute_local_sqlite_statement(
        transaction,
        &format!(
            "CREATE TABLE {} ({column_list})",
            quote_sqlite_identifier(table)
        ),
    )
}

/// Append needs the same columns in the same order with affinities that keep values unchanged.
fn validate_local_sqlite_append_schema(
    table: &SqliteExistingTable,
    rows: &SqliteSinkRows,
) -> RegistryResult<()> {
    debug_assert!(!table.name.is_empty());
    debug_assert!(!rows.columns.is_empty());
    if table.columns.len() != rows.columns.len() {
        return Err(local_endpoint_denied(
            LOCAL_SQLITE_SINK_FUNCTION,
            format!(
                "append requires a compatible schema: table {} has {} columns, payload has {}",
                table.name,
                table.columns.len(),
                rows.columns.len()
            ),
        ));
    }
    for ((existing_name, affinity), column) in table.columns.iter().zip(&rows.columns) {
        let is_compatible = existing_name.eq_ignore_ascii_case(&column.name)
            && column.sink_type.accepts_affinity(*affinity);
        if !is_compatible {
            return Err(local_endpoint_denied(
                LOCAL_SQLITE_SINK_FUNCTION,
                format!(
                    "append requires a compatible schema: table column {existing_name} ({}) does not accept payload column {} ({})",
                    affinity.label(),
                    column.name,
                    column.sink_type.declared()
                ),
            ));
        }
    }
    Ok(())
}

fn insert_local_sqlite_rows(
    transaction: &rusqlite::Transaction<'_>,
    plan: &LocalSqliteSinkPlan,
) -> RegistryResult<u64> {
    let columns = &plan.rows.columns;
    let names = columns
        .iter()
        .map(|column| quote_sqlite_identifier(&column.name))
        .collect::<Vec<_>>()
        .join(", ");
    let placeholders = vec!["?"; columns.len()].join(", ");
    let mut statement = transaction
        .prepare(&format!(
            "INSERT INTO {} ({names}) VALUES ({placeholders})",
            quote_sqlite_identifier(&plan.table)
        ))
        .map_err(|error| local_endpoint_failed(LOCAL_SQLITE_SINK_FUNCTION, error))?;
    let height = columns.first().map_or(0, |column| column.values.len());
    debug_assert_eq!(u64::try_from(height).ok(), Some(plan.rows.row_count));
    for row in 0..height {
        let values = columns.iter().map(|column| &column.values[row]);
        statement
            .execute(rusqlite::params_from_iter(values))
            .map_err(|error| {
                local_endpoint_failed(
                    LOCAL_SQLITE_SINK_FUNCTION,
                    format!(
                        "SQLite sink row {} failed ({error}); the transaction was rolled back",
                        row.saturating_add(1)
                    ),
                )
            })?;
    }
    Ok(plan.rows.row_count)
}

fn execute_local_sqlite_statement(
    transaction: &rusqlite::Transaction<'_>,
    sql: &str,
) -> RegistryResult<()> {
    transaction
        .execute(sql, [])
        .map(|_changed| ())
        .map_err(|error| local_endpoint_failed(LOCAL_SQLITE_SINK_FUNCTION, error))
}

/// Remove a database file this write created before failing.
fn remove_created_local_sqlite_database(path: &std::path::Path) -> RegistryResult<()> {
    let mut journal = path.as_os_str().to_os_string();
    journal.push("-journal");
    for candidate in [path.to_path_buf(), std::path::PathBuf::from(journal)] {
        match std::fs::remove_file(&candidate) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(local_endpoint_failed(LOCAL_SQLITE_SINK_FUNCTION, error)),
        }
    }
    Ok(())
}
