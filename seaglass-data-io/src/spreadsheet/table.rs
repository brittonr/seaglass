use super::model::*;
use polars::prelude::*;
use std::borrow::Cow;

/// Helper: Build final DataFrame from table rows
///
/// Error cells (`#DIV/0!`, `#N/A`, ...) load as nulls; the report counts them per
/// column and a warning names each affected column.
pub(super) fn build_dataframe(
    table_rows: &[Vec<calamine::Data>],
) -> Result<(DataFrame, ExcelImportReport), PolarsError> {
    debug_assert!(
        table_rows.len() > HEADER_ROW_COUNT,
        "table should have headers + data rows"
    );

    // Infer each column's type from its nonblank, non-error cells.
    let inferred_types = infer_column_types(table_rows);

    // Build the `DataFrame`.
    let headers = &table_rows[0]; // first row is headers
    let data_rows = &table_rows[HEADER_ROW_COUNT..];
    let mut columns = Vec::with_capacity(headers.len());
    let mut report = ExcelImportReport::default();

    debug_assert!(!headers.is_empty(), "headers should not be empty");
    debug_assert!(!data_rows.is_empty(), "data rows should not be empty");

    for (column_index, header_cell) in headers.iter().enumerate() {
        let series = create_polars_series(
            data_rows,
            column_index,
            header_cell,
            inferred_types[column_index],
        )?;
        let error_cells = data_rows
            .iter()
            .filter(|row| matches!(row.get(column_index), Some(calamine::Data::Error(_))))
            .count();
        if error_cells > 0 {
            tracing::warn!(
                "Excel column '{}' has {error_cells} error cell(s) such as #DIV/0! or #N/A; they load as nulls",
                series.name()
            );
            report.error_cells.push(ExcelColumnErrorCells {
                column: series.name().to_string(),
                count: error_cells,
            });
        }
        columns.push(series);
    }

    let height = data_rows.len();
    let column_objects: Vec<Column> = columns.into_iter().map(|s| s.into()).collect();
    let dataframe = DataFrame::new(height, column_objects).map_err(|e| {
        PolarsError::ComputeError(format!("Failed to create DataFrame: {e}").into())
    })?;

    debug_assert_eq!(
        dataframe.height(),
        data_rows.len(),
        "DataFrame height should match data rows"
    );
    debug_assert_eq!(
        dataframe.width(),
        headers.len(),
        "DataFrame width should match headers"
    );

    Ok((dataframe, report))
}

const MICROS_PER_DAY: i64 = 86_400_000_000;
const MILLIS_PER_DAY: f64 = 86_400_000.0;
const MICROS_PER_MILLI: i64 = 1_000;
const NANOS_PER_MICRO: i64 = 1_000;
/// 9999-12-31, the last date Excel can display.
const MAX_EXCEL_SERIAL: f64 = 2_958_465.0;

/// A typed Excel date or time cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DateCell {
    /// A calendar moment, in microseconds since the Unix epoch.
    Moment(i64),
    /// A time of day, in microseconds since midnight.
    TimeOfDay(i64),
}

/// Classifies a typed Excel date cell; serials below one day carry only a time.
///
/// `None` for other cells, elapsed-time durations, and serials Excel cannot show
/// as dates. calamine resolves the 1900 and 1904 systems and rounds to the
/// millisecond Excel displays. ISO 8601 date cells (`t="d"`) read as the moment,
/// date, or time of day they spell.
fn typed_date_cell(cell: &calamine::Data) -> Option<DateCell> {
    match cell {
        calamine::Data::DateTime(value) => {
            let serial = value.as_f64();
            // Bounded before conversion: calamine builds its duration from the raw serial.
            if !value.is_datetime() || !(0.0..=MAX_EXCEL_SERIAL).contains(&serial) {
                return None;
            }
            let micros = value.as_datetime()?.and_utc().timestamp_micros();
            Some(if serial < 1.0 {
                DateCell::TimeOfDay(micros.rem_euclid(MICROS_PER_DAY))
            } else {
                DateCell::Moment(micros)
            })
        }
        calamine::Data::DateTimeIso(text) => iso_date_cell(text),
        _ => None,
    }
}

/// An ISO 8601 date-time, date, or time of day.
fn iso_date_cell(text: &str) -> Option<DateCell> {
    if let Ok(moment) = text.parse::<chrono::NaiveDateTime>() {
        return Some(DateCell::Moment(moment.and_utc().timestamp_micros()));
    }
    if let Ok(day) = text.parse::<chrono::NaiveDate>() {
        let midnight = day.and_time(chrono::NaiveTime::MIN);
        return Some(DateCell::Moment(midnight.and_utc().timestamp_micros()));
    }
    let time = text.parse::<chrono::NaiveTime>().ok()?;
    let micros = (time - chrono::NaiveTime::MIN).num_microseconds()?;
    Some(DateCell::TimeOfDay(micros))
}

fn moment_micros(cell: Option<&calamine::Data>) -> Option<i64> {
    match typed_date_cell(cell?)? {
        DateCell::Moment(micros) => Some(micros),
        DateCell::TimeOfDay(_) => None,
    }
}

fn time_of_day_nanos(cell: Option<&calamine::Data>) -> Option<i64> {
    match typed_date_cell(cell?)? {
        DateCell::TimeOfDay(micros) => Some(micros.saturating_mul(NANOS_PER_MICRO)),
        DateCell::Moment(_) => None,
    }
}

/// Elapsed time, in microseconds, of a cell formatted as a duration (`[h]:mm:ss`)
/// or holding an ISO 8601 duration.
///
/// Rounded to the millisecond Excel displays. `None` for other cells and for spans
/// longer than the 9999-year calendar, which Excel cannot show either.
fn duration_micros(cell: &calamine::Data) -> Option<i64> {
    match cell {
        calamine::Data::DateTime(value) if value.is_duration() => {
            let days = value.as_f64();
            // Bounded before the cast, which would otherwise saturate.
            if !days.is_finite() || days.abs() > MAX_EXCEL_SERIAL {
                return None;
            }
            let millis = (days * MILLIS_PER_DAY).round() as i64;
            millis.checked_mul(MICROS_PER_MILLI)
        }
        calamine::Data::DurationIso(_) => {
            calamine::DataType::as_duration(cell)?.num_microseconds()
        }
        _ => None,
    }
}

/// A float that is integral and inside the `Int64` range.
fn integral_float(value: f64) -> Option<i64> {
    // i64::MAX rounds up to 2^63 in f64, so the upper bound is exclusive.
    let in_range = value >= i64::MIN as f64 && value < i64::MAX as f64;
    (value.fract() == 0.0 && in_range).then_some(value as i64)
}

/// A cell as header or text-column text.
///
/// Typed dates and times read as calendar text, not as the serial number Excel
/// stores; every other cell keeps its `Display` text.
fn cell_text(cell: &calamine::Data) -> Cow<'_, str> {
    if let calamine::Data::String(value) = cell {
        return Cow::Borrowed(value.as_str());
    }
    let (calamine::Data::DateTime(value), Some(kind)) = (cell, typed_date_cell(cell)) else {
        return Cow::Owned(cell.to_string());
    };
    // The serial is in range: `typed_date_cell` bounded it before this conversion.
    let Some(moment) = value.as_datetime() else {
        return Cow::Owned(cell.to_string());
    };
    Cow::Owned(match kind {
        DateCell::Moment(micros) if micros.rem_euclid(MICROS_PER_DAY) == 0 => {
            moment.date().to_string()
        }
        DateCell::Moment(_) => moment.to_string(),
        DateCell::TimeOfDay(_) => moment.time().to_string(),
    })
}

/// The narrowest column type one cell fits; `None` for blank and error cells,
/// which load as nulls in every column type.
fn cell_type(cell: &calamine::Data) -> Option<InferredType> {
    Some(match cell {
        calamine::Data::Empty | calamine::Data::Error(_) => return None,
        calamine::Data::Int(_) => InferredType::Int,
        calamine::Data::Float(value) if integral_float(*value).is_some() => InferredType::Int,
        calamine::Data::Float(_) => InferredType::Float,
        calamine::Data::Bool(_) => InferredType::Boolean,
        calamine::Data::DateTime(value) if value.is_duration() => match duration_micros(cell) {
            Some(_) => InferredType::Duration,
            None => InferredType::String,
        },
        calamine::Data::DurationIso(_) => match duration_micros(cell) {
            Some(_) => InferredType::Duration,
            None => InferredType::String,
        },
        calamine::Data::DateTime(_) | calamine::Data::DateTimeIso(_) => {
            match typed_date_cell(cell) {
                Some(DateCell::Moment(micros)) if micros.rem_euclid(MICROS_PER_DAY) == 0 => {
                    InferredType::Date
                }
                Some(DateCell::Moment(_)) => InferredType::DateTime,
                Some(DateCell::TimeOfDay(_)) => InferredType::Time,
                None => InferredType::String,
            }
        }
        calamine::Data::String(_) => InferredType::String,
    })
}

/// The type that holds both a column's cells so far and one more cell; `None`
/// when they are different kinds of value, which leaves the column as text.
const fn widen(column: InferredType, cell: InferredType) -> Option<InferredType> {
    use InferredType as T;
    match (column, cell) {
        (T::Int, T::Int) => Some(T::Int),
        (T::Int | T::Float, T::Int | T::Float) => Some(T::Float),
        (T::Date, T::Date) => Some(T::Date),
        (T::Date | T::DateTime, T::Date | T::DateTime) => Some(T::DateTime),
        (T::Boolean, T::Boolean) => Some(T::Boolean),
        (T::Time, T::Time) => Some(T::Time),
        (T::Duration, T::Duration) => Some(T::Duration),
        _ => None,
    }
}

/// One column's type: the common type of its nonblank, non-error cells, or
/// `String` for all-blank and genuinely mixed columns.
fn infer_column_type(data_rows: &[Vec<calamine::Data>], column_index: usize) -> InferredType {
    let mut inferred: Option<InferredType> = None;
    for cell in data_rows.iter().filter_map(|row| row.get(column_index)) {
        let Some(cell_type) = cell_type(cell) else {
            continue;
        };
        let next = match inferred {
            None => Some(cell_type),
            Some(column_type) => widen(column_type, cell_type),
        };
        match next {
            Some(InferredType::String) | None => return InferredType::String,
            Some(column_type) => inferred = Some(column_type),
        }
    }
    inferred.unwrap_or(InferredType::String)
}

/// Infers each column's type from its nonblank, non-error cells; all-blank
/// columns remain nullable strings.
pub(super) fn infer_column_types(rows: &[Vec<calamine::Data>]) -> Vec<InferredType> {
    if rows.is_empty() {
        return vec![];
    }

    debug_assert!(!rows.is_empty(), "type inference needs rows");
    debug_assert!(!rows[0].is_empty(), "type inference needs header cells");

    let data_rows = &rows[HEADER_ROW_COUNT..];
    let column_count = rows[0].len();
    let col_types: Vec<InferredType> = (0..column_count)
        .map(|column_index| infer_column_type(data_rows, column_index))
        .collect();

    debug_assert_eq!(
        col_types.len(),
        column_count,
        "inferred type count should match column count"
    );
    col_types
}

/// Create a single Polars `Series` by reading data from one column of a 2D matrix of `calamine::Data`.
///
/// Blank, absent, and error cells are nulls in every column type.
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "every inferred column type requires an explicit Polars materialization policy"
    )
)]
pub(super) fn create_polars_series(
    rows: &[Vec<calamine::Data>],
    column_index: usize,
    header_cell: &calamine::Data,
    col_type: InferredType,
) -> Result<Series, PolarsError> {
    let header = cell_text(header_cell);

    debug_assert!(
        !header.is_empty(),
        "Excel column header should not be empty"
    );
    debug_assert!(
        header.is_char_boundary(header.len()),
        "Excel column header should be valid UTF-8"
    );

    let cells = rows.iter().map(|row| row.get(column_index));
    match col_type {
        InferredType::Int => Ok(Int64Chunked::from_iter_options(
            header.as_ref().into(),
            cells.map(|cell| match cell {
                Some(calamine::Data::Int(value)) => Some(*value),
                Some(calamine::Data::Float(value)) => integral_float(*value),
                _ => None,
            }),
        )
        .into_series()),
        InferredType::Float => Ok(Float64Chunked::from_iter_options(
            header.as_ref().into(),
            cells.map(|cell| match cell {
                Some(calamine::Data::Float(value)) => Some(*value),
                Some(calamine::Data::Int(value)) => Some(*value as f64),
                _ => None,
            }),
        )
        .into_series()),
        InferredType::Boolean => Ok(BooleanChunked::from_iter_options(
            header.as_ref().into(),
            cells.map(|cell| match cell {
                Some(calamine::Data::Bool(value)) => Some(*value),
                _ => None,
            }),
        )
        .into_series()),
        InferredType::Date => Ok(Int32Chunked::from_iter_options(
            header.as_ref().into(),
            cells.map(|cell| {
                moment_micros(cell)
                    .and_then(|micros| i32::try_from(micros.div_euclid(MICROS_PER_DAY)).ok())
            }),
        )
        .into_date()
        .into_series()),
        InferredType::DateTime => Ok(Int64Chunked::from_iter_options(
            header.as_ref().into(),
            cells.map(moment_micros),
        )
        .into_datetime(TimeUnit::Microseconds, None)
        .into_series()),
        InferredType::Time => Ok(Int64Chunked::from_iter_options(
            header.as_ref().into(),
            cells.map(time_of_day_nanos),
        )
        .into_time()
        .into_series()),
        InferredType::Duration => Ok(Int64Chunked::from_iter_options(
            header.as_ref().into(),
            cells.map(|cell| duration_micros(cell?)),
        )
        .into_duration(TimeUnit::Microseconds)
        .into_series()),
        InferredType::String => Ok(StringChunked::from_iter_options(
            header.as_ref().into(),
            cells.map(|cell| match cell {
                Some(calamine::Data::Empty | calamine::Data::Error(_)) | None => None,
                Some(value) => Some(cell_text(value)),
            }),
        )
        .into_series()),
    }
}
