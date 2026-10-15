use polars::prelude::*;

impl super::FileExportService {
    /// Export DataFrame to string (for in-memory operations)
    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "every file format requires an explicit string-export policy"
        )
    )]
    pub fn export_to_string(
        &self,
        dataframe: &DataFrame,
        format: super::super::FileFormat,
    ) -> Result<String, super::FileExportError> {
        if !format.supports_string_export() {
            return Err(super::FileExportError::UnsupportedFormat(format!(
                "String export not supported for format {format:?}"
            )));
        }

        match format {
            super::super::FileFormat::Csv => self.export_csv_string(dataframe),
            super::super::FileFormat::Json => self.export_json_string(dataframe),
            super::super::FileFormat::Xml => self.export_xml_string(dataframe),
            super::super::FileFormat::Excel
            | super::super::FileFormat::Parquet
            | super::super::FileFormat::Yaml
            | super::super::FileFormat::Toml => Err(super::FileExportError::UnsupportedFormat(
                format!("String export not supported for format {format:?}"),
            )),
        }
    }

    /// Export CSV to string
    ///
    /// See `export_csv` for Tiger Style notes on the clone requirement.
    fn export_csv_string(&self, dataframe: &DataFrame) -> Result<String, super::FileExportError> {
        // Tiger Style: Fixed limits to prevent memory exhaustion
        const MAX_EXPORT_ROWS: usize = 1_000_000; // 1M rows max
        const MAX_EXPORT_COLS: usize = 10_000; // 10K columns max
        const CSV_ESTIMATED_BYTES_PER_CELL: usize = 20;
        const CSV_MAX_BUFFER_BYTES: usize = 100_000_000;

        if dataframe.height() > MAX_EXPORT_ROWS {
            return Err(super::FileExportError::Export(format!(
                "DataFrame too large: {} rows exceeds maximum of {}",
                dataframe.height(),
                MAX_EXPORT_ROWS
            )));
        }
        if dataframe.width() > MAX_EXPORT_COLS {
            return Err(super::FileExportError::Export(format!(
                "DataFrame too wide: {} columns exceeds maximum of {}",
                dataframe.width(),
                MAX_EXPORT_COLS
            )));
        }

        // Pre-allocate buffer based on estimated size: rows * columns * average field size
        let estimated_bytes = dataframe
            .height()
            .saturating_mul(dataframe.width())
            .saturating_mul(CSV_ESTIMATED_BYTES_PER_CELL);
        let mut buffer = Vec::with_capacity(estimated_bytes.min(CSV_MAX_BUFFER_BYTES));

        // Tiger Style: Clone required by Polars API (COW makes this cheap)
        let mut df_for_write = dataframe.clone();
        CsvWriter::new(&mut buffer)
            .with_separator(self.default_options.csv_delimiter.as_byte())
            .include_header(self.default_options.include_header)
            .finish(&mut df_for_write)
            .map_err(|e| super::FileExportError::Export(e.to_string()))?;

        String::from_utf8(buffer).map_err(|e| super::FileExportError::Serialization(e.to_string()))
    }

    /// Export JSON to string
    ///
    /// See `export_csv` for Tiger Style notes on the clone requirement.
    fn export_json_string(&self, dataframe: &DataFrame) -> Result<String, super::FileExportError> {
        // Tiger Style: Apply same safety limits as CSV
        const MAX_EXPORT_ROWS: usize = 1_000_000;
        const MAX_EXPORT_COLS: usize = 10_000;

        if dataframe.height() > MAX_EXPORT_ROWS {
            return Err(super::FileExportError::Export(format!(
                "DataFrame too large: {} rows exceeds maximum of {}",
                dataframe.height(),
                MAX_EXPORT_ROWS
            )));
        }
        if dataframe.width() > MAX_EXPORT_COLS {
            return Err(super::FileExportError::Export(format!(
                "DataFrame too wide: {} columns exceeds maximum of {}",
                dataframe.width(),
                MAX_EXPORT_COLS
            )));
        }

        let mut buffer = Vec::new();
        // Tiger Style: Clone required by Polars API (COW makes this cheap)
        let mut df_for_write = dataframe.clone();
        JsonWriter::new(&mut buffer)
            .finish(&mut df_for_write)
            .map_err(|e| super::FileExportError::Export(e.to_string()))?;

        String::from_utf8(buffer).map_err(|e| super::FileExportError::Serialization(e.to_string()))
    }

    /// Export generated XML to string.
    fn export_xml_string(&self, dataframe: &DataFrame) -> Result<String, super::FileExportError> {
        crate::markup::dataframe_to_generated_xml(dataframe)
            .map_err(|error| super::FileExportError::Export(error.to_string()))
    }
}
