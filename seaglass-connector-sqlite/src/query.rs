/// What a source request reads: one table (optionally projected) or one SELECT.
#[derive(Debug, Clone, PartialEq, Eq)]
enum SqliteReadShape {
    Table { table: String, columns: Vec<String> },
    Query { sql: String },
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "owned-string dereference and diagnostic formatting are not const-compatible"
    )
)]
impl SqliteReadShape {
    /// Raw identity hashed into receipts: the table name or the query text.
    fn identity(&self) -> &str {
        match self {
            Self::Table { table, .. } => table,
            Self::Query { sql } => sql,
        }
    }

    /// Owner named in type-mapping diagnostics.
    fn diagnostic_owner(&self) -> String {
        match self {
            Self::Table { table, .. } => format!("table {table}"),
            Self::Query { .. } => "query result".to_string(),
        }
    }
}

#[derive(Debug, Clone)]
struct LocalSqliteSourcePlan {
    location: SqliteDatabaseLocation,
    shape: SqliteReadShape,
    text_columns: Vec<String>,
    limits: AbiLimits,
}

fn local_sqlite_read_shape(
    params: &std::collections::BTreeMap<String, AbiValue>,
) -> RegistryResult<SqliteReadShape> {
    let columns = string_list_param(
        LOCAL_SQLITE_SOURCE_FUNCTION,
        params,
        LOCAL_SQLITE_COLUMNS_PARAM,
    )?;
    debug_assert!(columns.len() <= LOCAL_SQLITE_MAX_COLUMNS);
    debug_assert!(columns.iter().all(|column| !column.is_empty()));
    match (
        string_param(params, LOCAL_SQLITE_TABLE_PARAM),
        string_param(params, LOCAL_SQLITE_QUERY_PARAM),
    ) {
        (Some(table), None) => {
            validate_sqlite_identifier(
                LOCAL_SQLITE_SOURCE_FUNCTION,
                SqliteIdentifier {
                    label: "table",
                    value: table,
                },
            )?;
            Ok(SqliteReadShape::Table {
                table: table.to_string(),
                columns,
            })
        }
        (None, Some(query)) if columns.is_empty() => Ok(SqliteReadShape::Query {
            sql: validate_sqlite_read_query(query)?,
        }),
        (None, Some(_)) => Err(local_endpoint_denied(
            LOCAL_SQLITE_SOURCE_FUNCTION,
            "columns applies to table reads only; project inside the query instead",
        )),
        (Some(_), Some(_)) => Err(local_endpoint_denied(
            LOCAL_SQLITE_SOURCE_FUNCTION,
            "provide either table or query, not both",
        )),
        (None, None) => Err(local_endpoint_failed(
            LOCAL_SQLITE_SOURCE_FUNCTION,
            "missing required table or query parameter",
        )),
    }
}

/// Keywords that mutate, reconfigure, or reach outside the approved file.
///
/// `replace` stays allowed because it is also the `replace()` string function;
/// `WITH ... REPLACE INTO` is refused by the prepared-statement read-only check.
const LOCAL_SQLITE_FORBIDDEN_QUERY_WORDS: &[&str] = &[
    "attach",
    "detach",
    "pragma",
    "load_extension",
    "insert",
    "update",
    "delete",
    "create",
    "drop",
    "alter",
    "vacuum",
    "reindex",
    "analyze",
    "begin",
    "commit",
    "rollback",
    "savepoint",
    "release",
];

/// Refuse anything but one read-only SELECT before SQLite sees the text.
///
/// The textual gate is the first of three layers: the connection also sets
/// `SQLITE_LIMIT_ATTACHED` to zero and the prepared statement must report
/// `sqlite3_stmt_readonly`.
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "string trimming, lowercasing, and owned diagnostics are not const-compatible"
    )
)]
fn validate_sqlite_read_query(query: &str) -> RegistryResult<String> {
    let trimmed = query.trim();
    let lowered = trimmed.to_ascii_lowercase();
    let first_word = sqlite_query_words(&lowered).next().unwrap_or_default();
    let has_read_prefix = first_word == "select" || first_word == "with";
    let has_forbidden_word = sqlite_query_words(&lowered).any(|word| {
        LOCAL_SQLITE_FORBIDDEN_QUERY_WORDS.contains(&word) || word.starts_with("pragma_")
    });
    let is_denied = trimmed.is_empty() || trimmed.contains(';') || !has_read_prefix;
    if is_denied || has_forbidden_word {
        return Err(local_endpoint_denied(
            LOCAL_SQLITE_SOURCE_FUNCTION,
            "query must be one read-only SELECT without ATTACH, PRAGMA, load_extension, or mutation keywords",
        ));
    }
    Ok(trimmed.to_string())
}

/// Split SQL text into identifier-shaped words (letters, digits, underscore).
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "string splitting returns a non-const iterator adapter"
    )
)]
fn sqlite_query_words(lowered: &str) -> impl Iterator<Item = &str> {
    lowered
        .split(|character: char| character != '_' && !character.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
}
