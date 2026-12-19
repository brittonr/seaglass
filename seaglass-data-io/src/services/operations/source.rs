//! File import service
//!
//! Imperative shell: file import I/O for multiple formats.

#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::excessive_file_length,
        tigerstyle::path_segment_repetition,
        reason = "legacy file-import API names and test names are public compatibility surface"
    )
)]

use crate::formats::ensure_tabular_path_supported;
use polars::prelude::*;
use std::io::Read;

// Use web_time for WASM compatibility
#[cfg(not(target_arch = "wasm32"))]
type ImportInstant = std::time::Instant;
#[cfg(target_arch = "wasm32")]
type ImportInstant = web_time::Instant;

/// Default native DataFrame import file budget: 1 GiB.
pub const DEFAULT_NATIVE_DATAFRAME_IMPORT_MAX_MIB: u64 = 1_000;

mod json;
mod model;

pub use model::{FileImportError, FileInfo};

/// Service for importing files and converting them to DataFrames
pub struct FileImportService {
    max_file_size_mib: crate::file::validation::FileSizeLimitMebibytes,
}

impl FileImportService {
    pub fn new() -> Self {
        Self {
            max_file_size_mib: crate::file::validation::FileSizeLimitMebibytes(
                DEFAULT_NATIVE_DATAFRAME_IMPORT_MAX_MIB,
            ),
        }
    }

    /// Create an import service with an explicit native file-size budget.
    pub fn with_max_file_size_mib(
        max_file_size_mib: crate::file::validation::FileSizeLimitMebibytes,
    ) -> Self {
        Self { max_file_size_mib }
    }

    /// Import a file and return a DataFrame
    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "every file format requires an explicit import execution policy"
        )
    )]
    pub async fn import_file(
        &self,
        file_path: &str,
        format: Option<super::FileFormat>,
    ) -> Result<DataFrame, FileImportError> {
        ensure_tabular_path_supported(file_path)
            .map_err(|error| FileImportError::UnsupportedFormat(error.to_string()))?;
        let detected_format = match format {
            Some(format) => format,
            None => self.detect_format_from_path(file_path).ok_or_else(|| {
                FileImportError::UnsupportedFormat("Could not detect file format".to_string())
            })?,
        };

        let source_boundary = Self::source_boundary(&detected_format);
        Self::ensure_source_supported(source_boundary)?;
        if detected_format == super::FileFormat::Excel {
            Self::ensure_native_excel_path_is_supported(file_path)?;
        }
        self.validate_import_budget(file_path)?;

        // Explicit handling for all super::FileFormat variants instead of catch-all.
        // This ensures we get a compile error when new formats are added.
        match detected_format {
            super::FileFormat::Csv => self.import_csv(file_path).await,
            super::FileFormat::Json => self.import_json(file_path).await,
            super::FileFormat::Parquet => self.import_parquet(file_path).await,
            super::FileFormat::Excel => self.import_excel(file_path).await,
            super::FileFormat::Yaml => Err(FileImportError::UnsupportedFormat(
                "YAML import not yet implemented".to_string(),
            )),
            super::FileFormat::Toml => Err(FileImportError::UnsupportedFormat(
                "TOML import not yet implemented".to_string(),
            )),
            super::FileFormat::Xml => self.import_xml(file_path).await,
        }
    }

    /// Import CSV file
    ///
    /// Uses the shared dialect detection so semicolon, tab, and pipe files match
    /// the browser and pipeline import paths instead of reading as one column.
    #[cfg(not(target_arch = "wasm32"))]
    async fn import_csv(&self, file_path: &str) -> Result<DataFrame, FileImportError> {
        let bytes = std::fs::read(file_path)
            .map_err(|error| FileImportError::CsvError(error.to_string()))?;
        let content = std::str::from_utf8(&bytes).map_err(|error| {
            FileImportError::CsvError(format!("CSV file is not valid UTF-8: {error}"))
        })?;
        let (dataframe, _detection) = crate::csv::read_csv_with_auto_detection(content)
            .map_err(|error| FileImportError::CsvError(error.to_string()))?;
        Ok(dataframe)
    }

    /// Import CSV file (WASM version)
    #[cfg(target_arch = "wasm32")]
    async fn import_csv(&self, _file_path: &str) -> Result<DataFrame, FileImportError> {
        // WASM: File paths don't work, return appropriate error
        Err(FileImportError::UnsupportedFormat(
            "CSV import requires file content in WASM, not file paths. Use import_csv_from_bytes instead.".to_string()
        ))
    }

    /// Import JSON file.
    #[cfg(not(target_arch = "wasm32"))]
    async fn import_json(&self, file_path: &str) -> Result<DataFrame, FileImportError> {
        let mut file = std::fs::File::open(file_path).map_err(|error| {
            FileImportError::FileReadError(format!("Failed to open JSON file: {error}"))
        })?;
        let mut data = Vec::new();
        file.read_to_end(&mut data).map_err(|error| {
            FileImportError::FileReadError(format!("Failed to read JSON file: {error}"))
        })?;
        json::bytes(&data)
    }

    /// Import JSON file (WASM version).
    #[cfg(target_arch = "wasm32")]
    async fn import_json(&self, _file_path: &str) -> Result<DataFrame, FileImportError> {
        Err(FileImportError::UnsupportedFormat(
            "JSON import requires file content in WASM, not file paths".to_string(),
        ))
    }

    /// Import bounded Seaglass-generated XML dataset file.
    #[cfg(not(target_arch = "wasm32"))]
    async fn import_xml(&self, file_path: &str) -> Result<DataFrame, FileImportError> {
        let xml = std::fs::read_to_string(file_path).map_err(|error| {
            FileImportError::FileReadError(format!("Failed to read XML file: {error}"))
        })?;
        crate::markup::read_generated_xml_to_dataframe(&xml)
            .map_err(|error| FileImportError::XmlError(error.to_string()))
    }

    /// Import XML file (WASM version).
    #[cfg(target_arch = "wasm32")]
    async fn import_xml(&self, _file_path: &str) -> Result<DataFrame, FileImportError> {
        Err(FileImportError::UnsupportedFormat(
            "XML import requires file content in WASM, not file paths".to_string(),
        ))
    }

    /// Import Parquet file
    #[cfg(not(target_arch = "wasm32"))]
    async fn import_parquet(&self, file_path: &str) -> Result<DataFrame, FileImportError> {
        let file = std::fs::File::open(file_path).map_err(|e| {
            FileImportError::FileReadError(format!("Failed to open parquet file: {e}"))
        })?;

        let dataframe = ParquetReader::new(file)
            .finish()
            .map_err(|e| FileImportError::ParquetError(e.to_string()))?;

        Ok(dataframe)
    }

    /// Import Parquet file (WASM version)
    #[cfg(target_arch = "wasm32")]
    async fn import_parquet(&self, _file_path: &str) -> Result<DataFrame, FileImportError> {
        // WASM: File paths don't work, return appropriate error
        Err(FileImportError::UnsupportedFormat(
            "Parquet import requires file content in WASM, not file paths. Use import_parquet_from_bytes instead.".to_string()
        ))
    }

    /// Import CSV from byte array (WASM-compatible)
    #[cfg(target_arch = "wasm32")]
    pub async fn import_csv_from_bytes(&self, data: &[u8]) -> Result<DataFrame, FileImportError> {
        use std::io::Cursor;
        let cursor = Cursor::new(data);

        CsvReadOptions::default()
            .with_has_header(true)
            .into_reader_with_file_handle(cursor)
            .finish()
            .map_err(|e| FileImportError::CsvError(e.to_string()))
    }

    /// Import Parquet from byte array (WASM-compatible)
    #[cfg(target_arch = "wasm32")]
    pub async fn import_parquet_from_bytes(
        &self,
        _data: &[u8],
    ) -> Result<DataFrame, FileImportError> {
        // WASM: Parquet is not fully supported, recommend CSV instead
        Err(FileImportError::UnsupportedFormat(
            "Parquet import not supported in WASM. Please convert to CSV format instead."
                .to_string(),
        ))
    }

    /// Import native `.xlsx` or bounded legacy BIFF `.xls` workbook.
    async fn import_excel(&self, file_path: &str) -> Result<DataFrame, FileImportError> {
        Self::ensure_native_excel_path_is_supported(file_path)?;
        let workbook_policy = crate::excel::ExcelImportLimits {
            max_workbook_mib: self.max_file_size_mib.0,
            ..crate::excel::ExcelImportLimits::default()
        };
        crate::excel::read_excel_to_dataframe_with_limits(file_path, None, workbook_policy)
            .map_err(|error| FileImportError::ExcelError(error.to_string()))
    }

    /// Import file with automatic format detection and processing info
    pub async fn with_metadata_at(
        &self,
        file_path: &str,
        start_time: ImportInstant,
    ) -> Result<(DataFrame, super::ProcessingResult), FileImportError> {
        ensure_tabular_path_supported(file_path)
            .map_err(|error| FileImportError::UnsupportedFormat(error.to_string()))?;
        let format = self.detect_format_from_path(file_path).ok_or_else(|| {
            FileImportError::UnsupportedFormat("Could not detect file format".to_string())
        })?;

        // Get file size
        let file_bytes = std::fs::metadata(file_path)
            .map(|metadata| metadata.len())
            .unwrap_or(0);

        let dataframe = self.import_file(file_path, Some(format.clone())).await?;
        let processing_time = match u64::try_from(start_time.elapsed().as_millis()) {
            Ok(value) => value,
            Err(_) => u64::MAX,
        };

        let result = super::ProcessingResult {
            file_path: file_path.to_string(),
            format,
            size_bytes: file_bytes,
            rows: Some(dataframe.height()),
            columns: Some(dataframe.width()),
            processing_time_ms: processing_time,
            metadata: std::collections::HashMap::new(),
        };

        Ok((dataframe, result))
    }

    /// Detect file format from file path extension
    fn detect_format_from_path(&self, file_path: &str) -> Option<super::FileFormat> {
        std::path::Path::new(file_path)
            .extension()
            .and_then(|ext| ext.to_str())
            .and_then(|ext| super::FileFormat::from_extension(ext).ok())
    }

    /// Validate file before import
    pub fn validate_file(&self, file_path: &str) -> Result<(), FileImportError> {
        ensure_tabular_path_supported(file_path)
            .map_err(|error| FileImportError::UnsupportedFormat(error.to_string()))?;
        // Check if file exists
        if !std::path::Path::new(file_path).exists() {
            return Err(FileImportError::FileReadError(format!(
                "File does not exist: {file_path}"
            )));
        }

        // Check if file is readable
        std::fs::File::open(file_path)
            .map_err(|e| FileImportError::FileReadError(e.to_string()))?;

        self.validate_import_budget(file_path)?;

        Ok(())
    }
}

mod support;

#[cfg(test)]
mod tests;
