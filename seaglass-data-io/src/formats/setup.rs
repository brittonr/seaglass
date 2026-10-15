use polars::prelude::*;

pub struct CsvConfigBuilder {
    delimiter: char,
    has_header: bool,
    quote_char: Option<char>,
    null_values: Vec<String>,
    truncate_ragged_lines: bool,
}

impl Default for CsvConfigBuilder {
    fn default() -> Self {
        Self {
            delimiter: ',',
            has_header: true,
            quote_char: Some('"'),
            null_values: vec!["".to_string(), "NULL".to_string(), "null".to_string()],
            truncate_ragged_lines: true,
        }
    }
}

impl CsvConfigBuilder {
    /// Create a new CSV configuration builder
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the delimiter character
    pub fn delimiter(mut self, delimiter: char) -> Self {
        self.delimiter = delimiter;
        self
    }

    /// Set whether the CSV has headers
    pub fn has_header(mut self, has_header: bool) -> Self {
        self.has_header = has_header;
        self
    }

    /// Set the quote character
    pub fn quote_char(mut self, quote_char: Option<char>) -> Self {
        self.quote_char = quote_char;
        self
    }

    /// Set null value representations
    pub fn null_values(mut self, null_values: Vec<String>) -> Self {
        self.null_values = null_values;
        self
    }

    /// Set whether to truncate ragged lines
    pub fn truncate_ragged_lines(mut self, truncate: bool) -> Self {
        self.truncate_ragged_lines = truncate;
        self
    }

    /// Auto-configure based on content analysis
    pub fn auto_configure(mut self, content: &str) -> Self {
        self.delimiter = super::separators::CsvDelimiterDetector::detect(content);

        // Simple header detection based on first line
        if let Some(first_line) = content.lines().next() {
            // Heuristic: if first line contains mostly non-numeric values, likely headers
            let fields: Vec<&str> = first_line.split(self.delimiter).collect();
            let non_numeric_count = fields
                .iter()
                .filter(|field| field.trim().parse::<f64>().is_err())
                .count();

            self.has_header = non_numeric_count > fields.len() / 2;
        }

        self
    }

    /// Build a CsvReader with the configured settings
    pub fn build_reader(
        self,
        content: &str,
    ) -> Result<CsvReader<std::io::Cursor<&[u8]>>, super::model::FileFormatError> {
        let cursor = std::io::Cursor::new(content.as_bytes());

        let mut parse_options = crate::delimited::defaults::csv_parse_options()
            .with_separator(self.delimiter as u8)
            .with_truncate_ragged_lines(self.truncate_ragged_lines);

        if let Some(quote_char) = self.quote_char {
            parse_options = parse_options.with_quote_char(Some(quote_char as u8));
        } else {
            parse_options = parse_options.with_quote_char(None);
        }

        if !self.null_values.is_empty() {
            let null_values: Vec<PlSmallStr> =
                self.null_values.iter().map(|s| s.as_str().into()).collect();
            parse_options =
                parse_options.with_null_values(Some(NullValues::AllColumns(null_values)));
        }

        let options = crate::delimited::defaults::csv_read_options()
            .with_parse_options(parse_options)
            .with_has_header(self.has_header);

        Ok(options.into_reader_with_file_handle(cursor))
    }

    /// Build and execute the reader to get a DataFrame
    pub fn read_to_dataframe(
        self,
        content: &str,
    ) -> Result<DataFrame, super::model::FileFormatError> {
        let reader = self.build_reader(content)?;
        reader
            .finish()
            .map_err(|e| super::model::FileFormatError::CsvError(e.to_string()))
    }
}
