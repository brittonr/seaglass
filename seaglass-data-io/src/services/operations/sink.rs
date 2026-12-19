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
use seaglass_platform_core::download::payload::Exported;
use std::io::Write;

mod atomic;
#[cfg(not(target_arch = "wasm32"))]
mod biff8;
mod download;
mod excel;
mod model;
mod string;
mod support;
mod temporal;

#[cfg(not(target_arch = "wasm32"))]
pub use biff8::{
    MAX_XLS_CELLS, MAX_XLS_COLUMNS, MAX_XLS_INPUT_BUDGET, MAX_XLS_ROWS, MAX_XLS_WORKBOOK_BYTES,
    encode_biff8_dataframe,
};
pub use download::{DownloadRequest, DownloadRequestError, DownloadRequestInput};
pub use excel::write_dataframe_to_worksheet;
pub use crate::formats::CsvDelimiter;
pub use model::{ExportOptions, FileExportError, validate_worksheet_name};
pub use temporal::{ExcelTemporal, ExcelTemporalFormats, ExcelTemporalKind, excel_temporal};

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
    ) -> Result<Exported<()>, FileExportError> {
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
    ) -> Result<Exported<()>, FileExportError> {
        ensure_tabular_path_supported(file_path)
            .map_err(|error| FileExportError::UnsupportedFormat(error.to_string()))?;
        let sink_boundary = Self::sink_boundary(&format);
        Self::ensure_sink_supported(sink_boundary)?;

        // Explicit handling for all super::FileFormat variants instead of catch-all.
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
        }?;
        Ok(match format {
            super::FileFormat::Csv => Exported::csv((), options.csv_formula_policy),
            _ => Exported::other(()),
        })
    }

    /// Export to CSV format
    ///
    /// # Clone requirement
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
        let mut df_for_write =
            seaglass_dataframe_model::csv_formula::apply_csv_formula_policy_with_header(
                dataframe,
                options.csv_formula_policy,
                options.include_header,
            )
            .map_err(|error| FileExportError::Export(error.to_string()))?;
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
    /// See `export_csv` for the clone requirement.
    async fn export_json(
        &self,
        dataframe: &DataFrame,
        file_path: &str,
    ) -> Result<(), FileExportError> {
        let json_format = std::path::Path::new(file_path)
            .extension()
            .and_then(|extension| extension.to_str())
            .filter(|extension| {
                extension.eq_ignore_ascii_case("jsonl") || extension.eq_ignore_ascii_case("ndjson")
            })
            .map_or(JsonFormat::Json, |_| JsonFormat::JsonLines);
        // Clone required by Polars API (COW makes this cheap)
        let mut df_for_write = dataframe.clone();
        atomic::file(file_path, |file| {
            JsonWriter::new(file)
                .with_json_format(json_format)
                .finish(&mut df_for_write)
                .map_err(|e| FileExportError::Export(e.to_string()))
        })
    }

    /// Export to Parquet format
    ///
    /// See `export_csv` for the clone requirement.
    #[cfg(not(target_arch = "wasm32"))]
    async fn export_parquet(
        &self,
        dataframe: &DataFrame,
        file_path: &str,
    ) -> Result<(), FileExportError> {
        // Clone required by Polars API (COW makes this cheap)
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

    /// Export to native Excel `.xlsx` or BIFF8 `.xls` format.
    async fn export_excel(
        &self,
        dataframe: &DataFrame,
        file_path: &str,
    ) -> Result<(), FileExportError> {
        let extension = std::path::Path::new(file_path)
            .extension()
            .and_then(|extension| extension.to_str());
        if extension.is_some_and(|extension| extension.eq_ignore_ascii_case("xls")) {
            #[cfg(not(target_arch = "wasm32"))]
            {
                let bytes = encode_biff8_dataframe(dataframe, None)?;
                return atomic::file(file_path, |file| {
                    file.write_all(&bytes)
                        .map_err(|error| FileExportError::FileWrite(error.to_string()))
                });
            }
            #[cfg(target_arch = "wasm32")]
            return Err(FileExportError::UnsupportedFormat(
                "BIFF8 export is native-only".to_string(),
            ));
        }
        Self::ensure_native_excel_path_is_xlsx(file_path)?;
        atomic::file(file_path, |file| {
            let mut workbook = rust_xlsxwriter::Workbook::new();
            let worksheet = workbook.add_worksheet();
            write_dataframe_to_worksheet(dataframe, worksheet)?;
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
