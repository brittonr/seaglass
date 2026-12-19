//! Pure CSV ragged-record, unclosed-quote, and streaming schema-sample diagnostics.

use polars_io::SerReader;
use std::io::Read;

type ExecError = super::ExecutorError;
type Frame = polars::prelude::DataFrame;

const CSV_OVERLONG_RECORD_MARKER: &str = "found more fields than defined in 'Schema'";
const CSV_SCAN_BUFFER_BYTES: usize = 8192;

/// A CSV record with more fields than the first record.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct OverlongCsvRecord {
    /// 1-based line on which the record starts.
    pub(crate) line: u64,
    pub(crate) fields: usize,
    pub(crate) first_record_fields: usize,
}

/// Whether a CSV read failed because a record has more fields than the header.
pub(crate) fn is_overlong_csv_record(error: &polars::prelude::PolarsError) -> bool {
    error.to_string().contains(CSV_OVERLONG_RECORD_MARKER)
}

/// Pure: the diagnostic for a quoted field that is still open at the end of the file.
pub(crate) fn unclosed_csv_quote_text(line_number: u64, quote_byte: u8) -> String {
    let quote_char = char::from(quote_byte);
    format!(
        "line {line_number} opens a quoted field ({quote_char}) that is never closed; close it, or write a \
         literal {quote_char} inside a quoted field as {quote_char}{quote_char}"
    )
}

/// The 1-based line where the quote still open at the end of `source` was opened, if any.
pub(crate) fn unclosed_csv_quote_line(
    mut source: impl Read,
    quote_byte: u8,
) -> std::io::Result<Option<u64>> {
    let mut buffer = [0_u8; CSV_SCAN_BUFFER_BYTES];
    let mut line_number: u64 = 1;
    let mut opened_on: Option<u64> = None;
    loop {
        let read_bytes = source.read(&mut buffer)?;
        if read_bytes == 0 {
            debug_assert!(line_number >= 1);
            debug_assert!(opened_on.is_none_or(|opened| opened <= line_number));
            return Ok(opened_on);
        }
        for &byte in &buffer[..read_bytes] {
            if byte == quote_byte {
                opened_on = match opened_on {
                    Some(_) => None,
                    None => Some(line_number),
                };
            } else if byte == b'\n' {
                line_number = line_number.saturating_add(1);
            }
        }
    }
}

/// Pure: the diagnostic for a record with more fields than the header.
pub(crate) fn overlong_csv_record_text(
    record: Option<&OverlongCsvRecord>,
    separator: u8,
    has_header: bool,
) -> String {
    let first = if has_header {
        "the header"
    } else {
        "the first record"
    };
    let location = record.map_or_else(
        || format!("a record has more fields than {first}"),
        |record| {
            format!(
                "line {} has {} fields but {first} has {}",
                record.line, record.fields, record.first_record_fields
            )
        },
    );
    debug_assert_ne!(first, "");
    debug_assert_ne!(location, "");
    format!(
        "{location}; quote values that contain the delimiter '{}', or set io.delimiter to \
         the file's separator",
        char::from(separator).escape_default()
    )
}

/// Scan CSV bytes for the first record with more fields than the first record.
pub(crate) fn first_overlong_csv_record(
    mut source: impl Read,
    separator: u8,
    quote_byte: Option<u8>,
) -> std::io::Result<Option<OverlongCsvRecord>> {
    let mut buffer = [0_u8; CSV_SCAN_BUFFER_BYTES];
    let mut state = OverlongScanState::new(separator, quote_byte);
    loop {
        let read_bytes = source.read(&mut buffer)?;
        if read_bytes == 0 {
            debug_assert!(state.line_number >= 1);
            debug_assert!(state.fields_count >= 1);
            return Ok(state.finish_eof());
        }
        for &byte in &buffer[..read_bytes] {
            if let Some(found) = state.step(byte) {
                return Ok(Some(found));
            }
        }
    }
}

/// Functional core: describe a failed CSV streaming chunk read.
pub(super) fn csv_chunk_error(error: &polars::prelude::PolarsError, separator: u8) -> ExecError {
    if is_overlong_csv_record(error) {
        return ExecError::DataLoading(format!(
            "Failed to read CSV chunk: {}",
            overlong_csv_record_text(None, separator, true)
        ));
    }
    if !super::lex::is_csv_type_conflict(error) {
        return ExecError::DataLoading(format!("Failed to read CSV chunk: {error}"));
    }
    let message = error.to_string();
    let conflict = message.lines().next().unwrap_or_default();
    let sample_records = super::delimited::CSV_SOURCE_SCHEMA_SAMPLE_RECORDS;
    ExecError::DataLoading(format!(
        "Failed to read CSV chunk: {conflict}. Source-bounded streaming fixes column types from the first {sample_records} records; rerun without --enable-streaming to infer them from the whole file"
    ))
}

/// Infer schema from the bounded CSV sample window and repair quoted headers.
pub(super) fn infer_sample_schema(
    sample_bytes: &[u8],
    header_bytes: &[u8],
    params: &super::delimited::CsvSourceParams,
) -> Result<Frame, ExecError> {
    debug_assert_ne!(sample_bytes.len(), 0);
    let mut options =
        super::data_loading::csv_read_options_with_delimiter(params.has_header, params.separator);
    options.raise_if_empty = false;
    let mut sample = std::io::Cursor::new(sample_bytes);
    let options = super::data_loading::keep_zero_padded_columns_as_text(options, &mut sample);
    let mut sample_df = options
        .into_reader_with_file_handle(sample)
        .finish()
        .map_err(|error| map_sample_schema_error(&error, sample_bytes, params))?;
    if params.has_header {
        let syntax = super::lex::CsvHeaderSyntax {
            separator: params.separator,
            quote: b'"',
        };
        if let Some(names) = super::lex::csv_header_names(header_bytes, syntax) {
            super::lex::rename_csv_headers(&mut sample_df, &names).map_err(|error| {
                ExecError::DataLoading(format!("Failed to repair CSV header: {error}"))
            })?;
        }
    }
    debug_assert!(header_bytes.len() <= sample_bytes.len());
    Ok(sample_df)
}

fn map_sample_schema_error(
    error: &polars::prelude::PolarsError,
    sample_bytes: &[u8],
    params: &super::delimited::CsvSourceParams,
) -> ExecError {
    debug_assert_ne!(sample_bytes.len(), 0);
    debug_assert_ne!(params.chunk_rows, 0);
    if !is_overlong_csv_record(error) {
        let opened = unclosed_csv_quote_line(sample_bytes, b'"').ok().flatten();
        return ExecError::DataLoading(match opened {
            Some(line) => format!(
                "Failed to infer CSV source schema: {}",
                unclosed_csv_quote_text(line, b'"')
            ),
            None => format!("Failed to infer CSV source schema: {error}"),
        });
    }
    let record = first_overlong_csv_record(sample_bytes, params.separator, Some(b'"'))
        .ok()
        .flatten();
    ExecError::DataLoading(format!(
        "Failed to infer CSV source schema: {}",
        overlong_csv_record_text(record.as_ref(), params.separator, params.has_header)
    ))
}

struct OverlongScanState {
    separator: u8,
    quote_byte: Option<u8>,
    line_number: u64,
    record_line_number: u64,
    is_in_quotes: bool,
    has_record_started: bool,
    fields_count: usize,
    first_record_fields: Option<usize>,
}

impl OverlongScanState {
    const fn new(separator: u8, quote_byte: Option<u8>) -> Self {
        Self {
            separator,
            quote_byte,
            line_number: 1,
            record_line_number: 1,
            is_in_quotes: false,
            has_record_started: false,
            fields_count: 1,
            first_record_fields: None,
        }
    }

    const fn finish_record(&mut self) -> Option<OverlongCsvRecord> {
        match self.first_record_fields {
            None => {
                self.first_record_fields = Some(self.fields_count);
                None
            }
            Some(first) if self.fields_count > first => Some(OverlongCsvRecord {
                line: self.record_line_number,
                fields: self.fields_count,
                first_record_fields: first,
            }),
            Some(_) => None,
        }
    }

    const fn finish_eof(&mut self) -> Option<OverlongCsvRecord> {
        if self.has_record_started {
            self.finish_record()
        } else {
            None
        }
    }

    const fn step(&mut self, byte: u8) -> Option<OverlongCsvRecord> {
        if byte == b'\n' && !self.is_in_quotes {
            if self.has_record_started {
                if let Some(found) = self.finish_record() {
                    return Some(found);
                }
            }
            self.has_record_started = false;
            self.fields_count = 1;
            self.line_number = self.line_number.saturating_add(1);
            return None;
        }
        if byte == b'\r' && !self.is_in_quotes {
            return None;
        }
        if !self.has_record_started {
            self.has_record_started = true;
            self.record_line_number = self.line_number;
        }
        if byte == b'\n' {
            self.line_number = self.line_number.saturating_add(1);
        } else if matches!(self.quote_byte, Some(quote) if quote == byte) {
            self.is_in_quotes = !self.is_in_quotes;
        } else if byte == self.separator && !self.is_in_quotes {
            self.fields_count = self.fields_count.saturating_add(1);
        }
        None
    }
}
