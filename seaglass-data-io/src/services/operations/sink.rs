//! File export service
//!
//! Imperative shell: file export I/O for multiple formats.

#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::excessive_file_length,
        tigerstyle::path_segment_repetition,
        reason = "legacy file-export API names are public compatibility surface"
    )
)]

use crate::formats::ensure_tabular_path_supported;
use polars::prelude::*;
use std::io::Write;

mod atomic;
mod download;
mod excel;
mod model;
mod string;
mod support;

pub use download::{DownloadRequest, DownloadRequestError, DownloadRequestInput};
pub use model::{CsvDelimiter, ExportOptions, FileExportError};

/// Service for exporting DataFrames to various file formats
pub struct FileExportService {
    default_options: ExportOptions,
}

impl FileExportService {
    pub fn new() -> Self {
        Self {
            default_options: ExportOptions::default(),
        }
    }

    /// Export a DataFrame to a file
    pub async fn export_dataframe(
        &self,
        dataframe: &DataFrame,
        file_path: &str,
        format: super::FileFormat,
    ) -> Result<(), FileExportError> {
        self.export_dataframe_with_options(dataframe, file_path, format, &self.default_options)
            .await
    }

    /// Export a DataFrame with custom options
    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "every file format requires an explicit export execution policy"
        )
    )]
    pub async fn export_dataframe_with_options(
        &self,
        dataframe: &DataFrame,
        file_path: &str,
        format: super::FileFormat,
        options: &ExportOptions,
    ) -> Result<(), FileExportError> {
        ensure_tabular_path_supported(file_path)
            .map_err(|error| FileExportError::UnsupportedFormat(error.to_string()))?;
        let sink_boundary = Self::sink_boundary(&format);
        Self::ensure_sink_supported(sink_boundary)?;

        // Tiger Style: Explicit handling for all super::FileFormat variants instead of catch-all.
        // This ensures we get a compile error when new formats are added.
        match format {
            super::FileFormat::Csv => self.export_csv(dataframe, file_path, options).await,
            super::FileFormat::Json => self.export_json(dataframe, file_path).await,
            #[cfg(not(target_arch = "wasm32"))]
            super::FileFormat::Parquet => self.export_parquet(dataframe, file_path).await,
            #[cfg(target_arch = "wasm32")]
            super::FileFormat::Parquet => Err(FileExportError::UnsupportedFormat(
                "Parquet export not supported in WASM".to_string(),
            )),
            super::FileFormat::Excel => self.export_excel(dataframe, file_path).await,
            super::FileFormat::Yaml => Err(FileExportError::UnsupportedFormat(
                "YAML export not yet implemented".to_string(),
            )),
            super::FileFormat::Toml => Err(FileExportError::UnsupportedFormat(
                "TOML export not yet implemented".to_string(),
            )),
            super::FileFormat::Xml => self.export_xml(dataframe, file_path).await,
        }
    }

    /// Export to CSV format
    ///
    /// # Tiger Style Note
    /// Polars writers require `&mut DataFrame` for internal rechunking optimizations.
    /// We clone here because:
    /// 1. Our API accepts `&DataFrame` to avoid forcing callers to give up ownership
    /// 2. Polars uses Copy-on-Write (COW) semantics, so clone is O(1) initially
    /// 3. Actual data copy only occurs if Polars modifies the DataFrame during write
    async fn export_csv(
        &self,
        dataframe: &DataFrame,
        file_path: &str,
        options: &ExportOptions,
    ) -> Result<(), FileExportError> {
        // Tiger Style: Clone required by Polars API (COW makes this cheap)
        let mut df_for_write = dataframe.clone();
        atomic::file(file_path, |file| {
            CsvWriter::new(file)
                .with_separator(options.csv_delimiter.as_byte())
                .include_header(options.include_header)
                .finish(&mut df_for_write)
                .map_err(|e| FileExportError::Export(e.to_string()))
        })
    }

    /// Export to JSON format
    ///
    /// See `export_csv` for Tiger Style notes on the clone requirement.
    async fn export_json(
        &self,
        dataframe: &DataFrame,
        file_path: &str,
    ) -> Result<(), FileExportError> {
        // Tiger Style: Clone required by Polars API (COW makes this cheap)
        let mut df_for_write = dataframe.clone();
        atomic::file(file_path, |file| {
            JsonWriter::new(file)
                .finish(&mut df_for_write)
                .map_err(|e| FileExportError::Export(e.to_string()))
        })
    }

    /// Export to Parquet format
    ///
    /// See `export_csv` for Tiger Style notes on the clone requirement.
    #[cfg(not(target_arch = "wasm32"))]
    async fn export_parquet(
        &self,
        dataframe: &DataFrame,
        file_path: &str,
    ) -> Result<(), FileExportError> {
        // Tiger Style: Clone required by Polars API (COW makes this cheap)
        let mut df_for_write = dataframe.clone();
        // Polars 0.53 defaults to Zstd compression which requires the zstd C library.
        // Use Snappy (pure Rust) for broad compatibility including WASM.
        atomic::file(file_path, |file| {
            ParquetWriter::new(file)
                .with_compression(ParquetCompression::Snappy)
                .finish(&mut df_for_write)
                .map(|_| ())
                .map_err(|e| FileExportError::Export(e.to_string()))
        })
    }

    /// Export to native Excel `.xlsx` format.
    async fn export_excel(
        &self,
        dataframe: &DataFrame,
        file_path: &str,
    ) -> Result<(), FileExportError> {
        Self::ensure_native_excel_path_is_xlsx(file_path)?;
        let mut dataframe = dataframe.clone();
        atomic::file(file_path, |file| {
            let mut workbook = rust_xlsxwriter::Workbook::new();
            let worksheet = workbook.add_worksheet();
            excel::write_dataframe(&mut dataframe, worksheet)?;
            let bytes = workbook
                .save_to_buffer()
                .map_err(|error| FileExportError::Export(error.to_string()))?;
            file.write_all(&bytes)
                .map_err(|error| FileExportError::FileWrite(error.to_string()))
        })
    }

    /// Export to bounded Seaglass-generated XML dataset format.
    async fn export_xml(
        &self,
        dataframe: &DataFrame,
        file_path: &str,
    ) -> Result<(), FileExportError> {
        let xml = crate::markup::dataframe_to_generated_xml(dataframe)
            .map_err(|error| FileExportError::Export(error.to_string()))?;
        atomic::file(file_path, |file| {
            file.write_all(xml.as_bytes())
                .map_err(|error| FileExportError::FileWrite(error.to_string()))
        })
    }

    /// Set default export options
    pub fn set_default_options(&mut self, options: ExportOptions) {
        self.default_options = options;
    }
}

impl Default for FileExportService {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
