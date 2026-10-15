//! Export operations for lazy execution pipeline.
//!
//! **Executor-managed**: Export bypasses the transformation registry because it
//! performs file I/O (writing CSV, JSON, Parquet) rather than returning a Polars `Expr`.
//!
//! Handles exporting DataFrames to various formats with platform-specific
//! implementations for web and native environments.

#[cfg(target_arch = "wasm32")]
use crate::executor::data_format::dataframe_to_csv_with_delimiter;
#[cfg(not(target_arch = "wasm32"))]
use crate::executor::output_path_policy::open_default_output_file;
use crate::executor::output_path_policy::RelativeOutputPath;
use crate::executor::ExecutorError;
use crate::schema::Transformation;
use polars::prelude::*;
use seaglass_data_io::formats::CsvDelimiter;

/// Functional core: convert a DataFrame to a JSON array string (in-memory, no file I/O).
///
/// Produces `[{"col": "val", ...}, ...]` — valid JSON readable by any parser.
#[cfg(target_arch = "wasm32")]
fn dataframe_to_json_string(df: &DataFrame) -> Result<String, ExecutorError> {
    crate::executor::transformations::row_ops::dataframe_to_json_array_string(df)
}

#[cfg(target_arch = "wasm32")]
fn trigger_browser_download(filename: &str, content: &str) -> Result<(), ExecutorError> {
    crate::services::pipeline_io_service::trigger_browser_download(filename, content)
        .map_err(|e| ExecutorError::TransformationFailed(format!("Browser download failed: {e}")))
}

/// Handles export operations for various file formats
pub struct ExportOperations;

impl ExportOperations {
    /// Create a new export operations handler
    pub fn new() -> Self {
        Self
    }

    /// Handle export transformation by determining format and calling appropriate method
    pub fn handle_export(
        &self,
        df: &DataFrame,
        transformation: &Transformation,
    ) -> Result<(), ExecutorError> {
        let mut sink = crate::export_effects::DefaultExportSink;
        crate::executor::transformations::row_ops::export_dataframe_with_sink(
            df,
            transformation,
            &mut sink,
        )
    }

    /// Export DataFrame as CSV with custom delimiter
    pub fn export_as_csv(
        &self,
        df: &DataFrame,
        output_path: &RelativeOutputPath,
        delimiter: CsvDelimiter,
    ) -> Result<(), ExecutorError> {
        #[cfg(target_arch = "wasm32")]
        {
            let mut df_clone = df.clone();
            let csv_content =
                dataframe_to_csv_with_delimiter(&mut df_clone, delimiter).map_err(|e| {
                    ExecutorError::TransformationFailed(format!("CSV export failed: {e}"))
                })?;
            let filename = output_path.as_path().to_string_lossy();

            trigger_browser_download(filename.as_ref(), &csv_content)?;
            Ok(())
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut file = open_default_output_file(output_path, false).map_err(|e| {
                ExecutorError::TransformationFailed(format!(
                    "Failed to create file '{}': {e}",
                    output_path.display()
                ))
            })?;

            // NOTE: polars writers require mutable ownership - unavoidable clone needed here
            let mut df_for_write = df.clone();
            CsvWriter::new(&mut file)
                .with_separator(delimiter.as_byte())
                .include_header(true)
                .finish(&mut df_for_write)
                .map_err(|e| {
                    ExecutorError::TransformationFailed(format!("CSV write failed: {e}"))
                })?;

            Ok(())
        }
    }

    /// Export DataFrame as JSON
    ///
    /// Writes a JSON array (`[{...}, {...}]`) — valid JSON readable by any parser.
    pub fn export_as_json(
        &self,
        df: &DataFrame,
        output_path: &RelativeOutputPath,
    ) -> Result<(), ExecutorError> {
        #[cfg(target_arch = "wasm32")]
        {
            let json_content = dataframe_to_json_string(df).map_err(|e| {
                ExecutorError::TransformationFailed(format!("JSON serialization failed: {e}"))
            })?;
            let filename = output_path.as_path().to_string_lossy();
            trigger_browser_download(filename.as_ref(), &json_content)?;
            Ok(())
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            let file = open_default_output_file(output_path, false).map_err(|e| {
                ExecutorError::TransformationFailed(format!(
                    "Failed to create file '{}': {e}",
                    output_path.display()
                ))
            })?;

            // NOTE: polars writers require mutable ownership - unavoidable clone needed here
            let mut df_for_write = df.clone();
            JsonWriter::new(file)
                .with_json_format(JsonFormat::Json)
                .finish(&mut df_for_write)
                .map_err(|e| {
                    ExecutorError::TransformationFailed(format!("JSON write failed: {e}"))
                })?;

            Ok(())
        }
    }

    /// Export DataFrame as Parquet
    pub fn export_as_parquet(
        &self,
        df: &DataFrame,
        output_path: &RelativeOutputPath,
    ) -> Result<(), ExecutorError> {
        #[cfg(target_arch = "wasm32")]
        {
            // Parquet not easily supported in browser, fallback to CSV
            self.export_as_csv(df, output_path, CsvDelimiter::default())
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            let file = open_default_output_file(output_path, false).map_err(|e| {
                ExecutorError::TransformationFailed(format!(
                    "Failed to create file '{}': {e}",
                    output_path.display()
                ))
            })?;

            // NOTE: polars writers require mutable ownership - unavoidable clone needed here
            let mut df_for_write = df.clone();
            // Polars 0.53 defaults to Zstd compression (requires zstd C library).
            // Use Snappy (pure Rust) for WASM compatibility.
            ParquetWriter::new(file)
                .with_compression(ParquetCompression::Snappy)
                .finish(&mut df_for_write)
                .map_err(|e| {
                    ExecutorError::TransformationFailed(format!("Parquet write failed: {e}"))
                })?;

            Ok(())
        }
    }
}

impl Default for ExportOperations {
    fn default() -> Self {
        Self::new()
    }
}
