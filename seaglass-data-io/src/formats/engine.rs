use super::model::*;
use polars::prelude::*;

pub struct FileContentRequest<'a> {
    pub content: &'a str,
    pub filename: &'a str,
    pub csv_delimiter: Option<char>,
}

pub struct FileFormatProcessor;

impl FileFormatProcessor {
    /// Process UTF-8 file content based on detected format.
    ///
    /// Binary Excel content should use [`Self::process_bytes`] so workbook bytes are
    /// not lossy-decoded through a string boundary.
    pub async fn process_content(
        request: FileContentRequest<'_>,
    ) -> Result<DataFrame, FileFormatError> {
        Self::process_bytes(
            request.content.as_bytes(),
            request.filename,
            request.csv_delimiter,
        )
        .await
    }

    /// Process raw file bytes based on detected format.
    pub async fn process_bytes(
        content: &[u8],
        filename: &str,
        csv_delimiter: Option<char>,
    ) -> Result<DataFrame, FileFormatError> {
        let format = FileFormat::from_filename(filename)?;
        format
            .handler()
            .process_bytes(content, filename, csv_delimiter)
    }

    /// Functional core: parse CSV with the given delimiter. No logging or I/O.
    fn parse_csv_with_delimiter(
        content: &str,
        delimiter: char,
    ) -> Result<DataFrame, FileFormatError> {
        crate::csv::read_csv_to_dataframe_with_delimiter(content, delimiter as u8)
            .map_err(|e| FileFormatError::CsvError(e.to_string()))
    }

    /// Imperative shell: detect delimiter (if needed), log it, then delegate to pure parser.
    pub(super) fn process_csv(
        content: &str,
        delimiter: Option<char>,
    ) -> Result<DataFrame, FileFormatError> {
        let detected_separator_char =
            delimiter.unwrap_or_else(|| super::separators::CsvDelimiterDetector::detect(content));

        tracing::info!(
            "Processing CSV with delimiter: '{}'",
            detected_separator_char
        );

        Self::parse_csv_with_delimiter(content, detected_separator_char)
    }
}
