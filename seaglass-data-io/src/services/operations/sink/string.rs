use polars::prelude::*;
use seaglass_platform_core::download::payload::Exported;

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
    ) -> Result<Exported<String>, super::FileExportError> {
        self.export_to_string_with_options(dataframe, format, &self.default_options)
    }

    /// Export a DataFrame to a string with explicit export options.
    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "every file format requires an explicit string-export policy"
        )
    )]
    pub fn export_to_string_with_options(
        &self,
        dataframe: &DataFrame,
        format: super::super::FileFormat,
        options: &super::ExportOptions,
    ) -> Result<Exported<String>, super::FileExportError> {
        if !format.supports_string_export() {
            return Err(super::FileExportError::UnsupportedFormat(format!(
                "String export not supported for format {format:?}"
            )));
        }

        let content = match format {
            super::super::FileFormat::Csv => self.export_csv_string(dataframe, options),
            super::super::FileFormat::Json => self.export_json_string(dataframe),
            super::super::FileFormat::Xml => self.export_xml_string(dataframe),
            super::super::FileFormat::Excel
            | super::super::FileFormat::Parquet
            | super::super::FileFormat::Yaml
            | super::super::FileFormat::Toml => Err(super::FileExportError::UnsupportedFormat(
                format!("String export not supported for format {format:?}"),
            )),
        }?;
        Ok(match format {
            super::super::FileFormat::Csv => Exported::csv(content, options.csv_formula_policy),
            _ => Exported::other(content),
        })
    }

    /// Export CSV to string
    ///
    /// See `export_csv` for the clone requirement.
    fn export_csv_string(
        &self,
        dataframe: &DataFrame,
        options: &super::ExportOptions,
    ) -> Result<String, super::FileExportError> {
        // Fixed limits to prevent memory exhaustion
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

        let mut df_for_write =
            seaglass_dataframe_model::csv_formula::apply_csv_formula_policy_with_header(
                dataframe,
                options.csv_formula_policy,
                options.include_header,
            )
            .map_err(|error| super::FileExportError::Export(error.to_string()))?;
        CsvWriter::new(&mut buffer)
            .with_separator(options.csv_delimiter.as_byte())
            .include_header(options.include_header)
            .finish(&mut df_for_write)
            .map_err(|e| super::FileExportError::Export(e.to_string()))?;

        String::from_utf8(buffer).map_err(|e| super::FileExportError::Serialization(e.to_string()))
    }

    /// Export JSON to string
    ///
    /// See `export_csv` for the clone requirement.
    fn export_json_string(&self, dataframe: &DataFrame) -> Result<String, super::FileExportError> {
        // Apply same safety limits as CSV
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
        // Clone required by Polars API (COW makes this cheap)
        let mut df_for_write = dataframe.clone();
        JsonWriter::new(&mut buffer)
            .with_json_format(JsonFormat::Json)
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
