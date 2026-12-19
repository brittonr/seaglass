/// Cursor column types whose window bounds the Rust adapter compares in the
/// column's own type. Each bound is bound as text and cast server-side with
/// `$n::text::<type>`, so the comparison follows the column's value order, not
/// the text collation. Other cursor column types are refused.
#[cfg(feature = "postgres-rust-adapter")]
const POSTGRES_CURSOR_BOUND_TYPES: [(postgres::types::Type, &str); 9] = [
    (postgres::types::Type::INT2, "smallint"),
    (postgres::types::Type::INT4, "integer"),
    (postgres::types::Type::INT8, "bigint"),
    (postgres::types::Type::NUMERIC, "numeric"),
    (postgres::types::Type::DATE, "date"),
    (postgres::types::Type::TIMESTAMP, "timestamp"),
    (postgres::types::Type::TIMESTAMPTZ, "timestamptz"),
    (postgres::types::Type::TEXT, "text"),
    (postgres::types::Type::VARCHAR, "varchar"),
];

/// Map the server-described cursor column type to the SQL type the window
/// bounds are cast to, refusing types without a supported bound comparison.
#[cfg(feature = "postgres-rust-adapter")]
fn postgres_cursor_bound_type(column_type: &postgres::types::Type) -> RegistryResult<&'static str> {
    POSTGRES_CURSOR_BOUND_TYPES
        .iter()
        .find(|(supported, _)| supported == column_type)
        .map(|(_, sql_type)| *sql_type)
        .ok_or_else(|| {
            local_endpoint_denied(
                "postgres rust adapter",
                "Postgres cursor column type is not supported for typed window bounds",
            )
        })
}

/// The approved source statement and its quoted cursor column.
#[cfg(feature = "postgres-rust-adapter")]
#[derive(Debug, Clone, Copy)]
struct PostgresCursorSource<'a> {
    base_sql: &'a str,
    cursor_ident: &'a str,
}

/// Statement that describes the cursor column of the approved source so the
/// adapter learns its server-side type without reading rows.
#[cfg(feature = "postgres-rust-adapter")]
fn postgres_cursor_describe_sql(source: &PostgresCursorSource<'_>) -> String {
    let PostgresCursorSource {
        base_sql,
        cursor_ident,
    } = source;
    format!("SELECT {cursor_ident} FROM ({base_sql}) AS seaglass_source")
}

/// Inputs for the bounded cursor-window count statement.
#[cfg(feature = "postgres-rust-adapter")]
struct PostgresCursorWindowSql<'a> {
    source: PostgresCursorSource<'a>,
    bound_type: &'static str,
    row_window: u64,
}

/// Count the rows in `[start, end)` compared in the cursor column's type, reading
/// at most one row past `row_window` so a truncated window is detectable.
/// Parameters: `$1` = start bound text, `$2` = end bound text.
#[cfg(feature = "postgres-rust-adapter")]
fn postgres_cursor_window_sql(window: &PostgresCursorWindowSql<'_>) -> RegistryResult<String> {
    let probe_rows = window.row_window.checked_add(1).ok_or_else(|| {
        local_endpoint_denied(
            "postgres rust adapter",
            "Postgres cursor row window overflowed",
        )
    })?;
    let PostgresCursorSource {
        base_sql,
        cursor_ident,
    } = window.source;
    let bound_type = window.bound_type;
    Ok(format!(
        "SELECT count(*)::bigint FROM (SELECT 1 FROM ({base_sql}) AS seaglass_source WHERE {cursor_ident} >= $1::text::{bound_type} AND {cursor_ident} < $2::text::{bound_type} LIMIT {probe_rows}) AS seaglass_page"
    ))
}

/// Accept a probed window row count only when the whole window fits in
/// `row_window`; a larger window is refused so no bookmark advances past rows
/// that were never read.
#[cfg(feature = "postgres-rust-adapter")]
fn postgres_cursor_window_row_count(probed_rows: i64, row_window: u64) -> RegistryResult<u64> {
    let row_count = u64::try_from(probed_rows).map_err(|_| {
        local_endpoint_failed("postgres rust adapter", "Postgres row count was negative")
    })?;
    if row_count > row_window {
        return Err(local_endpoint_denied(
            "postgres rust adapter",
            "Postgres cursor window holds more rows than the approved row window; narrow the window bounds",
        ));
    }
    Ok(row_count)
}
