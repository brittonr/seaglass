//! Pure in-memory file content parsing.
//!
//! Functional core: parses file content strings into DataFrames.
//! No filesystem I/O — takes content as `&str`, returns parsed data.

use polars::prelude::*;

/// Errors from content parsing (no I/O errors — those belong in the I/O layer).
#[derive(thiserror::Error, Debug)]
pub enum ContentParseError {
    #[error("Parse failed: {0}")]
    ParseFailed(String),

    #[error("Empty custom delimiter")]
    EmptyCustomDelimiter,

    #[error("Custom delimiter must be exactly one ASCII byte")]
    InvalidCustomDelimiter,

    #[error("Unsupported format: {0:?}")]
    UnsupportedFormat(crate::file::formats::FileFormat),

    #[error("{0}")]
    TabularDataIoUnsupported(String),
}

const DELIMITER_SAMPLE_LINE_COUNT: usize = 10;
const DEFAULT_SEPARATOR_BYTE: u8 = b',';

/// Request for parsing in-memory file content.
#[derive(Debug, Clone, Copy)]
pub struct ParseFileContentRequest<'a> {
    pub filename: &'a str,
    pub content: &'a str,
    pub csv_config: &'a crate::services::operations::csv::options::ProcessingConfig,
}

/// Result of parsing file content.
#[derive(Debug)]
pub struct ParsedContent {
    pub dataframe: DataFrame,
    pub detected_format: crate::file::formats::FileFormat,
    pub detected_delimiter: Option<char>,
    pub row_count: usize,
    pub column_count: usize,
}

/// Parse file content into a DataFrame based on filename and config.
///
/// Detects format from filename, then dispatches to format-specific parsers.
pub fn parse_file_content(
    request: ParseFileContentRequest<'_>,
) -> Result<ParsedContent, ContentParseError> {
    debug_assert!(!request.filename.is_empty(), "filename should not be empty");
    debug_assert!(
        request.filename.is_char_boundary(request.filename.len()),
        "filename should be valid UTF-8"
    );

    crate::formats::ensure_tabular_path_supported(request.filename)
        .map_err(|error| ContentParseError::TabularDataIoUnsupported(error.to_string()))?;
    let detected_format = detect_format_from_filename(request.filename);

    match detected_format {
        crate::file::formats::FileFormat::Csv => parse_csv_content(
            request.content,
            request.csv_config,
            crate::file::formats::FileFormat::Csv,
        ),
        crate::file::formats::FileFormat::Json => parse_json_content(request.content),
        crate::file::formats::FileFormat::Xml => parse_generated_xml_content(request.content),
        other => Err(ContentParseError::UnsupportedFormat(other)),
    }
}

fn parse_generated_xml_content(content: &str) -> Result<ParsedContent, ContentParseError> {
    let dataframe = crate::markup::read_generated_xml_to_dataframe(content)
        .map_err(|error| ContentParseError::ParseFailed(error.to_string()))?;

    Ok(ParsedContent {
        row_count: dataframe.height(),
        column_count: dataframe.width(),
        dataframe,
        detected_format: crate::file::formats::FileFormat::Xml,
        detected_delimiter: None,
    })
}

fn parse_json_content(content: &str) -> Result<ParsedContent, ContentParseError> {
    let dataframe = crate::records::read_json_to_dataframe(content.as_bytes())
        .map_err(|error| ContentParseError::ParseFailed(error.to_string()))?;

    Ok(ParsedContent {
        row_count: dataframe.height(),
        column_count: dataframe.width(),
        dataframe,
        detected_format: crate::file::formats::FileFormat::Json,
        detected_delimiter: None,
    })
}

fn parse_csv_content(
    content: &str,
    config: &crate::services::operations::csv::options::ProcessingConfig,
    format: crate::file::formats::FileFormat,
) -> Result<ParsedContent, ContentParseError> {
    let (dataframe, separator_byte) = parse_csv_with_separator(content, config)?;

    Ok(ParsedContent {
        row_count: dataframe.height(),
        column_count: dataframe.width(),
        dataframe,
        detected_format: format,
        detected_delimiter: Some(char::from(separator_byte)),
    })
}

/// Parse the single ASCII byte required by the CSV reader for a custom delimiter.
pub const fn parse_custom_delimiter(delimiter: Option<&str>) -> Result<u8, ContentParseError> {
    let Some(delimiter) = delimiter else {
        return Err(ContentParseError::EmptyCustomDelimiter);
    };
    match delimiter.as_bytes() {
        [] => Err(ContentParseError::EmptyCustomDelimiter),
        [byte] => Ok(*byte),
        _ => Err(ContentParseError::InvalidCustomDelimiter),
    }
}

/// Parse CSV content from a string into a DataFrame.
pub fn parse_csv_from_string(
    content: &str,
    config: &crate::services::operations::csv::options::ProcessingConfig,
) -> Result<DataFrame, ContentParseError> {
    parse_csv_with_separator(content, config).map(|(dataframe, _)| dataframe)
}

/// Retain the separator used by the reader instead of resolving it again for metadata.
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "every delimiter mode requires an explicit parser byte policy"
    )
)]
fn parse_csv_with_separator(
    content: &str,
    config: &crate::services::operations::csv::options::ProcessingConfig,
) -> Result<(DataFrame, u8), ContentParseError> {
    debug_assert!(
        content.is_char_boundary(content.len()),
        "content should be valid UTF-8"
    );

    let separator_byte = match config.delimiter_mode {
        crate::services::operations::csv::options::DelimiterMode::Auto => {
            detect_delimiter(content, config)
        }
        crate::services::operations::csv::options::DelimiterMode::Comma => b',',
        crate::services::operations::csv::options::DelimiterMode::Tab => b'\t',
        crate::services::operations::csv::options::DelimiterMode::Semicolon => b';',
        crate::services::operations::csv::options::DelimiterMode::Pipe => b'|',
        crate::services::operations::csv::options::DelimiterMode::Custom => {
            parse_custom_delimiter(config.custom_delimiter.as_deref())?
        }
    };

    let cursor = std::io::Cursor::new(content.as_bytes());

    let mut parse_options = crate::delimited::defaults::csv_parse_options()
        .with_separator(separator_byte)
        .with_quote_char(config.quote_char);

    if let Some(comment_char) = config.comment_char {
        parse_options =
            parse_options.with_comment_prefix(Some(CommentPrefix::Single(comment_char)));
    }

    if !config.null_values.is_empty() {
        let null_values: Vec<PlSmallStr> = config
            .null_values
            .iter()
            .map(|s| PlSmallStr::from(s.as_str()))
            .collect();
        parse_options = parse_options.with_null_values(Some(NullValues::AllColumns(null_values)));
    }

    let infer_schema_rows = if config.override_type_inference == Some(false) {
        Some(0)
    } else {
        config.infer_schema_rows
    };

    let mut options = crate::delimited::defaults::csv_read_options()
        .with_parse_options(parse_options)
        .with_has_header(config.has_header)
        .with_infer_schema_length(infer_schema_rows);

    if config.skip_rows > 0 {
        options = options.with_skip_rows(config.skip_rows);
    }
    if let Some(max_rows) = config.max_rows {
        options = options.with_n_rows(Some(max_rows));
    }

    let dataframe = options
        .into_reader_with_file_handle(cursor)
        .finish()
        .map_err(|e| ContentParseError::ParseFailed(e.to_string()))?;
    Ok((dataframe, separator_byte))
}

/// Borrow the suffix after pre-header record skipping, matching the CSV reader.
/// Initial empty records are ignored only with a header, until the first nonempty
/// record (including a comment). Comments do not consume the skip count.
fn csv_after_skipped_records<'a>(
    mut content: &'a str,
    config: &crate::services::operations::csv::options::ProcessingConfig,
) -> &'a str {
    let mut remaining = config.skip_rows;
    let mut skip_initial_empty = config.has_header;
    while remaining > 0 && !content.is_empty() {
        let is_comment = config
            .comment_char
            .is_some_and(|prefix| content.as_bytes().first() == Some(&prefix));
        let quote_char = if is_comment { None } else { config.quote_char };
        let mut in_quotes = false;
        let mut record_end = content.len();
        for (index, byte) in content.bytes().enumerate() {
            if quote_char == Some(byte) {
                in_quotes = !in_quotes;
            } else if byte == b'\n' && !in_quotes {
                record_end = index;
                break;
            }
        }
        let record = &content[..record_end];
        content = if record_end == content.len() {
            ""
        } else {
            &content[record_end + 1..]
        };
        if skip_initial_empty && (record.is_empty() || record == "\r") {
            continue;
        }
        skip_initial_empty = false;
        // Comment classification excludes the record's newline, as in the reader.
        if !is_comment || record.is_empty() {
            remaining -= 1;
        }
    }
    content
}

/// Detect the most likely delimiter from a bounded physical-line sample.
///
/// Finish the current quoted record if it crosses the sample cutoff.
/// `config.quote_char: None` counts quotes as literal data. Escaped quotes and
/// multiline quoted payloads do not contribute separator counts.
/// `config.comment_char: None` disables comment skipping; otherwise only matching
/// line prefixes outside quoted fields start comments. Empty lines and comments
/// outside quoted fields do not consume the sample budget; no whitespace is trimmed.
/// An initial UTF-8 BOM is ignored, matching the CSV reader. Records excluded by
/// `config.skip_rows` are skipped before sampling, with the reader's header policy.
/// Embedded NUL bytes remain field data and do not terminate the sample.
pub fn detect_delimiter(
    content: &str,
    config: &crate::services::operations::csv::options::ProcessingConfig,
) -> u8 {
    let mut comma_count = 0usize;
    let mut tab_count = 0usize;
    let mut semicolon_count = 0usize;
    let mut pipe_count = 0usize;
    let mut in_quotes = false;
    let content = content.strip_prefix('\u{feff}').unwrap_or(content);
    let content = csv_after_skipped_records(content, config);
    let quote_char = config.quote_char;
    let comment_char = config.comment_char;
    let mut sampled_lines = 0usize;
    for line in content.lines() {
        if !in_quotes
            && (line.is_empty()
                || comment_char.is_some_and(|prefix| line.as_bytes().first() == Some(&prefix)))
        {
            continue;
        }
        for byte in line.bytes() {
            if quote_char == Some(byte) {
                // Escaped quote pairs toggle twice without exposing any payload bytes.
                in_quotes = !in_quotes;
            } else if !in_quotes {
                match byte {
                    b',' => comma_count += 1,
                    b'\t' => tab_count += 1,
                    b';' => semicolon_count += 1,
                    b'|' => pipe_count += 1,
                    _ => {}
                }
            }
        }
        sampled_lines += 1;
        if sampled_lines >= DELIMITER_SAMPLE_LINE_COUNT && !in_quotes {
            break;
        }
    }

    let max_count = comma_count
        .max(tab_count)
        .max(semicolon_count)
        .max(pipe_count);

    if max_count == 0 {
        return DEFAULT_SEPARATOR_BYTE;
    }

    if tab_count == max_count {
        b'\t'
    } else if semicolon_count == max_count {
        b';'
    } else if pipe_count == max_count {
        b'|'
    } else {
        DEFAULT_SEPARATOR_BYTE
    }
}

/// Detect file format from filename extension. Defaults to CSV for unknown/missing extensions.
pub fn detect_format_from_filename(filename: &str) -> crate::file::formats::FileFormat {
    let extension = std::path::Path::new(filename)
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("csv")
        .to_lowercase();

    crate::file::formats::FileFormat::from_extension(&extension)
        .unwrap_or(crate::file::formats::FileFormat::Csv)
}

#[cfg(test)]
mod tests;
