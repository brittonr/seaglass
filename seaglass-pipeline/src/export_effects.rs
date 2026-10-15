//! Shell adapters for export transformation side effects.
//!
//! The row-operation executor builds and validates export requests; this module owns the
//! compatibility side effects for browser downloads and native file writes.
//!
//! r[impl platform-compat.pipeline-download-shell-boundary]

#[cfg(target_arch = "wasm32")]
use crate::executor::data_format::dataframe_to_csv_with_delimiter;
#[cfg(not(target_arch = "wasm32"))]
use crate::executor::output_path_policy::validate_default_output_path;
#[cfg(target_arch = "wasm32")]
use crate::executor::output_path_policy::RelativeOutputPath;
#[cfg(not(target_arch = "wasm32"))]
use crate::executor::transformations::row_ops::redacted_output_path_error_reason;
use crate::executor::transformations::row_ops::{
    dataframe_to_json_array_string, ExportSink, ExportSinkRequest, EXPORT_FORMAT_CSV,
    EXPORT_FORMAT_EXCEL, EXPORT_FORMAT_JSON, EXPORT_FORMAT_PARQUET,
};
use crate::executor::ExecutorError;
#[cfg(target_arch = "wasm32")]
use seaglass_data_io::formats::CsvDelimiter;

/// Compatibility adapter for existing export transformations.
#[derive(Debug, Default, Clone, Copy)]
pub struct DefaultExportSink;

impl ExportSink for DefaultExportSink {
    fn export(&mut self, request: ExportSinkRequest<'_>) -> Result<(), ExecutorError> {
        validate_compatibility_output_path(request)?;

        match request.config.format.as_str() {
            EXPORT_FORMAT_CSV => export_as_csv(request)?,
            EXPORT_FORMAT_EXCEL => export_as_excel(request)?,
            EXPORT_FORMAT_JSON => export_as_json(request)?,
            EXPORT_FORMAT_PARQUET => export_as_parquet(request)?,
            _ => {
                return Err(ExecutorError::TransformationFailed(format!(
                    "Unsupported export format: {}",
                    request.config.format
                )));
            }
        }

        Ok(())
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn validate_compatibility_output_path(request: ExportSinkRequest<'_>) -> Result<(), ExecutorError> {
    validate_default_output_path(&request.config.output_path, request.config.overwrite)
        .map(|_validated_path| ())
        .map_err(|error| {
            let reason = redacted_output_path_error_reason(error);
            ExecutorError::TransformationFailed(format!(
                "Export transformation rejected output_path authority: {reason}"
            ))
        })
}

#[cfg(target_arch = "wasm32")]
fn validate_compatibility_output_path(
    _request: ExportSinkRequest<'_>,
) -> Result<(), ExecutorError> {
    Ok(())
}

#[cfg(target_arch = "wasm32")]
fn trigger_browser_download(filename: &str, content: &str) -> Result<(), ExecutorError> {
    crate::services::pipeline_io_service::trigger_browser_download(filename, content)
        .map_err(|e| ExecutorError::TransformationFailed(format!("Browser download failed: {e}")))
}

/// Export DataFrame as CSV with custom delimiter.
fn export_as_csv(request: ExportSinkRequest<'_>) -> Result<(), ExecutorError> {
    #[cfg(target_arch = "wasm32")]
    {
        let mut df_clone = request.dataframe.clone();
        let csv_content =
            dataframe_to_csv_with_delimiter(&mut df_clone, request.config.csv_separator.clone())
                .map_err(|e| {
                    ExecutorError::TransformationFailed(format!("CSV export failed: {e}"))
                })?;
        let filename = request.config.output_path.as_path().to_string_lossy();

        trigger_browser_download(filename.as_ref(), &csv_content)?;
        Ok(())
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut df_clone = request.dataframe.clone();
        crate::executor::data_format::write_csv_file_with_delimiter_and_overwrite(
            &mut df_clone,
            &request.config.output_path,
            request.config.csv_separator.clone(),
            request.config.overwrite,
        )
        .map_err(|e| ExecutorError::TransformationFailed(format!("CSV write failed: {e}")))
    }
}

/// Export DataFrame as Excel.
fn export_as_excel(request: ExportSinkRequest<'_>) -> Result<(), ExecutorError> {
    #[cfg(target_arch = "wasm32")]
    {
        let mut df_clone = request.dataframe.clone();
        let csv_content = dataframe_to_csv_with_delimiter(&mut df_clone, CsvDelimiter::Comma)
            .map_err(|e| {
                ExecutorError::TransformationFailed(format!("Excel export failed: {e}"))
            })?;
        let excel_filename = browser_excel_filename(&request.config.output_path);

        trigger_browser_download(excel_filename.as_str(), &csv_content)?;
        Ok(())
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut df_clone = request.dataframe.clone();
        crate::executor::data_format::write_excel_file_with_overwrite(
            &mut df_clone,
            &request.config.output_path,
            request.config.overwrite,
        )
    }
}

#[cfg(target_arch = "wasm32")]
fn browser_excel_filename(output_path: &RelativeOutputPath) -> String {
    let output_path_text = output_path.as_path().to_string_lossy();
    if output_path_text.ends_with(".xlsx") {
        output_path_text.to_string()
    } else {
        format!("{}.xlsx", output_path_text.trim_end_matches(".csv"))
    }
}

/// Export DataFrame as JSON.
fn export_as_json(request: ExportSinkRequest<'_>) -> Result<(), ExecutorError> {
    debug_assert!(
        !request.config.output_path.as_path().as_os_str().is_empty(),
        "JSON output path must not be empty"
    );
    debug_assert_eq!(
        request.dataframe.width(),
        request.dataframe.get_column_names().len(),
        "DataFrame width must match columns"
    );

    #[cfg(target_arch = "wasm32")]
    {
        let json_content = dataframe_to_json_array_string(request.dataframe)?;
        let filename = request.config.output_path.as_path().to_string_lossy();
        trigger_browser_download(filename.as_ref(), &json_content)?;
        Ok(())
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        let _validated_json = dataframe_to_json_array_string(request.dataframe)?;
        let mut df_clone = request.dataframe.clone();
        crate::executor::data_format::write_json_file_with_overwrite(
            &mut df_clone,
            &request.config.output_path,
            request.config.overwrite,
        )
        .map_err(|e| ExecutorError::TransformationFailed(format!("JSON write failed: {e}")))
    }
}

/// Export DataFrame as Parquet.
fn export_as_parquet(request: ExportSinkRequest<'_>) -> Result<(), ExecutorError> {
    #[cfg(target_arch = "wasm32")]
    {
        // Parquet is not supported directly in the browser compatibility path.
        export_as_csv(request)
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut df_clone = request.dataframe.clone();
        crate::executor::data_format::write_parquet_file_with_overwrite(
            &mut df_clone,
            &request.config.output_path,
            request.config.overwrite,
        )
        .map_err(|e| ExecutorError::TransformationFailed(format!("Parquet write failed: {e}")))
    }
}
