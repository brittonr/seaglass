//! Tabular payload and file loaders backing `seaglass_runtime::diff`.

const SIDE_LEFT: &str = "left";
const SIDE_RIGHT: &str = "right";

/// Load in-memory CSV bytes into a backend-neutral `RuntimeTable`.
pub(crate) fn load_csv_table(
    bytes: &[u8],
    side: &'static str,
) -> Result<crate::RuntimeTable, super::types::TableDiffError> {
    let frame = seaglass_pipeline::executor::data_loading::load_csv_from_bytes(bytes, true)
        .map_err(|error| super::types::TableDiffError::LoadFailed {
            side,
            reason: error.to_string(),
        })?;
    frame_to_runtime_table(&frame, side)
}

/// Load in-memory JSON array or NDJSON bytes into a backend-neutral `RuntimeTable`.
pub(crate) fn load_json_table(
    bytes: &[u8],
    side: &'static str,
) -> Result<crate::RuntimeTable, super::types::TableDiffError> {
    let frame = seaglass_pipeline::executor::data_loading::load_json_from_bytes(bytes).map_err(
        |error| super::types::TableDiffError::LoadFailed {
            side,
            reason: error.to_string(),
        },
    )?;
    frame_to_runtime_table(&frame, side)
}

/// Load a CSV, JSON, Parquet, or Arrow IPC file into a backend-neutral `RuntimeTable`.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn load_tabular_file(
    path: &std::path::Path,
    side: &'static str,
) -> Result<crate::RuntimeTable, super::types::TableDiffError> {
    let config = build_load_config(path)?;
    let path_str = path
        .to_str()
        .ok_or_else(|| super::types::TableDiffError::LoadFailed {
            side,
            reason: "tabular file path is not valid UTF-8".to_string(),
        })?;
    let frame = seaglass_pipeline::executor::data_loading::load_data_from_file(path_str, &config)
        .map_err(|error| super::types::TableDiffError::LoadFailed {
        side,
        reason: error.to_string(),
    })?;
    frame_to_runtime_table(&frame, side)
}

#[cfg(not(target_arch = "wasm32"))]
fn build_load_config(
    path: &std::path::Path,
) -> Result<seaglass_pipeline::executor::data_loading::DataLoadConfig, super::types::TableDiffError>
{
    let ext = path
        .extension()
        .and_then(std::ffi::OsStr::to_str)
        .map(str::to_ascii_lowercase)
        .ok_or_else(|| super::types::TableDiffError::UnsupportedFormat {
            reason: "file path has no recognized tabular extension".to_string(),
        })?;
    debug_assert_ne!(ext, "");
    debug_assert_ne!(SIDE_LEFT, SIDE_RIGHT);
    let (format, csv_delimiter) = match ext.as_str() {
        "csv" => (
            seaglass_pipeline::executor::data_loading::DataFormat::Csv,
            b',',
        ),
        "tsv" => (
            seaglass_pipeline::executor::data_loading::DataFormat::Csv,
            b'\t',
        ),
        "json" | "ndjson" | "jsonl" => (
            seaglass_pipeline::executor::data_loading::DataFormat::Json,
            b',',
        ),
        "parquet" | "pq" => (
            seaglass_pipeline::executor::data_loading::DataFormat::Parquet,
            b',',
        ),
        "arrow" | "ipc" | "feather" => (
            seaglass_pipeline::executor::data_loading::DataFormat::Arrow,
            b',',
        ),
        other => {
            return Err(super::types::TableDiffError::UnsupportedFormat {
                reason: format!("extension '.{other}' is not supported for semantic table diff"),
            });
        }
    };
    Ok(seaglass_pipeline::executor::data_loading::DataLoadConfig {
        format,
        has_header: true,
        csv_delimiter,
        excel_sheet_name: None,
        json_row_pointer: None,
        json_column_paths: None,
        xml_row_path: None,
        xml_column_paths: None,
    })
}

fn frame_to_runtime_table(
    frame: &polars::prelude::DataFrame,
    side: &'static str,
) -> Result<crate::RuntimeTable, super::types::TableDiffError> {
    seaglass_pipeline::backend::polars::data_frame_to_runtime_table(frame).map_err(|error| {
        super::types::TableDiffError::LoadFailed {
            side,
            reason: error.to_string(),
        }
    })
}

pub(crate) const fn left_side_label() -> &'static str {
    SIDE_LEFT
}

pub(crate) const fn right_side_label() -> &'static str {
    SIDE_RIGHT
}
