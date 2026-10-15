const MAX_DUCKDB_RESULT_ROWS: usize = 1_000_000;
const UNIX_EPOCH_YEAR: i32 = 1970;
const UNIX_EPOCH_MONTH: u32 = 1;
const UNIX_EPOCH_DAY: u32 = 1;

/// Executes SQL in DuckDB and renders every cell as a string under the same
/// canonical form the engine rail uses.
fn run_duckdb_grid(connection: &duckdb::Connection, sql: &str) -> Result<Grid, String> {
    let mut statement = connection
        .prepare(sql)
        .map_err(|error| format!("duckdb prepare: {error}"))?;
    let mut rows = statement
        .query([])
        .map_err(|error| format!("duckdb query: {error}"))?;
    let (column_count, headers) = match rows.as_ref() {
        Some(executed) => (executed.column_count(), executed.column_names()),
        None => (0, Vec::new()),
    };
    let mut rendered = Vec::new();
    for row_index in 0..=MAX_DUCKDB_RESULT_ROWS {
        let Some(row) = rows
            .next()
            .map_err(|error| format!("duckdb row: {error}"))?
        else {
            break;
        };
        if row_index == MAX_DUCKDB_RESULT_ROWS {
            return Err(format!(
                "DuckDB result exceeds the {MAX_DUCKDB_RESULT_ROWS}-row test limit"
            ));
        }
        let mut cells = Vec::with_capacity(column_count);
        for index in 0..column_count {
            let value = row
                .get_ref(index)
                .map_err(|error| format!("duckdb cell {index}: {error}"))?;
            cells.push(value_ref_to_string(value));
        }
        rendered.push(cells);
    }
    Ok(Grid {
        headers,
        rows: rendered,
    })
}

/// Renders one DuckDB value as a string mirroring the engine's
/// `anyvalue_to_string` surface.
fn value_ref_to_string(value: duckdb::types::ValueRef<'_>) -> String {
    match value {
        duckdb::types::ValueRef::Null => "null".to_string(),
        duckdb::types::ValueRef::Boolean(flag) => flag.to_string(),
        duckdb::types::ValueRef::TinyInt(number) => number.to_string(),
        duckdb::types::ValueRef::SmallInt(number) => number.to_string(),
        duckdb::types::ValueRef::Int(number) => number.to_string(),
        duckdb::types::ValueRef::BigInt(number) => number.to_string(),
        duckdb::types::ValueRef::HugeInt(number) => number.to_string(),
        duckdb::types::ValueRef::UHugeInt(number) => number.to_string(),
        duckdb::types::ValueRef::UTinyInt(number) => number.to_string(),
        duckdb::types::ValueRef::USmallInt(number) => number.to_string(),
        duckdb::types::ValueRef::UInt(number) => number.to_string(),
        duckdb::types::ValueRef::UBigInt(number) => number.to_string(),
        duckdb::types::ValueRef::Float(number) => number.to_string(),
        duckdb::types::ValueRef::Double(number) => number.to_string(),
        duckdb::types::ValueRef::Decimal(decimal) => decimal.to_string(),
        duckdb::types::ValueRef::Text(bytes) => String::from_utf8_lossy(bytes).into_owned(),
        duckdb::types::ValueRef::Blob(bytes) => bytes.iter().map(u8_to_hex).collect::<String>(),
        duckdb::types::ValueRef::Date32(days) => epoch_days_to_date(days),
        duckdb::types::ValueRef::Time64(unit, value) => format_time_unit(unit, value),
        duckdb::types::ValueRef::Timestamp(unit, value) => format_time_unit(unit, value),
        other => format!("{other:?}"),
    }
}

fn u8_to_hex(byte: &u8) -> String {
    format!("{byte:02x}")
}

/// Renders days-since-epoch as a `YYYY-MM-DD` date.
fn epoch_days_to_date(days: i32) -> String {
    let Some(epoch) =
        chrono::NaiveDate::from_ymd_opt(UNIX_EPOCH_YEAR, UNIX_EPOCH_MONTH, UNIX_EPOCH_DAY)
    else {
        return format!("{days}");
    };
    match epoch.checked_add_signed(chrono::Duration::days(i64::from(days))) {
        Some(date) => date.format("%Y-%m-%d").to_string(),
        None => format!("{days}"),
    }
}

/// Renders a DuckDB time or timestamp unit tuple in the engine's canonical
/// date surface: a whole-day timestamp renders as `YYYY-MM-DD` (matching the
/// official-answer date tokens), otherwise as a UTC datetime string.
fn format_time_unit(unit: duckdb::types::TimeUnit, value: i64) -> String {
    const MICROS_PER_SECOND: i64 = 1_000_000;
    const MICROS_PER_MILLIS: i64 = 1_000;
    const MICROS_PER_NANO: i64 = 1_000_000;
    let micros = match unit {
        duckdb::types::TimeUnit::Second => value.saturating_mul(MICROS_PER_SECOND),
        duckdb::types::TimeUnit::Millisecond => value.saturating_mul(MICROS_PER_MILLIS),
        duckdb::types::TimeUnit::Microsecond => value,
        duckdb::types::TimeUnit::Nanosecond => value.saturating_div(MICROS_PER_NANO),
    };
    let total_seconds = micros.div_euclid(MICROS_PER_SECOND);
    let remaining_micros = micros.rem_euclid(MICROS_PER_SECOND);
    let Some(date_time) = chrono::DateTime::from_timestamp(total_seconds, 0) else {
        return format!("{value}");
    };
    if remaining_micros == 0 && date_time.time() == chrono::NaiveTime::MIN {
        return date_time.format("%Y-%m-%d").to_string();
    }
    format!(
        "{}:{:06}",
        date_time.format("%Y-%m-%d %H:%M:%S"),
        remaining_micros
    )
}
