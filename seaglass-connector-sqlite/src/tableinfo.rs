// Table metadata and deterministic SQL for SQLite table reads.

/// Table metadata needed to plan a deterministic table read.
#[derive(Debug, Clone)]
struct SqliteTableInfo {
    name: String,
    columns: Vec<SqliteTableColumn>,
    without_rowid: bool,
}

#[derive(Debug, Clone)]
struct SqliteTableColumn {
    name: String,
    primary_key_position: i64,
}

const LOCAL_SQLITE_ROWID_ALIASES: &[&str] = &["rowid", "_rowid_", "oid"];

fn local_sqlite_table_info(
    connection: &rusqlite::Connection,
    table: &str,
) -> RegistryResult<SqliteTableInfo> {
    debug_assert!(!table.is_empty());
    debug_assert!(connection.is_autocommit());
    let found: Option<(String, String)> = connection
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
        .map_err(|error| local_endpoint_failed(LOCAL_SQLITE_SOURCE_FUNCTION, error))?;
    let Some((name, create_sql)) = found else {
        return Err(local_endpoint_failed(
            LOCAL_SQLITE_SOURCE_FUNCTION,
            format!("unknown SQLite table {table}"),
        ));
    };
    if create_sql
        .trim_start()
        .to_ascii_lowercase()
        .starts_with("create virtual")
    {
        return Err(local_endpoint_denied(
            LOCAL_SQLITE_SOURCE_FUNCTION,
            "virtual tables are not supported",
        ));
    }
    let columns = local_sqlite_table_columns(connection, &name)?;
    let is_without_rowid: bool = connection
        .query_row(
            "SELECT wr FROM pragma_table_list WHERE schema = 'main' AND name = ?1",
            [&name],
            |row| row.get(0),
        )
        .map_err(|error| local_endpoint_failed(LOCAL_SQLITE_SOURCE_FUNCTION, error))?;
    Ok(SqliteTableInfo {
        name,
        columns,
        without_rowid: is_without_rowid,
    })
}

/// Visible columns in declaration order; hidden virtual-table columns are skipped.
fn local_sqlite_table_columns(
    connection: &rusqlite::Connection,
    table: &str,
) -> RegistryResult<Vec<SqliteTableColumn>> {
    let mut statement = connection
        .prepare("SELECT name, pk FROM pragma_table_xinfo(?1) WHERE hidden <> 1 ORDER BY cid")
        .map_err(|error| local_endpoint_failed(LOCAL_SQLITE_SOURCE_FUNCTION, error))?;
    let columns = statement
        .query_map([table], |row| {
            Ok(SqliteTableColumn {
                name: row.get(0)?,
                primary_key_position: row.get(1)?,
            })
        })
        .and_then(Iterator::collect::<rusqlite::Result<Vec<_>>>)
        .map_err(|error| local_endpoint_failed(LOCAL_SQLITE_SOURCE_FUNCTION, error))?;
    Ok(columns)
}

impl SqliteTableInfo {
    /// Resolve a requested projection against declared columns, keeping request order.
    fn projection(&self, requested: &[String]) -> RegistryResult<Vec<String>> {
        if requested.is_empty() {
            return Ok(self.columns.iter().map(|column| column.name.clone()).collect());
        }
        requested
            .iter()
            .map(|name| {
                self.columns
                    .iter()
                    .find(|column| column.name.eq_ignore_ascii_case(name))
                    .map(|column| column.name.clone())
                    .ok_or_else(|| {
                        local_endpoint_failed(
                            LOCAL_SQLITE_SOURCE_FUNCTION,
                            format!("SQLite table {} has no column {name}", self.name),
                        )
                    })
            })
            .collect()
    }

    /// Order by rowid (or the primary key for WITHOUT ROWID tables) so a table
    /// read returns table order even when SQLite picks a covering index.
    fn order_by(&self) -> RegistryResult<String> {
        if self.without_rowid {
            let mut keys: Vec<&SqliteTableColumn> = self
                .columns
                .iter()
                .filter(|column| column.primary_key_position > 0)
                .collect();
            keys.sort_by_key(|column| column.primary_key_position);
            return Ok(keys
                .iter()
                .map(|column| quote_sqlite_identifier(&column.name))
                .collect::<Vec<_>>()
                .join(", "));
        }
        LOCAL_SQLITE_ROWID_ALIASES
            .iter()
            .find(|alias| {
                !self
                    .columns
                    .iter()
                    .any(|column| column.name.eq_ignore_ascii_case(alias))
            })
            .map(ToString::to_string)
            .ok_or_else(|| {
                local_endpoint_denied(
                    LOCAL_SQLITE_SOURCE_FUNCTION,
                    "table columns shadow every rowid alias; read it through an ordered query",
                )
            })
    }
}

fn local_sqlite_table_sql(
    connection: &rusqlite::Connection,
    table: &str,
    requested_columns: &[String],
) -> RegistryResult<String> {
    let info = local_sqlite_table_info(connection, table)?;
    let projection = info.projection(requested_columns)?;
    debug_assert!(!projection.is_empty());
    let select_list = projection
        .iter()
        .map(|name| quote_sqlite_identifier(name))
        .collect::<Vec<_>>()
        .join(", ");
    Ok(format!(
        "SELECT {select_list} FROM {} ORDER BY {}",
        quote_sqlite_identifier(&info.name),
        info.order_by()?
    ))
}
