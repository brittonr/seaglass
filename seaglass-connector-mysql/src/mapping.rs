/// Polars type a MySQL result column maps to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MysqlMappedType {
    Int64,
    UInt64,
    Boolean,
    Float64,
    Utf8,
    Binary,
    Date,
    DateTime,
    /// TIMESTAMP columns, read with the session time zone pinned to UTC.
    DateTimeUtc,
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "every mapped type must name its own label and ABI type"
    )
)]
impl MysqlMappedType {
    const fn label(self) -> &'static str {
        match self {
            Self::Int64 => "Int64",
            Self::UInt64 => "UInt64",
            Self::Boolean => "Boolean",
            Self::Float64 => "Float64",
            Self::Utf8 => "String",
            Self::Binary => "Binary",
            Self::Date => "Date",
            Self::DateTime => "Datetime",
            Self::DateTimeUtc => "Datetime(UTC)",
        }
    }

    /// ABI schema type; UInt64 has no ABI variant, so the Parquet payload carries it.
    const fn abi(self) -> AbiDataType {
        match self {
            Self::Int64 => AbiDataType::Int64,
            Self::UInt64 => AbiDataType::Unknown,
            Self::Boolean => AbiDataType::Boolean,
            Self::Float64 => AbiDataType::Float64,
            Self::Utf8 => AbiDataType::Utf8,
            Self::Binary => AbiDataType::Binary,
            Self::Date => AbiDataType::Date,
            Self::DateTime | Self::DateTimeUtc => AbiDataType::DateTime,
        }
    }
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "every wire type must name its own label"
    )
)]
const fn mysql_column_type_label(column_type: MysqlColumnType) -> &'static str {
    match column_type {
        MysqlColumnType::TinyInt => "TINYINT",
        MysqlColumnType::SmallInt => "SMALLINT",
        MysqlColumnType::MediumInt => "MEDIUMINT",
        MysqlColumnType::Int => "INT",
        MysqlColumnType::BigInt => "BIGINT",
        MysqlColumnType::Year => "YEAR",
        MysqlColumnType::Float => "FLOAT",
        MysqlColumnType::Double => "DOUBLE",
        MysqlColumnType::Decimal => "DECIMAL",
        MysqlColumnType::String => "string",
        MysqlColumnType::Json => "JSON",
        MysqlColumnType::Date => "DATE",
        MysqlColumnType::DateTime => "DATETIME",
        MysqlColumnType::Timestamp => "TIMESTAMP",
        MysqlColumnType::Time => "TIME",
        MysqlColumnType::Bit => "BIT",
        MysqlColumnType::Null => "NULL",
        MysqlColumnType::Unsupported => "unsupported",
    }
}

/// Choose the mapped type from column metadata alone; values never widen it.
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "every wire type must choose its mapping or refusal explicitly"
    )
)]
fn mysql_mapped_type(
    owner: &str,
    column: &MysqlColumnMeta,
    options: &MysqlReadOptions,
) -> RegistryResult<MysqlMappedType> {
    let is_integer = matches!(
        column.column_type,
        MysqlColumnType::TinyInt
            | MysqlColumnType::SmallInt
            | MysqlColumnType::MediumInt
            | MysqlColumnType::Int
            | MysqlColumnType::BigInt
    );
    let is_boolean = options
        .boolean_columns
        .iter()
        .any(|name| name.eq_ignore_ascii_case(&column.name));
    if is_boolean {
        return if is_integer {
            Ok(MysqlMappedType::Boolean)
        } else {
            Err(local_endpoint_denied(
                MYSQL_SOURCE_FUNCTION,
                format!(
                    "boolean_columns names {}, which is a {} column, not an integer column",
                    column.name,
                    mysql_column_type_label(column.column_type)
                ),
            ))
        };
    }
    match column.column_type {
        MysqlColumnType::BigInt if column.is_unsigned => Ok(MysqlMappedType::UInt64),
        MysqlColumnType::TinyInt
        | MysqlColumnType::SmallInt
        | MysqlColumnType::MediumInt
        | MysqlColumnType::Int
        | MysqlColumnType::BigInt
        | MysqlColumnType::Year => Ok(MysqlMappedType::Int64),
        MysqlColumnType::Float | MysqlColumnType::Double => Ok(MysqlMappedType::Float64),
        MysqlColumnType::String if column.is_binary => Ok(MysqlMappedType::Binary),
        MysqlColumnType::Decimal
        | MysqlColumnType::String
        | MysqlColumnType::Json
        | MysqlColumnType::Null => Ok(MysqlMappedType::Utf8),
        MysqlColumnType::Date => Ok(MysqlMappedType::Date),
        MysqlColumnType::DateTime => Ok(MysqlMappedType::DateTime),
        MysqlColumnType::Timestamp => Ok(MysqlMappedType::DateTimeUtc),
        MysqlColumnType::Time | MysqlColumnType::Bit | MysqlColumnType::Unsupported => {
            Err(local_endpoint_denied(
                MYSQL_SOURCE_FUNCTION,
                format!(
                    "MySQL {owner} column {} has type {}, which has no exact Seaglass mapping; CAST it in an approved query",
                    column.name,
                    mysql_column_type_label(column.column_type)
                ),
            ))
        }
    }
}

const MYSQL_MICROS_PER_SECOND: i64 = 1_000_000;
const MYSQL_SECONDS_PER_DAY: i64 = 86_400;
const MYSQL_SECONDS_PER_HOUR: i64 = 3_600;
const MYSQL_SECONDS_PER_MINUTE: i64 = 60;
const MYSQL_MONTHS_PER_YEAR: u8 = 12;
const MYSQL_HOURS_PER_DAY: u8 = 24;
const MYSQL_MINUTES_PER_HOUR: u8 = 60;
const MYSQL_DAYS_IN_MONTH: [u8; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
/// Days from 0000-03-01 to 1970-01-01 in the proleptic Gregorian calendar.
const MYSQL_EPOCH_OFFSET_DAYS: i64 = 719_468;
const MYSQL_DAYS_PER_ERA: i64 = 146_097;
const MYSQL_YEARS_PER_ERA: i64 = 400;

const fn mysql_is_leap_year(year: u16) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

/// Whether the calendar fields name a real date and time (no zero or partial parts).
fn mysql_calendar_is_valid(value: &MysqlCalendarValue) -> bool {
    let Some(month_index) = usize::from(value.month).checked_sub(1) else {
        return false;
    };
    let Some(&month_days) = MYSQL_DAYS_IN_MONTH.get(month_index) else {
        return false;
    };
    let is_leap_february = value.month == 2 && mysql_is_leap_year(value.year);
    let max_day = if is_leap_february { month_days + 1 } else { month_days };
    let is_date_valid = value.month <= MYSQL_MONTHS_PER_YEAR && value.day >= 1 && value.day <= max_day;
    let is_time_valid = value.hour < MYSQL_HOURS_PER_DAY
        && value.minute < MYSQL_MINUTES_PER_HOUR
        && value.second < MYSQL_MINUTES_PER_HOUR
        && i64::from(value.micros) < MYSQL_MICROS_PER_SECOND;
    is_date_valid && is_time_valid
}

/// Days since 1970-01-01 for a validated date (Howard Hinnant's `days_from_civil`).
fn mysql_days_from_civil(value: &MysqlCalendarValue) -> i64 {
    debug_assert!(mysql_calendar_is_valid(value));
    let month = i64::from(value.month);
    let year = i64::from(value.year) - i64::from(month <= 2);
    let era = year.div_euclid(MYSQL_YEARS_PER_ERA);
    let year_of_era = year - era * MYSQL_YEARS_PER_ERA;
    let shifted_month = (month + 9) % 12;
    let day_of_year = (153 * shifted_month + 2) / 5 + i64::from(value.day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    debug_assert!((0..MYSQL_DAYS_PER_ERA).contains(&day_of_era));
    era * MYSQL_DAYS_PER_ERA + day_of_era - MYSQL_EPOCH_OFFSET_DAYS
}

/// Microseconds since the Unix epoch for a validated date-time.
fn mysql_epoch_micros(value: &MysqlCalendarValue) -> i64 {
    let seconds = mysql_days_from_civil(value) * MYSQL_SECONDS_PER_DAY
        + i64::from(value.hour) * MYSQL_SECONDS_PER_HOUR
        + i64::from(value.minute) * MYSQL_SECONDS_PER_MINUTE
        + i64::from(value.second);
    seconds * MYSQL_MICROS_PER_SECOND + i64::from(value.micros)
}
