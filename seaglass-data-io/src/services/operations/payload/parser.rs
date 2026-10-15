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
    let dataframe = parse_csv_from_string(content, config)?;
    let detected_separator_char = resolve_delimiter(config, content);

    Ok(ParsedContent {
        row_count: dataframe.height(),
        column_count: dataframe.width(),
        dataframe,
        detected_format: format,
        detected_delimiter: detected_separator_char,
    })
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "delimiter detection and custom string access are runtime operations"
    )
)]
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "every delimiter mode requires an explicit character policy"
    )
)]
fn resolve_delimiter(
    config: &crate::services::operations::csv::options::ProcessingConfig,
    content: &str,
) -> Option<char> {
    match config.delimiter_mode {
        crate::services::operations::csv::options::DelimiterMode::Auto => {
            Some(detect_delimiter(content) as char)
        }
        crate::services::operations::csv::options::DelimiterMode::Comma => Some(','),
        crate::services::operations::csv::options::DelimiterMode::Tab => Some('\t'),
        crate::services::operations::csv::options::DelimiterMode::Semicolon => Some(';'),
        crate::services::operations::csv::options::DelimiterMode::Pipe => Some('|'),
        crate::services::operations::csv::options::DelimiterMode::Custom => config
            .custom_delimiter
            .as_ref()
            .and_then(|s| s.chars().next()),
    }
}

/// Parse CSV content from a string into a DataFrame.
#[cfg_attr(
    dylint,
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "every delimiter mode requires an explicit parser byte policy"
    )
)]
pub fn parse_csv_from_string(
    content: &str,
    config: &crate::services::operations::csv::options::ProcessingConfig,
) -> Result<DataFrame, ContentParseError> {
    debug_assert!(
        content.is_char_boundary(content.len()),
        "content should be valid UTF-8"
    );
    debug_assert!(
        !matches!(
            config.delimiter_mode,
            crate::services::operations::csv::options::DelimiterMode::Custom
        ) || config.custom_delimiter.is_some(),
        "custom delimiter mode should carry a delimiter"
    );

    let separator_byte = match config.delimiter_mode {
        crate::services::operations::csv::options::DelimiterMode::Auto => detect_delimiter(content),
        crate::services::operations::csv::options::DelimiterMode::Comma => b',',
        crate::services::operations::csv::options::DelimiterMode::Tab => b'\t',
        crate::services::operations::csv::options::DelimiterMode::Semicolon => b';',
        crate::services::operations::csv::options::DelimiterMode::Pipe => b'|',
        crate::services::operations::csv::options::DelimiterMode::Custom => config
            .custom_delimiter
            .as_ref()
            .and_then(|s| s.bytes().next())
            .ok_or(ContentParseError::EmptyCustomDelimiter)?,
    };

    let cursor = std::io::Cursor::new(content.as_bytes());

    let mut parse_options =
        crate::delimited::defaults::csv_parse_options().with_separator(separator_byte);

    if let Some(quote_char) = config.quote_char {
        parse_options = parse_options.with_quote_char(Some(quote_char));
    }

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

    let mut options = crate::delimited::defaults::csv_read_options()
        .with_parse_options(parse_options)
        .with_has_header(config.has_header);

    if config.skip_rows > 0 {
        options = options.with_skip_rows(config.skip_rows);
    }
    if let Some(max_rows) = config.max_rows {
        options = options.with_n_rows(Some(max_rows));
    }
    if let Some(infer_rows) = config.infer_schema_rows {
        options = options.with_infer_schema_length(Some(infer_rows));
    }

    options
        .into_reader_with_file_handle(cursor)
        .finish()
        .map_err(|e| ContentParseError::ParseFailed(e.to_string()))
}

/// Detect the most likely delimiter from CSV content by sampling the configured line limit.
pub fn detect_delimiter(content: &str) -> u8 {
    debug_assert!(
        content.is_char_boundary(content.len()),
        "content should be valid UTF-8"
    );
    debug_assert!(
        !content.contains('\0'),
        "content should not contain NUL bytes"
    );

    let sample: String = content
        .lines()
        .take(DELIMITER_SAMPLE_LINE_COUNT)
        .collect::<Vec<_>>()
        .join("\n");

    let comma_count = sample.matches(',').count();
    let tab_count = sample.matches('\t').count();
    let semicolon_count = sample.matches(';').count();
    let pipe_count = sample.matches('|').count();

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
