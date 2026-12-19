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
#[cfg(target_arch = "wasm32")]
use crate::executor::transformations::row_ops::dataframe_to_json_array_string;
#[cfg(not(target_arch = "wasm32"))]
use crate::executor::transformations::row_ops::redacted_output_path_error_reason;
use crate::executor::transformations::row_ops::{
    ExportSink, ExportSinkRequest, EXPORT_FORMAT_ARROW, EXPORT_FORMAT_CSV, EXPORT_FORMAT_EXCEL,
    EXPORT_FORMAT_JSON, EXPORT_FORMAT_PARQUET,
};
use crate::executor::ExecutorError;
#[cfg(target_arch = "wasm32")]
use seaglass_data_io::formats::CsvDelimiter;
#[cfg(not(target_arch = "wasm32"))]
use seaglass_platform_core::download::payload::CsvFormulaPolicy;
use seaglass_platform_core::download::payload::Exported;
use std::sync::Arc;

/// Observed publications for one execution, shared only across its scheduled nodes.
/// The sort keys are semantic execution positions, never worker completion order.
#[derive(Debug, Default)]
pub(crate) struct ExportEffectLog(
    std::sync::Mutex<Vec<crate::executor::audit_receipt::ExportEffectReceipt>>,
);

impl ExportEffectLog {
    pub(crate) fn for_pipeline(pipeline: &crate::schema::Pipeline) -> Option<Arc<Self>> {
        pipeline
            .pipeline
            .iter()
            .any(|node| {
                node.transformations.iter().any(|transformation| {
                    transformation.enabled
                        && transformation.type_name
                            == seaglass_types::parsed::TransformationType::Export
                })
            })
            .then(|| Arc::new(Self::default()))
    }

    pub(crate) fn observed(
        log: &Option<Arc<Self>>,
    ) -> Vec<crate::executor::audit_receipt::ExportEffectReceipt> {
        log.as_ref().map_or_else(Vec::new, |log| log.published())
    }

    pub(crate) fn record(&self, effect: crate::executor::audit_receipt::ExportEffectReceipt) {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(effect);
    }

    fn published(&self) -> Vec<crate::executor::audit_receipt::ExportEffectReceipt> {
        let mut effects = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        effects.sort_by_key(|effect| {
            (
                effect.chunk_index,
                effect.node_index,
                effect.transformation_index,
            )
        });
        effects
    }
}

/// Compatibility adapter for existing export transformations.
#[derive(Debug, Default, Clone, Copy)]
pub struct DefaultExportSink;

impl ExportSink for DefaultExportSink {
    fn export(&mut self, request: ExportSinkRequest<'_>) -> Result<Exported<()>, ExecutorError> {
        validate_compatibility_output_path(request)?;

        match request.config.format.as_str() {
            EXPORT_FORMAT_CSV => export_as_csv(request),
            EXPORT_FORMAT_EXCEL => export_as_excel(request),
            EXPORT_FORMAT_JSON => export_as_json(request),
            EXPORT_FORMAT_PARQUET => export_as_parquet(request),
            EXPORT_FORMAT_ARROW => export_as_arrow(request),
            _ => Err(ExecutorError::TransformationFailed(format!(
                "Unsupported export format: {}",
                request.config.format
            ))),
        }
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
fn export_as_csv(request: ExportSinkRequest<'_>) -> Result<Exported<()>, ExecutorError> {
    #[cfg(target_arch = "wasm32")]
    {
        let mut df_clone = request.dataframe.clone();
        let csv_content =
            dataframe_to_csv_with_delimiter(&mut df_clone, request.config.csv_separator.clone())
                .map_err(|e| {
                    ExecutorError::TransformationFailed(format!("CSV export failed: {e}"))
                })?;
        let filename = request.config.output_path.as_path().to_string_lossy();

        trigger_browser_download(filename.as_ref(), &csv_content.content)?;
        Ok(Exported {
            content: (),
            csv_formula_policy: csv_content.csv_formula_policy,
        })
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
        .map_err(|e| ExecutorError::TransformationFailed(format!("CSV write failed: {e}")))?;
        Ok(Exported::csv((), CsvFormulaPolicy::Escape))
    }
}

/// Export DataFrame as Excel.
fn export_as_excel(request: ExportSinkRequest<'_>) -> Result<Exported<()>, ExecutorError> {
    #[cfg(target_arch = "wasm32")]
    {
        let mut df_clone = request.dataframe.clone();
        let csv_content = dataframe_to_csv_with_delimiter(&mut df_clone, CsvDelimiter::Comma)
            .map_err(|e| {
                ExecutorError::TransformationFailed(format!("Excel export failed: {e}"))
            })?;
        let excel_filename = browser_excel_filename(&request.config.output_path);

        trigger_browser_download(excel_filename.as_str(), &csv_content.content)?;
        Ok(Exported {
            content: (),
            csv_formula_policy: csv_content.csv_formula_policy,
        })
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut df_clone = request.dataframe.clone();
        // `io.output_format = "excel"` writes BIFF8 for a `.xls` path, so an `Export` to
        // `.xls` does the same instead of failing on the XLSX writer's path check.
        let is_legacy_xls = request
            .config
            .output_path
            .as_path()
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("xls"));
        if is_legacy_xls {
            crate::executor::data_format::write_xls_file_with_overwrite(
                &df_clone,
                &request.config.output_path,
                request.config.overwrite,
                None,
            )?;
        } else {
            crate::executor::data_format::write_excel_file_with_overwrite(
                &mut df_clone,
                &request.config.output_path,
                request.config.overwrite,
                None,
            )?;
        }
        Ok(Exported::other(()))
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
fn export_as_json(request: ExportSinkRequest<'_>) -> Result<Exported<()>, ExecutorError> {
    debug_assert_ne!(
        request.config.output_path.as_path().as_os_str().len(),
        0,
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
        Ok(Exported::other(()))
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        ensure_json_serializable(request.dataframe)?;
        let mut df_clone = request.dataframe.clone();
        crate::executor::data_format::write_json_file_with_overwrite(
            &mut df_clone,
            &request.config.output_path,
            request.config.overwrite,
        )
        .map_err(|e| ExecutorError::TransformationFailed(format!("JSON write failed: {e}")))?;
        Ok(Exported::other(()))
    }
}

/// Message Polars' JSON writer reports for `Object` columns.
#[cfg(not(target_arch = "wasm32"))]
const JSON_OBJECT_COLUMN_REJECTION: &str = "cannot write 'Object' datatype to json";

/// Reject frames Polars' JSON writer refuses before emitting any bytes.
///
/// An `Object` column is the only error the writer returns for an in-memory
/// frame (unsupported Arrow types panic in both paths, and its output is always
/// UTF-8). Checking dtypes here keeps the historical "JSON serialization
/// failed" error and leaves the target untouched without serializing twice.
#[cfg(not(target_arch = "wasm32"))]
fn ensure_json_serializable(dataframe: &polars::prelude::DataFrame) -> Result<(), ExecutorError> {
    if dataframe
        .columns()
        .iter()
        .any(|column| column.dtype().is_object())
    {
        return Err(ExecutorError::TransformationFailed(format!(
            "JSON serialization failed: {JSON_OBJECT_COLUMN_REJECTION}"
        )));
    }
    Ok(())
}

/// Export DataFrame as Parquet.
fn export_as_arrow(request: ExportSinkRequest<'_>) -> Result<Exported<()>, ExecutorError> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = request;
        return Err(ExecutorError::TransformationFailed(
            "Arrow IPC files are not written in the web build; use csv, json, or excel".to_string(),
        ));
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut df_clone = request.dataframe.clone();
        crate::executor::data_format::write_arrow_file(
            &mut df_clone,
            &request.config.output_path,
            request.config.overwrite,
        )
        .map_err(|e| ExecutorError::TransformationFailed(format!("Arrow IPC write failed: {e}")))?;
        Ok(Exported::other(()))
    }
}

fn export_as_parquet(request: ExportSinkRequest<'_>) -> Result<Exported<()>, ExecutorError> {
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
        .map_err(|e| ExecutorError::TransformationFailed(format!("Parquet write failed: {e}")))?;
        Ok(Exported::other(()))
    }
}
