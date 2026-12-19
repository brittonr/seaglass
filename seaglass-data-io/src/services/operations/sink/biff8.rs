//! Native-only, bounded BIFF8 encoder. The alpha writer materializes several
//! workbook copies, so validate the whole input before constructing its book.

use easyexcel_writer::biff8::{Biff8Book, Biff8Cell, Biff8Value};
use polars::prelude::*;

use super::{FileExportError, validate_worksheet_name};

pub const MAX_XLS_ROWS: usize = 65_536; // Includes the header row.
pub const MAX_XLS_COLUMNS: usize = 256;
pub const MAX_XLS_CELLS: usize = 200_000;
pub const MAX_XLS_INPUT_BUDGET: usize = 8 * 1024 * 1024;
pub const MAX_XLS_WORKBOOK_BYTES: usize = 32 * 1024 * 1024;
const MAX_XLS_STRING_UNITS: usize = 4_000; // A single SST record must not be split mid-string.
const CELL_BUDGET_BYTES: usize = 96;
const EXCEL_UNIX_EPOCH_SERIAL: f64 = 25_569.0;
const EXCEL_1900_MARCH_FIRST_SERIAL: f64 = 61.0;
const MAX_EXCEL_DATE_SERIAL: f64 = 2_958_465.0;
// Every integer up to this bound has an exact binary64 representation.
const MAX_EXACT_EXCEL_INTEGER: i64 = 9_007_199_254_740_991;

fn invalid(message: impl Into<String>) -> FileExportError {
    FileExportError::Export(message.into())
}

fn checked_text(value: &str) -> Result<String, FileExportError> {
    let dangerous = matches!(
        value
            .trim_start_matches(|ch: char| ch.is_whitespace() || ch.is_ascii_control())
            .chars()
            .next(),
        Some('=' | '+' | '-' | '@')
    );
    let units = value.encode_utf16().count() + usize::from(dangerous);
    if units > MAX_XLS_STRING_UNITS {
        return Err(invalid("BIFF8 string exceeds the safe SST record limit"));
    }
    if dangerous {
        Ok(format!("'{value}"))
    } else {
        Ok(value.to_owned())
    }
}

fn checked_date(mut serial: f64, datetime: bool) -> Result<Biff8Cell, FileExportError> {
    // Excel reserves serial 60 for its nonexistent 1900-02-29.
    if serial < EXCEL_1900_MARCH_FIRST_SERIAL {
        serial -= 1.0;
    }
    if !serial.is_finite() || !(1.0..=MAX_EXCEL_DATE_SERIAL).contains(&serial) {
        return Err(invalid("BIFF8 date is outside the Excel 1900 date system"));
    }
    Ok(if datetime {
        Biff8Cell::datetime_serial(serial)
    } else {
        Biff8Cell::date_serial(serial)
    })
}

fn encode_cell(value: AnyValue<'_>) -> Result<Biff8Cell, FileExportError> {
    let scalar = match value {
        AnyValue::Null => Biff8Cell::general(Biff8Value::Blank),
        AnyValue::Boolean(value) => Biff8Cell::general(Biff8Value::Bool(value)),
        AnyValue::Int8(value) => Biff8Cell::general(Biff8Value::Number(f64::from(value))),
        AnyValue::Int16(value) => Biff8Cell::general(Biff8Value::Number(f64::from(value))),
        AnyValue::Int32(value) => Biff8Cell::general(Biff8Value::Number(f64::from(value))),
        AnyValue::Int64(value) if (-MAX_EXACT_EXCEL_INTEGER..=MAX_EXACT_EXCEL_INTEGER).contains(&value) => {
            Biff8Cell::general(Biff8Value::Number(value as f64))
        }
        AnyValue::UInt8(value) => Biff8Cell::general(Biff8Value::Number(f64::from(value))),
        AnyValue::UInt16(value) => Biff8Cell::general(Biff8Value::Number(f64::from(value))),
        AnyValue::UInt32(value) => Biff8Cell::general(Biff8Value::Number(f64::from(value))),
        AnyValue::UInt64(value) if value <= MAX_EXACT_EXCEL_INTEGER as u64 => {
            Biff8Cell::general(Biff8Value::Number(value as f64))
        }
        AnyValue::Float32(value) if value.is_finite() => {
            Biff8Cell::general(Biff8Value::Number(f64::from(value)))
        }
        AnyValue::Float64(value) if value.is_finite() => {
            Biff8Cell::general(Biff8Value::Number(value))
        }
        AnyValue::String(value) => Biff8Cell::general(Biff8Value::Text(checked_text(value)?)),
        AnyValue::StringOwned(value) => {
            Biff8Cell::general(Biff8Value::Text(checked_text(value.as_str())?))
        }
        AnyValue::Date(days) => return checked_date(f64::from(days) + EXCEL_UNIX_EPOCH_SERIAL, false),
        AnyValue::Datetime(ticks, unit, None) => {
            let ticks_per_day = match unit {
                TimeUnit::Nanoseconds => 86_400_000_000_000.0,
                TimeUnit::Microseconds => 86_400_000_000.0,
                TimeUnit::Milliseconds => 86_400_000.0,
            };
            return checked_date((ticks as f64) / ticks_per_day + EXCEL_UNIX_EPOCH_SERIAL, true);
        }
        _ => return Err(invalid("BIFF8 export supports only exact finite scalar, string, date, and null cells (not precision-losing integers, nested or timezone-aware values)")),
    };
    Ok(scalar)
}

/// Worksheet name a BIFF8 sink uses when none is configured.
const DEFAULT_BIFF8_SHEET_NAME: &str = "Data";

/// Encode a single-sheet true BIFF8 OLE workbook, rejecting oversize and
/// unsupported values before the caller stages or publishes any output.
pub fn encode_biff8_dataframe(
    dataframe: &DataFrame,
    sheet_name: Option<&str>,
) -> Result<Vec<u8>, FileExportError> {
    let columns = dataframe.columns();
    let row_count = dataframe.height();
    if row_count >= MAX_XLS_ROWS || columns.len() > MAX_XLS_COLUMNS {
        return Err(invalid("BIFF8 supports at most 65536 rows including headers and 256 columns"));
    }
    let cell_count = row_count
        .saturating_add(1)
        .saturating_mul(columns.len());
    if cell_count > MAX_XLS_CELLS {
        return Err(invalid("BIFF8 workbook exceeds the cell budget"));
    }
    let mut budget = cell_count.saturating_mul(CELL_BUDGET_BYTES);
    if budget > MAX_XLS_INPUT_BUDGET {
        return Err(invalid("BIFF8 workbook exceeds the input byte budget"));
    }
    for column in columns {
        if column.name().as_str().trim().is_empty() {
            return Err(invalid("BIFF8 column names must not be empty"));
        }
        budget = budget.saturating_add(column.name().len().saturating_mul(4));
        if budget > MAX_XLS_INPUT_BUDGET {
            return Err(invalid("BIFF8 workbook exceeds the input byte budget"));
        }
    }
    let sheet_name = match sheet_name.filter(|name| !name.is_empty()) {
        Some(name) => {
            validate_worksheet_name(name).map_err(|reason| invalid(&reason))?;
            name
        }
        None => DEFAULT_BIFF8_SHEET_NAME,
    };
    let mut book = Biff8Book::default();
    let sheet = book.sheet_mut(sheet_name);
    for (index, column) in columns.iter().enumerate() {
        let name = checked_text(column.name().as_str())?;
        sheet.set(0, index, Biff8Cell::general(Biff8Value::Text(name)))
            .map_err(|error| invalid(error.to_string()))?;
    }
    for row in 0..row_count {
        for (col, column) in columns.iter().enumerate() {
            let value = column.get(row).map_err(|error| invalid(error.to_string()))?;
            let cell = encode_cell(value)?;
            if let Biff8Value::Text(text) = &cell.value {
                budget = budget.saturating_add(text.len().saturating_mul(4));
                if budget > MAX_XLS_INPUT_BUDGET {
                    return Err(invalid("BIFF8 workbook exceeds the input byte budget"));
                }
            }
            sheet.set((row + 1) as u32, col, cell)
                .map_err(|error| invalid(error.to_string()))?;
        }
    }
    let bytes = book.to_cfb_bytes().map_err(|error| invalid(error.to_string()))?;
    if bytes.len() > MAX_XLS_WORKBOOK_BYTES
        || !bytes.starts_with(&crate::spreadsheet::XLS_COMPOUND_FILE_SIGNATURE)
    {
        return Err(invalid("BIFF8 workbook exceeds the output byte budget or lacks an OLE signature"));
    }
    Ok(bytes)
}
