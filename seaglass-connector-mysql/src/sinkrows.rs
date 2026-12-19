/// One decoded payload column ready for binding, with its MySQL column type.
#[derive(Debug, Clone)]
struct MysqlSinkColumn {
    name: String,
    declared: &'static str,
    values: Vec<MysqlBindValue>,
}

/// Decoded, validated sink payload; nothing here touches the network.
#[derive(Debug, Clone)]
struct MysqlSinkRows {
    columns: Vec<MysqlSinkColumn>,
    row_count: u64,
    schema_hash: String,
    data_hash: String,
    byte_count: u64,
}

const MYSQL_MIN_SUPPORTED_YEAR: u16 = 1_000;
const MYSQL_MAX_SUPPORTED_YEAR: u16 = 9_999;
const MYSQL_NANOS_PER_MICRO: i64 = 1_000;
const MYSQL_MICROS_PER_MILLI: i64 = 1_000;

fn decode_mysql_sink_payload(
    input: &DataPlanePayload,
    limits: AbiLimits,
) -> RegistryResult<MysqlSinkRows> {
    validate_data_plane_payload(input, limits)
        .map_err(|error| local_endpoint_denied(MYSQL_SINK_FUNCTION, error.message))?;
    if input.format != DataPlaneFormat::Parquet {
        return Err(local_endpoint_denied(MYSQL_SINK_FUNCTION, "MySQL sink payload must be Parquet"));
    }
    if input.schema_hash.trim().is_empty() || input.data_hash.trim().is_empty() {
        return Err(local_endpoint_denied(
            MYSQL_SINK_FUNCTION,
            "MySQL sink payload must carry schema and data hashes",
        ));
    }
    let bytes = input.bytes.as_ref().ok_or_else(|| {
        local_endpoint_failed(MYSQL_SINK_FUNCTION, "MySQL sink requires inline payload bytes")
    })?;
    if blake3::hash(bytes).to_hex().as_str() != input.data_hash {
        return Err(local_endpoint_denied(
            MYSQL_SINK_FUNCTION,
            "MySQL sink payload bytes do not match the declared data hash",
        ));
    }
    let frame = read_mysql_parquet(bytes)?;
    let row_count = u64::try_from(frame.height())
        .map_err(|error| local_endpoint_failed(MYSQL_SINK_FUNCTION, error))?;
    if row_count > limits.max_rows || input.row_count.is_some_and(|rows| rows != row_count) {
        return Err(local_endpoint_denied(
            MYSQL_SINK_FUNCTION,
            "MySQL sink payload rows exceed the limit or differ from the declared row count",
        ));
    }
    let columns = mysql_sink_columns(&frame)?;
    debug_assert!(columns.iter().all(|column| column.values.len() == frame.height()));
    Ok(MysqlSinkRows {
        columns,
        row_count,
        schema_hash: input.schema_hash.clone(),
        data_hash: input.data_hash.clone(),
        byte_count: input.byte_count,
    })
}

fn read_mysql_parquet(bytes: &[u8]) -> RegistryResult<polars::prelude::DataFrame> {
    use polars_io::prelude::SerReader;

    polars_io::prelude::ParquetReader::new(std::io::Cursor::new(bytes))
        .finish()
        .map_err(|error| local_endpoint_failed(MYSQL_SINK_FUNCTION, error))
}

fn mysql_sink_columns(frame: &polars::prelude::DataFrame) -> RegistryResult<Vec<MysqlSinkColumn>> {
    if frame.width() == 0 || frame.width() > MYSQL_MAX_COLUMNS {
        return Err(local_endpoint_denied(
            MYSQL_SINK_FUNCTION,
            "MySQL sink payload must have between 1 and 256 columns",
        ));
    }
    let columns = frame
        .columns()
        .iter()
        .map(|column| {
            let name = column.name().to_string();
            validate_mysql_identifier(
                MYSQL_SINK_FUNCTION,
                MysqlIdentifier { label: "payload column", value: &name },
            )?;
            mysql_sink_column(name, column.as_materialized_series())
        })
        .collect::<RegistryResult<Vec<MysqlSinkColumn>>>()?;
    let has_repeat = columns.iter().enumerate().any(|(index, column)| {
        columns[..index]
            .iter()
            .any(|earlier| earlier.name.eq_ignore_ascii_case(&column.name))
    });
    if has_repeat {
        return Err(local_endpoint_denied(
            MYSQL_SINK_FUNCTION,
            "MySQL sink payload repeats a column name (MySQL compares names case-insensitively)",
        ));
    }
    debug_assert_eq!(columns.len(), frame.width());
    Ok(columns)
}

fn sink_polars<T>(result: polars::prelude::PolarsResult<T>) -> RegistryResult<T> {
    result.map_err(|error| local_endpoint_failed(MYSQL_SINK_FUNCTION, error))
}

fn mysql_sink_values<T>(
    values: impl Iterator<Item = Option<T>>,
    convert: impl Fn(usize, T) -> RegistryResult<MysqlBindValue>,
) -> RegistryResult<Vec<MysqlBindValue>> {
    values
        .enumerate()
        .map(|(row, value)| value.map_or(Ok(MysqlBindValue::Null), |value| convert(row, value)))
        .collect()
}

/// Refusal naming the column and the first offending row.
fn mysql_sink_refusal(name: &str, row: usize, reason: &str) -> TransformRegistryError {
    local_endpoint_denied(
        MYSQL_SINK_FUNCTION,
        format!("MySQL sink column {name} row {} {reason}", row.saturating_add(1)),
    )
}

/// Map one Polars column to bind values; unsupported types are refused, never cast.
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "the Polars dtype match lists every accepted type and refuses the rest"
    )
)]
fn mysql_sink_column(name: String, series: &polars::prelude::Series) -> RegistryResult<MysqlSinkColumn> {
    use polars::prelude::{DataType, TimeUnit};

    debug_assert!(!name.is_empty());
    debug_assert_eq!(series.name().as_str(), name);
    let (declared, values) = match series.dtype() {
        DataType::Boolean => (
            "BOOLEAN",
            mysql_sink_values(sink_polars(series.bool())?.iter(), |_, value| {
                Ok(MysqlBindValue::Int(i64::from(value)))
            })?,
        ),
        DataType::Int8 | DataType::Int16 | DataType::Int32 | DataType::Int64 | DataType::UInt8
        | DataType::UInt16 | DataType::UInt32 => {
            let widened = sink_polars(series.strict_cast(&DataType::Int64))?;
            ("BIGINT", mysql_sink_values(sink_polars(widened.i64())?.iter(), |_, value| Ok(MysqlBindValue::Int(value)))?)
        }
        DataType::UInt64 => (
            "BIGINT UNSIGNED",
            mysql_sink_values(sink_polars(series.u64())?.iter(), |_, value| Ok(MysqlBindValue::UInt(value)))?,
        ),
        DataType::Float32 | DataType::Float64 => {
            let widened = sink_polars(series.strict_cast(&DataType::Float64))?;
            ("DOUBLE", mysql_sink_values(sink_polars(widened.f64())?.iter(), |row, value| {
                if value.is_finite() {
                    Ok(MysqlBindValue::Double(value))
                } else {
                    Err(mysql_sink_refusal(&name, row, "is NaN or infinite, which MySQL cannot store"))
                }
            })?)
        }
        DataType::String => (
            "LONGTEXT",
            mysql_sink_values(sink_polars(series.str())?.iter(), |_, value| {
                Ok(MysqlBindValue::Bytes(value.as_bytes().to_vec()))
            })?,
        ),
        DataType::Binary => (
            "LONGBLOB",
            mysql_sink_values(sink_polars(series.binary())?.iter(), |_, value| {
                Ok(MysqlBindValue::Bytes(value.to_vec()))
            })?,
        ),
        DataType::Date => (
            "DATE",
            mysql_sink_values(sink_polars(series.date())?.physical().iter(), |row, days| {
                let micros = i64::from(days)
                    .checked_mul(MYSQL_SECONDS_PER_DAY * MYSQL_MICROS_PER_SECOND)
                    .ok_or_else(|| mysql_sink_refusal(&name, row, "is outside the MySQL year range 1000-9999"))?;
                mysql_bind_calendar(&name, row, micros)
            })?,
        ),
        DataType::Datetime(unit, None) => {
            let unit = *unit;
            ("DATETIME(6)", mysql_sink_values(sink_polars(series.datetime())?.physical().iter(), |row, value| {
                let micros = match unit {
                    TimeUnit::Microseconds => Some(value),
                    TimeUnit::Milliseconds => value.checked_mul(MYSQL_MICROS_PER_MILLI),
                    TimeUnit::Nanoseconds => (value % MYSQL_NANOS_PER_MICRO == 0).then_some(value / MYSQL_NANOS_PER_MICRO),
                };
                let micros = micros.ok_or_else(|| {
                    mysql_sink_refusal(&name, row, "has sub-microsecond precision or overflows DATETIME(6)")
                })?;
                mysql_bind_calendar(&name, row, micros)
            })?)
        }
        other => {
            return Err(local_endpoint_denied(
                MYSQL_SINK_FUNCTION,
                format!(
                    "MySQL sink column {name} has type {other}; cast it to String, Int64, UInt64, Float64, Boolean, Binary, Date, or a time-zone-free Datetime first"
                ),
            ))
        }
    };
    Ok(MysqlSinkColumn { name, declared, values })
}

/// Calendar fields for microseconds since the epoch; years outside 1000..=9999 are refused.
fn mysql_bind_calendar(name: &str, row: usize, micros: i64) -> RegistryResult<MysqlBindValue> {
    let micros_per_day = MYSQL_SECONDS_PER_DAY * MYSQL_MICROS_PER_SECOND;
    let days = micros.div_euclid(micros_per_day);
    let micros_of_day = micros.rem_euclid(micros_per_day);
    let (year, month, day) = mysql_civil_from_days(days);
    let in_range = u16::try_from(year)
        .ok()
        .filter(|year| (MYSQL_MIN_SUPPORTED_YEAR..=MYSQL_MAX_SUPPORTED_YEAR).contains(year));
    let year = in_range.ok_or_else(|| mysql_sink_refusal(name, row, "is outside the MySQL year range 1000-9999"))?;
    let seconds_of_day = micros_of_day / MYSQL_MICROS_PER_SECOND;
    let narrow = |value: i64| u8::try_from(value).map_err(|error| local_endpoint_failed(MYSQL_SINK_FUNCTION, error));
    Ok(MysqlBindValue::Calendar(MysqlCalendarValue {
        year,
        month: narrow(month)?,
        day: narrow(day)?,
        hour: narrow(seconds_of_day / MYSQL_SECONDS_PER_HOUR)?,
        minute: narrow(seconds_of_day % MYSQL_SECONDS_PER_HOUR / MYSQL_SECONDS_PER_MINUTE)?,
        second: narrow(seconds_of_day % MYSQL_SECONDS_PER_MINUTE)?,
        micros: u32::try_from(micros_of_day % MYSQL_MICROS_PER_SECOND)
            .map_err(|error| local_endpoint_failed(MYSQL_SINK_FUNCTION, error))?,
    }))
}

/// Proleptic Gregorian (year, month, day) for days since 1970-01-01 (Hinnant's `civil_from_days`).
fn mysql_civil_from_days(days: i64) -> (i64, i64, i64) {
    let shifted = days + MYSQL_EPOCH_OFFSET_DAYS;
    let era = shifted.div_euclid(MYSQL_DAYS_PER_ERA);
    let day_of_era = shifted - era * MYSQL_DAYS_PER_ERA;
    let year_of_era = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 { shifted_month + 3 } else { shifted_month - 9 };
    let year = year_of_era + era * MYSQL_YEARS_PER_ERA + i64::from(month <= 2);
    debug_assert!((1..=12).contains(&month));
    debug_assert!((1..=31).contains(&day));
    (year, month, day)
}
