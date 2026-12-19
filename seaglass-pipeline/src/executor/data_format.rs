//! Data output formatting and file writing.
//!
//! Functional core (in-memory conversions) and imperative shell (file I/O)
//! for converting DataFrames to CSV, XML, Excel, Parquet, and JSON.

use super::ExecutorError;
use crate::schema::IoConfig;
use polars::prelude::*;
#[cfg(not(target_arch = "wasm32"))]
use rust_xlsxwriter::Workbook;
use seaglass_kernel::pipeline::config::ParquetCompression as ConfigParquetCompression;
use std::fs::{File, OpenOptions};
use std::io::{Cursor, Write};
use std::sync::atomic::{AtomicU64, Ordering};

use super::data_loading::{ensure_tabular_boundary_supported, DataFormat};
use super::output_path_policy::{validate_default_output_path, RelativeOutputPath};
use seaglass_data_io::file_formats::{
    ensure_tabular_path_supported, TabularFileDirection,
    PRESERVES_TABULAR_DATA_IO_UNSUPPORTED_REASON,
};
use seaglass_data_io::formats::CsvDelimiter;
use seaglass_platform_core::download::payload::{CsvFormulaPolicy, Exported};
#[cfg(target_arch = "wasm32")]
use tracing::warn;

const DEFAULT_NATIVE_SINK_MAX_ROWS: usize = 1_000_000;
const DEFAULT_NATIVE_SINK_MAX_COLUMNS: usize = 10_000;
const DEFAULT_NATIVE_SINK_MAX_SCHEMA_FIELDS: usize = DEFAULT_NATIVE_SINK_MAX_COLUMNS;
const DEFAULT_NATIVE_SINK_MAX_ESTIMATED_BYTES: usize = 200_000_000;
const NATIVE_OUTPUT_TEMP_EXTENSION: &str = "tmp";

static NATIVE_OUTPUT_TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Functional core: determine the output file path from IO configuration.
pub fn determine_output_path(io_config: &IoConfig) -> String {
    io_config.output_file().unwrap_or("output.csv").to_string()
}

/// Canonical native file output sink format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeFileSinkFormat {
    Csv,
    Parquet,
    Json,
    Xlsx,
    Xls,
    Xml,
    /// Arrow IPC (`.arrow`, `.ipc`, `.feather`); native only.
    Arrow,
}

impl NativeFileSinkFormat {
    fn from_requested(format: &str) -> Result<Self, ExecutorError> {
        match format.trim().to_ascii_lowercase().as_str() {
            "csv" => Ok(Self::Csv),
            "parquet" => Ok(Self::Parquet),
            "json" => Ok(Self::Json),
            "excel" | "xlsx" => Ok(Self::Xlsx),
            "xls" => Ok(Self::Xls),
            "xml" => Ok(Self::Xml),
            "arrow" | "ipc" | "feather" => Ok(Self::Arrow),
            "yaml" | "yml" | "toml" => Err(ExecutorError::UnsupportedFormat(
                "format is not part of the CSV/Parquet/Excel/JSON/generated XML tabular source/sink matrix".to_string(),
            )),
            "pr" | "prb" | "preserves" => Err(ExecutorError::UnsupportedFormat(
                PRESERVES_TABULAR_DATA_IO_UNSUPPORTED_REASON.to_string(),
            )),
            _ => Err(ExecutorError::UnsupportedFormat(format.to_string())),
        }
    }

    const fn data_format(self) -> Option<DataFormat> {
        match self {
            Self::Csv => Some(DataFormat::Csv),
            Self::Parquet => Some(DataFormat::Parquet),
            Self::Xlsx | Self::Xls => Some(DataFormat::Excel),
            Self::Json | Self::Xml => None,
            Self::Arrow => Some(DataFormat::Arrow),
        }
    }
}

/// DataFrame sink payload shape used by pure policy checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NativeFileSinkShape {
    pub row_count: usize,
    pub column_count: usize,
    pub schema_field_count: usize,
    pub estimated_byte_count: usize,
    pub has_empty_column_name: bool,
}

impl NativeFileSinkShape {
    pub fn from_dataframe(dataframe: &DataFrame) -> Self {
        let row_count = dataframe.height();
        let column_count = dataframe.width();
        let schema_field_count = dataframe.columns().len();
        let estimated_byte_count = dataframe.estimated_size();
        let has_empty_column_name = dataframe
            .columns()
            .iter()
            .any(|column| column.name().as_str().trim().is_empty());
        Self {
            row_count,
            column_count,
            schema_field_count,
            estimated_byte_count,
            has_empty_column_name,
        }
    }
}

/// Configurable native output sink bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NativeFileSinkLimits {
    pub max_rows: usize,
    pub max_columns: usize,
    pub max_schema_fields: usize,
    pub max_estimated_bytes: usize,
}

impl Default for NativeFileSinkLimits {
    fn default() -> Self {
        Self {
            max_rows: DEFAULT_NATIVE_SINK_MAX_ROWS,
            max_columns: DEFAULT_NATIVE_SINK_MAX_COLUMNS,
            max_schema_fields: DEFAULT_NATIVE_SINK_MAX_SCHEMA_FIELDS,
            max_estimated_bytes: DEFAULT_NATIVE_SINK_MAX_ESTIMATED_BYTES,
        }
    }
}

/// Named target for DataFrame file output.
#[derive(Debug, Clone, Copy)]
pub struct DataFrameWriteTarget<'a> {
    pub file_path: &'a RelativeOutputPath,
    pub format: &'a str,
    pub allow_overwrite: bool,
    pub limits: NativeFileSinkLimits,
    /// Worksheet name for an Excel sink; `None` uses the writer's default sheet.
    pub sheet_name: Option<&'a str>,
}

impl<'a> DataFrameWriteTarget<'a> {
    pub fn new(file_path: &'a RelativeOutputPath, format: &'a str) -> Self {
        Self {
            file_path,
            format,
            allow_overwrite: false,
            limits: NativeFileSinkLimits::default(),
            sheet_name: None,
        }
    }

    pub fn with_overwrite(mut self, allow_overwrite: bool) -> Self {
        self.allow_overwrite = allow_overwrite;
        self
    }

    pub fn with_limits(mut self, limits: NativeFileSinkLimits) -> Self {
        self.limits = limits;
        self
    }

    pub fn with_sheet_name(mut self, sheet_name: Option<&'a str>) -> Self {
        self.sheet_name = sheet_name;
        self
    }
}

/// Pure native output sink policy request.
#[derive(Debug, Clone, Copy)]
pub struct NativeFileSinkPolicyRequest<'a> {
    pub file_path: &'a RelativeOutputPath,
    pub format: &'a str,
    pub allow_overwrite: bool,
    pub limits: NativeFileSinkLimits,
    pub shape: NativeFileSinkShape,
    pub sheet_name: Option<&'a str>,
}

impl<'a> NativeFileSinkPolicyRequest<'a> {
    pub fn new(target: DataFrameWriteTarget<'a>, shape: NativeFileSinkShape) -> Self {
        Self {
            file_path: target.file_path,
            format: target.format,
            allow_overwrite: target.allow_overwrite,
            limits: target.limits,
            shape,
            sheet_name: target.sheet_name,
        }
    }
}

/// Explicit native sink plan produced before file-system effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NativeFileSinkPlan<'a> {
    pub file_path: &'a RelativeOutputPath,
    pub format: NativeFileSinkFormat,
    pub allow_overwrite: bool,
    pub sheet_name: Option<&'a str>,
}

/// Functional core: plan a native file sink before writer construction or file I/O.
pub fn plan_native_file_sink(
    request: NativeFileSinkPolicyRequest<'_>,
) -> Result<NativeFileSinkPlan<'_>, ExecutorError> {
    if request.file_path.as_path().as_os_str().is_empty() {
        return Err(ExecutorError::Configuration(
            "Output file path must not be empty".to_string(),
        ));
    }
    ensure_tabular_path_supported(request.file_path.as_path().to_string_lossy().as_ref())
        .map_err(|error| ExecutorError::UnsupportedFormat(error.to_string()))?;
    let format = if request.format.trim().eq_ignore_ascii_case("excel")
        && request
            .file_path
            .as_path()
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("xls"))
    {
        NativeFileSinkFormat::Xls
    } else {
        NativeFileSinkFormat::from_requested(request.format)?
    };
    if matches!(
        format,
        NativeFileSinkFormat::Xls | NativeFileSinkFormat::Xlsx
    ) {
        let expected = if format == NativeFileSinkFormat::Xls {
            "xls"
        } else {
            "xlsx"
        };
        let actual = request
            .file_path
            .as_path()
            .extension()
            .and_then(|extension| extension.to_str());
        if !actual.is_some_and(|extension| extension.eq_ignore_ascii_case(expected)) {
            return Err(ExecutorError::UnsupportedFormat(format!(
                "Excel {expected} sink requires a .{expected} output path"
            )));
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    if format == NativeFileSinkFormat::Xls {
        let cells = request
            .shape
            .row_count
            .saturating_add(1)
            .saturating_mul(request.shape.column_count);
        if request.shape.row_count >= seaglass_data_io::sink::MAX_XLS_ROWS
            || request.shape.column_count > seaglass_data_io::sink::MAX_XLS_COLUMNS
            || cells > seaglass_data_io::sink::MAX_XLS_CELLS
            || request.shape.estimated_byte_count > seaglass_data_io::sink::MAX_XLS_INPUT_BUDGET
        {
            return Err(ExecutorError::Configuration(
                "BIFF8 workbook exceeds native .xls dimensions or byte budget".to_string(),
            ));
        }
    }
    validate_native_sink_shape(request.shape, request.limits)?;
    Ok(NativeFileSinkPlan {
        file_path: request.file_path,
        format,
        allow_overwrite: request.allow_overwrite,
        sheet_name: request.sheet_name,
    })
}

/// Compatibility API: validate a native file sink request and return its format.
pub fn validate_native_file_sink_request(
    request: NativeFileSinkPolicyRequest<'_>,
) -> Result<NativeFileSinkFormat, ExecutorError> {
    plan_native_file_sink(request).map(|plan| plan.format)
}

fn validate_native_sink_shape(
    shape: NativeFileSinkShape,
    limits: NativeFileSinkLimits,
) -> Result<(), ExecutorError> {
    if shape.has_empty_column_name {
        return Err(ExecutorError::Configuration(format!(
            "native file sink schema contains an empty column name ({})",
            super::errors::EMPTY_COLUMN_NAME_HINT
        )));
    }
    if shape.row_count > limits.max_rows {
        return Err(ExecutorError::OutputRowLimitExceeded {
            rows: saturating_usize_to_u64(shape.row_count),
            limit: saturating_usize_to_u64(limits.max_rows),
        });
    }
    if shape.column_count > limits.max_columns {
        return Err(ExecutorError::Configuration(format!(
            "native file sink has {} columns, exceeding limit {}",
            shape.column_count, limits.max_columns
        )));
    }
    if shape.schema_field_count > limits.max_schema_fields {
        return Err(ExecutorError::Configuration(format!(
            "native file sink has {} schema fields, exceeding limit {}",
            shape.schema_field_count, limits.max_schema_fields
        )));
    }
    if shape.estimated_byte_count > limits.max_estimated_bytes {
        return Err(ExecutorError::MemoryBudgetExceeded {
            requested_bytes: saturating_usize_to_u64(shape.estimated_byte_count),
            limit_bytes: saturating_usize_to_u64(limits.max_estimated_bytes),
        });
    }
    Ok(())
}

fn saturating_usize_to_u64(value: usize) -> u64 {
    match u64::try_from(value) {
        Ok(converted) => converted,
        Err(_) => u64::MAX,
    }
}

/// Imperative shell: save output DataFrame to file.
pub fn save_output(
    df: &mut DataFrame,
    pipeline: &crate::schema::Pipeline,
) -> Result<Exported<()>, ExecutorError> {
    save_output_with_overwrite(df, pipeline, false, NativeFileSinkLimits::default())
}

/// Imperative shell: write the rejected-rows frame, choosing the format from its extension.
pub fn write_rejected_rows(
    df: &mut DataFrame,
    path: &str,
    allow_overwrite: bool,
) -> Result<seaglass_platform_core::download::payload::Exported<()>, ExecutorError> {
    debug_assert_ne!(path.len(), 0, "rejected-rows path must not be empty");
    let relative = RelativeOutputPath::try_from(path)?;
    let extension = path
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let format = match extension.as_str() {
        "csv" => "csv",
        "json" => "json",
        "parquet" => "parquet",
        "arrow" | "ipc" | "feather" => "arrow",
        "xlsx" | "xls" => "excel",
        _ => {
            return Err(ExecutorError::UnsupportedFormat(format!(
                "rejected-rows output '{path}' needs a .csv, .json, .parquet, .arrow, .ipc, .feather, .xlsx, or .xls extension"
            )))
        }
    };
    let target = DataFrameWriteTarget::new(&relative, format)
        .with_overwrite(allow_overwrite)
        .with_limits(NativeFileSinkLimits::default());
    let shape = NativeFileSinkShape::from_dataframe(df);
    let plan = plan_native_file_sink(NativeFileSinkPolicyRequest::new(target, shape))?;
    write_planned_dataframe_to_file(df, plan)
}

pub(crate) fn save_output_with_overwrite(
    df: &mut DataFrame,
    pipeline: &crate::schema::Pipeline,
    allow_overwrite: bool,
    limits: NativeFileSinkLimits,
) -> Result<Exported<()>, ExecutorError> {
    let output_path = determine_output_path(&pipeline.io);
    let relative_output_path = RelativeOutputPath::try_from(output_path)?;
    let target =
        DataFrameWriteTarget::new(&relative_output_path, pipeline.io.output_format.as_str())
            .with_overwrite(allow_overwrite)
            .with_limits(limits)
            .with_sheet_name(pipeline.io.excel_sheet_name.as_deref());
    let shape = NativeFileSinkShape::from_dataframe(df);
    let plan = plan_native_file_sink(NativeFileSinkPolicyRequest::new(target, shape))?;
    if plan.format == NativeFileSinkFormat::Csv {
        let delimiter = super::data_loading::pipeline_csv_delimiter(&pipeline.io.delimiter)?;
        ensure_tabular_boundary_supported(&DataFormat::Csv, TabularFileDirection::Sink)?;
        write_csv_file_with_delimiter_and_overwrite(
            df,
            plan.file_path,
            seaglass_data_io::formats::CsvDelimiter::Custom(char::from(delimiter)),
            plan.allow_overwrite,
        )?;
        return Ok(Exported::csv((), CsvFormulaPolicy::Escape));
    }
    let compression = pipeline
        .io
        .parquet_options
        .map_or(ConfigParquetCompression::Snappy, |options| {
            options.compression
        });
    write_planned_dataframe_to_file_with_compression(df, plan, compression)
}

/// Imperative shell: write DataFrame to file based on format.
pub fn write_dataframe_to_file(
    df: &mut DataFrame,
    target: DataFrameWriteTarget<'_>,
) -> Result<Exported<()>, ExecutorError> {
    let shape = NativeFileSinkShape::from_dataframe(df);
    let plan = plan_native_file_sink(NativeFileSinkPolicyRequest::new(target, shape))?;
    write_planned_dataframe_to_file(df, plan)
}

/// Imperative shell: execute an already planned native file sink.
pub fn write_planned_dataframe_to_file(
    df: &mut DataFrame,
    plan: NativeFileSinkPlan<'_>,
) -> Result<Exported<()>, ExecutorError> {
    write_planned_dataframe_to_file_with_compression(df, plan, ConfigParquetCompression::Snappy)
}

fn write_planned_dataframe_to_file_with_compression(
    df: &mut DataFrame,
    plan: NativeFileSinkPlan<'_>,
    compression: ConfigParquetCompression,
) -> Result<Exported<()>, ExecutorError> {
    ensure_output_format_supported(plan.format)?;
    validate_default_output_path(plan.file_path, plan.allow_overwrite)?;

    match plan.format {
        NativeFileSinkFormat::Csv => {
            write_csv_file_with_overwrite(df, plan.file_path, plan.allow_overwrite)
        }
        NativeFileSinkFormat::Parquet => {
            write_parquet_file_with_codec(df, plan.file_path, plan.allow_overwrite, compression)
        }
        NativeFileSinkFormat::Json => {
            write_json_file_with_overwrite(df, plan.file_path, plan.allow_overwrite)
        }
        NativeFileSinkFormat::Xlsx => write_excel_file_with_overwrite(
            df,
            plan.file_path,
            plan.allow_overwrite,
            plan.sheet_name,
        ),
        NativeFileSinkFormat::Xls => {
            write_xls_file_with_overwrite(df, plan.file_path, plan.allow_overwrite, plan.sheet_name)
        }
        NativeFileSinkFormat::Xml => {
            write_xml_file_with_overwrite(df, plan.file_path, plan.allow_overwrite)
        }
        NativeFileSinkFormat::Arrow => {
            write_arrow_file_with_overwrite(df, plan.file_path, plan.allow_overwrite)
        }
    }?;
    Ok(match plan.format {
        NativeFileSinkFormat::Csv => Exported::csv((), CsvFormulaPolicy::Escape),
        _ => Exported::other(()),
    })
}

fn ensure_output_format_supported(format: NativeFileSinkFormat) -> Result<(), ExecutorError> {
    match format.data_format() {
        Some(data_format) => {
            ensure_tabular_boundary_supported(&data_format, TabularFileDirection::Sink)
        }
        None => Ok(()),
    }
}

fn temporary_native_output_path(
    target: &RelativeOutputPath,
) -> Result<RelativeOutputPath, ExecutorError> {
    let sequence = NATIVE_OUTPUT_TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let suffix = format!(
        ".{}.{}.{}",
        std::process::id(),
        sequence,
        NATIVE_OUTPUT_TEMP_EXTENSION
    );
    target.with_appended_suffix(&suffix)
}

fn atomic_default_output_file(
    target: &RelativeOutputPath,
    allow_overwrite: bool,
    write: impl FnOnce(&mut File) -> Result<(), ExecutorError>,
) -> Result<(), ExecutorError> {
    let resolved_target = validate_default_output_path(target, allow_overwrite)?;
    // A directory can never be a published file. With `--overwrite` the policy check above
    // admits it (the staged writer treats a directory temp path as an I/O failure), and the
    // rename then reports a bare `Is a directory (os error 21)`.
    if resolved_target.is_dir() {
        return Err(ExecutorError::OutputPathRejected {
            path: target.as_path().to_path_buf(),
            reason: "output path is a directory".to_string(),
        });
    }
    let temp_target = temporary_native_output_path(target)?;
    if temp_target.as_path().exists() {
        std::fs::remove_file(temp_target.as_path()).map_err(ExecutorError::from)?;
    }
    let resolved_temp = validate_default_output_path(&temp_target, false)?;

    let mut temp_file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&resolved_temp)
        .map_err(ExecutorError::from)?;
    let write_result = write(&mut temp_file).and_then(|()| {
        temp_file
            .sync_all()
            .map_err(|error| ExecutorError::IoError(error.to_string()))
    });
    drop(temp_file);

    if let Err(error) = write_result {
        if resolved_temp.exists() {
            std::fs::remove_file(&resolved_temp).map_err(ExecutorError::from)?;
        }
        return Err(error);
    }

    // A preflight existence check alone races another writer. The staged file
    // and target share a directory, so linking publishes atomically without
    // replacing a target created after validation.
    let publish = if allow_overwrite {
        std::fs::rename(&resolved_temp, &resolved_target)
    } else {
        std::fs::hard_link(&resolved_temp, &resolved_target)
    };
    if !allow_overwrite || publish.is_err() {
        std::fs::remove_file(&resolved_temp).map_err(ExecutorError::from)?;
    }
    publish.map_err(ExecutorError::from)
}

/// Imperative shell: write DataFrame as CSV format.
pub fn write_csv_file(
    df: &mut DataFrame,
    path: &RelativeOutputPath,
) -> Result<Exported<()>, ExecutorError> {
    write_csv_file_with_overwrite(df, path, false)?;
    Ok(Exported::csv((), CsvFormulaPolicy::Escape))
}

pub(crate) fn write_csv_file_with_overwrite(
    df: &mut DataFrame,
    path: &RelativeOutputPath,
    allow_overwrite: bool,
) -> Result<(), ExecutorError> {
    write_csv_file_with_delimiter_and_overwrite(df, path, CsvDelimiter::Comma, allow_overwrite)
}

pub(crate) fn write_csv_file_with_delimiter_and_overwrite(
    df: &mut DataFrame,
    path: &RelativeOutputPath,
    delimiter: CsvDelimiter,
    allow_overwrite: bool,
) -> Result<(), ExecutorError> {
    // RT-3: neutralize spreadsheet formula leaders in string cells before
    // serialization. Numeric columns stay unchanged.
    let mut write_df = seaglass_dataframe_model::csv_formula::apply_csv_formula_policy(
        df,
        seaglass_platform_core::download::payload::CsvFormulaPolicy::Escape,
    )
    .map_err(|error| {
        ExecutorError::DataLoading(format!("Failed to apply CSV formula policy: {error}"))
    })?;
    reject_nested_columns(&write_df, "CSV")?;
    atomic_default_output_file(path, allow_overwrite, |file| {
        CsvWriter::new(file)
            .with_separator(delimiter.as_byte())
            .include_header(true)
            .finish(&mut write_df)
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to write CSV: {e}")))
    })
}

/// Functional core: flat text/spreadsheet sinks cannot store nested columns.
///
/// Polars reports only `CSV format does not support nested data`, which does not say which
/// column or where it came from (a `Split` without `index` turns its column into a list), and
/// the Excel sink used to stringify such a column, so a read-back returned text instead of a
/// list.
fn reject_nested_columns(df: &DataFrame, format: &str) -> Result<(), ExecutorError> {
    let nested: Vec<&str> = df
        .columns()
        .iter()
        .filter(|column| {
            matches!(
                column.dtype(),
                DataType::List(_) | DataType::Array(_, _) | DataType::Struct(_)
            )
        })
        .map(|column| column.name().as_str())
        .collect();
    if nested.is_empty() {
        return Ok(());
    }
    let names = nested
        .iter()
        .map(|name| format!("'{name}'"))
        .collect::<Vec<_>>()
        .join(", ");
    Err(ExecutorError::UnsupportedFormat(format!(
        "{format} output cannot store nested data: column(s) {names} hold list/struct values; set `index` on a `Split` or write parquet"
    )))
}

/// Imperative shell: write DataFrame as Parquet format.
pub fn write_parquet_file(
    df: &mut DataFrame,
    path: &RelativeOutputPath,
) -> Result<(), ExecutorError> {
    write_parquet_file_with_overwrite(df, path, false)
}

pub(crate) fn write_parquet_file_with_overwrite(
    df: &mut DataFrame,
    path: &RelativeOutputPath,
    allow_overwrite: bool,
) -> Result<(), ExecutorError> {
    write_parquet_file_with_codec(df, path, allow_overwrite, ConfigParquetCompression::Snappy)
}

fn write_parquet_file_with_codec(
    df: &mut DataFrame,
    path: &RelativeOutputPath,
    allow_overwrite: bool,
    compression: ConfigParquetCompression,
) -> Result<(), ExecutorError> {
    let codec = match compression {
        ConfigParquetCompression::Snappy => ParquetCompression::Snappy,
        ConfigParquetCompression::Uncompressed => ParquetCompression::Uncompressed,
    };
    atomic_default_output_file(path, allow_overwrite, |file| {
        ParquetWriter::new(file)
            .with_compression(codec)
            .finish(df)
            .map(|_| ())
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to write Parquet: {e}")))
    })
}

/// Compatibility shell: write a DataFrame as an uncompressed Arrow IPC file.
pub fn write_arrow_file(
    df: &mut DataFrame,
    path: &RelativeOutputPath,
    overwrite: bool,
) -> Result<(), ExecutorError> {
    write_arrow_file_with_overwrite(df, path, overwrite)
}

/// Imperative shell: write a DataFrame as an uncompressed Arrow IPC file.
#[cfg(not(target_arch = "wasm32"))]
fn write_arrow_file_with_overwrite(
    df: &mut DataFrame,
    path: &RelativeOutputPath,
    allow_overwrite: bool,
) -> Result<(), ExecutorError> {
    debug_assert!(df.width() > 0 || df.height() == 0);
    atomic_default_output_file(path, allow_overwrite, |file| {
        IpcWriter::new(file)
            .finish(df)
            .map(|_| ())
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to write Arrow IPC: {e}")))
    })
}

/// The web build has no IPC codec support, so it refuses before creating a file.
#[cfg(target_arch = "wasm32")]
fn write_arrow_file_with_overwrite(
    _df: &mut DataFrame,
    _path: &RelativeOutputPath,
    _allow_overwrite: bool,
) -> Result<(), ExecutorError> {
    Err(ExecutorError::UnsupportedFormat(
        "Arrow IPC files are not written in the web build; use parquet or csv".to_string(),
    ))
}

/// Imperative shell: write a DataFrame as a JSON array/// Imperative shell: write a DataFrame as a JSON array for `.json`, or one
/// object per line for explicit `.jsonl` / `.ndjson` output paths.
pub fn write_json_file(df: &mut DataFrame, path: &RelativeOutputPath) -> Result<(), ExecutorError> {
    write_json_file_with_overwrite(df, path, false)
}

pub(crate) fn write_json_file_with_overwrite(
    df: &mut DataFrame,
    path: &RelativeOutputPath,
    allow_overwrite: bool,
) -> Result<(), ExecutorError> {
    let json_format = path
        .as_path()
        .extension()
        .and_then(|extension| extension.to_str())
        .filter(|extension| {
            extension.eq_ignore_ascii_case("jsonl") || extension.eq_ignore_ascii_case("ndjson")
        })
        .map_or(JsonFormat::Json, |_| JsonFormat::JsonLines);
    atomic_default_output_file(path, allow_overwrite, |file| {
        JsonWriter::new(file)
            .with_json_format(json_format)
            .finish(df)
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to write JSON: {e}")))
    })
}

/// Write genuine, bounded BIFF8 output via the data-I/O encoder and the same
/// relative-path authority and exclusive staged publish as other native sinks.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn write_xls_file_with_overwrite(
    df: &DataFrame,
    path: &RelativeOutputPath,
    allow_overwrite: bool,
    sheet_name: Option<&str>,
) -> Result<(), ExecutorError> {
    let bytes = seaglass_data_io::sink::encode_biff8_dataframe(df, sheet_name)
        .map_err(|error| ExecutorError::DataLoading(error.to_string()))?;
    atomic_default_output_file(path, allow_overwrite, |file| {
        file.write_all(&bytes)
            .map_err(|error| ExecutorError::IoError(error.to_string()))
    })
}

#[cfg(target_arch = "wasm32")]
fn write_xls_file_with_overwrite(
    _df: &DataFrame,
    _path: &RelativeOutputPath,
    _allow_overwrite: bool,
    _sheet_name: Option<&str>,
) -> Result<(), ExecutorError> {
    Err(ExecutorError::UnsupportedFormat(
        "BIFF8 export is native-only".to_string(),
    ))
}

/// Imperative shell: write DataFrame as native Excel XLSX format.
#[cfg(not(target_arch = "wasm32"))]
pub fn write_excel_file(
    df: &mut DataFrame,
    path: &RelativeOutputPath,
) -> Result<(), ExecutorError> {
    write_excel_file_with_overwrite(df, path, false, None)
}

/// Imperative shell: write DataFrame as native Excel XLSX format with an explicit overwrite policy.
#[cfg(not(target_arch = "wasm32"))]
pub fn write_excel_file_with_overwrite(
    df: &mut DataFrame,
    path: &RelativeOutputPath,
    allow_overwrite: bool,
    sheet_name: Option<&str>,
) -> Result<(), ExecutorError> {
    ensure_native_excel_sink_path_is_xlsx(path)?;
    reject_nested_columns(df, "Excel")?;
    let mut workbook = Workbook::new();
    let worksheet = match sheet_name.filter(|name| !name.is_empty()) {
        Some(name) => {
            seaglass_data_io::sink::validate_worksheet_name(name).map_err(|reason| {
                ExecutorError::Configuration(format!("Invalid Excel sheet name: {reason}"))
            })?;
            workbook.add_worksheet().set_name(name).map_err(|error| {
                ExecutorError::Configuration(format!("Invalid Excel sheet name: {error}"))
            })?
        }
        None => workbook.add_worksheet(),
    };

    seaglass_data_io::sink::write_dataframe_to_worksheet(df, worksheet).map_err(|error| {
        ExecutorError::DataLoading(format!("Failed to write Excel file: {error}"))
    })?;

    let bytes = workbook
        .save_to_buffer()
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to write Excel file: {e}")))?;
    atomic_default_output_file(path, allow_overwrite, |file| {
        file.write_all(&bytes)
            .map_err(|e| ExecutorError::IoError(format!("Failed to write Excel file: {e}")))
    })
}

fn ensure_native_excel_sink_path_is_xlsx(path: &RelativeOutputPath) -> Result<(), ExecutorError> {
    let extension = path
        .as_path()
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase);
    if extension.as_deref() != Some("xlsx") {
        return Err(ExecutorError::UnsupportedFormat(
            "native XLSX writer requires a .xlsx path; use BIFF8 writer for .xls".to_string(),
        ));
    }
    Ok(())
}

/// Imperative shell: write DataFrame as CSV fallback for WASM.
#[cfg(target_arch = "wasm32")]
pub fn write_excel_file(
    df: &mut DataFrame,
    path: &RelativeOutputPath,
) -> Result<(), ExecutorError> {
    write_excel_file_with_overwrite(df, path, false, None)
}

/// Imperative shell: write DataFrame as CSV fallback for WASM with overwrite policy.
#[cfg(target_arch = "wasm32")]
pub fn write_excel_file_with_overwrite(
    df: &mut DataFrame,
    path: &RelativeOutputPath,
    allow_overwrite: bool,
    _sheet_name: Option<&str>,
) -> Result<(), ExecutorError> {
    warn!("Native Excel writing not available in WASM. Saving as CSV format.");
    write_csv_file_with_overwrite(df, path, allow_overwrite)
}

/// Functional core: convert a DataFrame to a JSON array string (in-memory, no file I/O).
///
/// Produces `[{"col": "val", ...}, ...]` — valid JSON readable by any parser.
pub fn dataframe_to_json(df: &mut DataFrame) -> Result<String, ExecutorError> {
    let mut buffer = Cursor::new(Vec::new());

    JsonWriter::new(&mut buffer)
        .with_json_format(JsonFormat::Json)
        .finish(df)
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to convert to JSON: {e}")))?;

    let data = buffer.into_inner();
    String::from_utf8(data)
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to convert bytes to string: {e}")))
}

/// Functional core: convert a DataFrame to a CSV export (in-memory, no file I/O).
pub fn dataframe_to_csv(df: &mut DataFrame) -> Result<Exported<String>, ExecutorError> {
    dataframe_to_csv_with_delimiter(df, CsvDelimiter::Comma)
}

/// Functional core: convert a DataFrame to a CSV export with an explicit delimiter.
pub fn dataframe_to_csv_with_delimiter(
    df: &mut DataFrame,
    delimiter: CsvDelimiter,
) -> Result<Exported<String>, ExecutorError> {
    let mut write_df = seaglass_dataframe_model::csv_formula::apply_csv_formula_policy(
        df,
        seaglass_platform_core::download::payload::CsvFormulaPolicy::Escape,
    )
    .map_err(|error| {
        ExecutorError::DataLoading(format!("Failed to apply CSV formula policy: {error}"))
    })?;
    reject_nested_columns(&write_df, "CSV")?;
    let mut buffer = Cursor::new(Vec::new());

    CsvWriter::new(&mut buffer)
        .with_separator(delimiter.as_byte())
        .include_header(true)
        .finish(&mut write_df)
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to convert to CSV: {e}")))?;

    let data = buffer.into_inner();
    String::from_utf8(data)
        .map(|content| Exported::csv(content, CsvFormulaPolicy::Escape))
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to convert bytes to string: {e}")))
}

/// Functional core: convert a DataFrame to XML string (in-memory, no file I/O).
/// Uses the shared generated-dataset schema, escaping, and XML 1.0 character validation.
pub fn dataframe_to_xml(df: &mut DataFrame) -> Result<String, ExecutorError> {
    seaglass_data_io::markup::dataframe_to_generated_xml(df)
        .map_err(|error| ExecutorError::DataLoading(format!("Failed to serialize XML: {error}")))
}

/// Imperative shell: write DataFrame as XML format.
pub fn write_xml_file(df: &mut DataFrame, path: &RelativeOutputPath) -> Result<(), ExecutorError> {
    write_xml_file_with_overwrite(df, path, false)
}

fn write_xml_file_with_overwrite(
    df: &mut DataFrame,
    path: &RelativeOutputPath,
    allow_overwrite: bool,
) -> Result<(), ExecutorError> {
    let xml_content = dataframe_to_xml(df)?;
    atomic_default_output_file(path, allow_overwrite, |file| {
        file.write_all(xml_content.as_bytes())
            .map_err(|e| ExecutorError::IoError(format!("Failed to write XML file: {e}")))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use seaglass_data_io::json::read_json_to_dataframe;
    use std::fs;

    #[test]
    fn in_memory_csv_escapes_decoded_formula_cells_without_mutating_input() {
        let mut dataframe = df!(
            "text" => ["\t=HYPERLINK(\"https://example.invalid\",\"click\")", "\r+SUM(1,2)", "benign"],
            "amount" => [-7_i32, 2_i32, 3_i32]
        )
        .expect("fixture");
        let csv = dataframe_to_csv_with_delimiter(&mut dataframe, CsvDelimiter::Semicolon)
            .expect("CSV should serialize");
        assert_eq!(csv.csv_formula_policy, Some(CsvFormulaPolicy::Escape));
        let decoded = CsvReadOptions::default()
            .with_parse_options(CsvParseOptions::default().with_separator(b';'))
            .into_reader_with_file_handle(Cursor::new(csv.content.into_bytes()))
            .finish()
            .expect("CSV should decode");
        let text = decoded
            .column("text")
            .expect("text")
            .str()
            .expect("string values");
        assert_eq!(
            text.get(0),
            Some("'\t=HYPERLINK(\"https://example.invalid\",\"click\")")
        );
        assert_eq!(text.get(1), Some("'\r+SUM(1,2)"));
        assert_eq!(text.get(2), Some("benign"));
        let numeric = decoded
            .column("amount")
            .expect("amount")
            .i64()
            .expect("integer values");
        assert_eq!(numeric.get(0), Some(-7));
        assert_eq!(
            dataframe
                .column("text")
                .expect("input text")
                .str()
                .expect("input strings")
                .get(0),
            Some("\t=HYPERLINK(\"https://example.invalid\",\"click\")")
        );
    }

    const POLICY_TEST_ROWS: usize = 2;
    const POLICY_TEST_COLUMNS: usize = 1;
    const POLICY_TEST_SCHEMA_FIELDS: usize = POLICY_TEST_COLUMNS;
    const POLICY_TEST_ESTIMATED_BYTES: usize = 128;
    const OVERSIZE_REQUEST_ROWS: usize = 3;
    const OVERSIZE_LIMIT_ROWS: usize = 2;
    const OVERSIZE_REQUEST_ROWS_U64: u64 = 3;
    const OVERSIZE_LIMIT_ROWS_U64: u64 = 2;

    fn relative_test_output(name: &str) -> RelativeOutputPath {
        fs::create_dir_all("target/tmp").expect("target tmp dir should exist");
        RelativeOutputPath::try_from(format!("target/tmp/{name}-{}", std::process::id()))
            .expect("relative test path should parse")
    }

    #[test]
    fn configured_native_parquet_sink_writes_selected_footer_codec() {
        use polars_parquet::parquet::compression::Compression;
        use polars_parquet::parquet::read::read_metadata;

        fs::create_dir_all("target/tmp").unwrap();
        let dir = tempfile::Builder::new().tempdir_in("target/tmp").unwrap();
        let current_dir = std::env::current_dir().unwrap();
        for (option, codec, name) in [
            (None, Compression::Snappy, "default.parquet"),
            (
                Some(seaglass_types::pipeline::config::ParquetOptions {
                    compression: ConfigParquetCompression::Uncompressed,
                }),
                Compression::Uncompressed,
                "plain.parquet",
            ),
        ] {
            let path = dir.path().join(name);
            let mut pipeline = crate::schema::Pipeline::new();
            pipeline.io.output = seaglass_kernel::pipeline::OutputEndpoint::File(
                path.strip_prefix(&current_dir)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned(),
            );
            pipeline.io.output_format = seaglass_kernel::pipeline::ParsedFileFormat::Parquet;
            pipeline.io.parquet_options = option;
            let mut df = df!("name" => ["Ada", "Grace"], "age" => [35_i32, 42]).unwrap();
            let exported = save_output(&mut df, &pipeline).unwrap();
            assert_eq!(exported.csv_formula_policy, None);
            let metadata = read_metadata(&mut File::open(&path).unwrap()).unwrap();
            assert_eq!(metadata.num_rows, 2);
            for group in &metadata.row_groups {
                for column in group.parquet_columns() {
                    assert_eq!(column.compression(), codec);
                }
            }
        }
    }

    #[test]
    fn native_sink_policy_accepts_bounded_supported_request() {
        let path = relative_test_output("policy-valid.csv");
        let target = DataFrameWriteTarget::new(&path, "csv");
        let shape = NativeFileSinkShape {
            row_count: POLICY_TEST_ROWS,
            column_count: POLICY_TEST_COLUMNS,
            schema_field_count: POLICY_TEST_SCHEMA_FIELDS,
            estimated_byte_count: POLICY_TEST_ESTIMATED_BYTES,
            has_empty_column_name: false,
        };

        let format =
            validate_native_file_sink_request(NativeFileSinkPolicyRequest::new(target, shape))
                .expect("bounded supported request should validate");

        assert_eq!(format, NativeFileSinkFormat::Csv);
    }

    #[test]
    fn native_sink_plan_carries_effect_boundary_facts() {
        let path = relative_test_output("plan-valid.csv");
        let target = DataFrameWriteTarget::new(&path, "csv").with_overwrite(true);
        let shape = NativeFileSinkShape {
            row_count: POLICY_TEST_ROWS,
            column_count: POLICY_TEST_COLUMNS,
            schema_field_count: POLICY_TEST_SCHEMA_FIELDS,
            estimated_byte_count: POLICY_TEST_ESTIMATED_BYTES,
            has_empty_column_name: false,
        };

        let plan = plan_native_file_sink(NativeFileSinkPolicyRequest::new(target, shape))
            .expect("bounded supported request should produce a native sink plan");

        assert_eq!(plan.file_path, &path);
        assert_eq!(plan.format, NativeFileSinkFormat::Csv);
        assert!(plan.allow_overwrite);
        assert!(
            !path.as_path().exists(),
            "pure sink planning must not create output"
        );
    }

    #[test]
    fn native_sink_policy_rejects_oversize_before_writer() {
        let path = relative_test_output("policy-oversize.csv");
        let target = DataFrameWriteTarget::new(&path, "csv").with_limits(NativeFileSinkLimits {
            max_rows: OVERSIZE_LIMIT_ROWS,
            ..NativeFileSinkLimits::default()
        });
        let shape = NativeFileSinkShape {
            row_count: OVERSIZE_REQUEST_ROWS,
            column_count: POLICY_TEST_COLUMNS,
            schema_field_count: POLICY_TEST_SCHEMA_FIELDS,
            estimated_byte_count: POLICY_TEST_ESTIMATED_BYTES,
            has_empty_column_name: false,
        };

        let error =
            validate_native_file_sink_request(NativeFileSinkPolicyRequest::new(target, shape))
                .expect_err("oversize request should fail before writer construction");

        assert!(matches!(
            error,
            ExecutorError::OutputRowLimitExceeded {
                rows: OVERSIZE_REQUEST_ROWS_U64,
                limit: OVERSIZE_LIMIT_ROWS_U64
            }
        ));
        assert!(
            !path.as_path().exists(),
            "policy rejection must not create output"
        );
    }

    #[test]
    fn native_sink_policy_rejects_empty_schema_names() {
        let path = relative_test_output("policy-empty-schema.csv");
        let target = DataFrameWriteTarget::new(&path, "csv");
        let shape = NativeFileSinkShape {
            row_count: POLICY_TEST_ROWS,
            column_count: POLICY_TEST_COLUMNS,
            schema_field_count: POLICY_TEST_SCHEMA_FIELDS,
            estimated_byte_count: POLICY_TEST_ESTIMATED_BYTES,
            has_empty_column_name: true,
        };

        let error =
            validate_native_file_sink_request(NativeFileSinkPolicyRequest::new(target, shape))
                .expect_err("invalid schema should fail before writer construction");

        assert!(
            matches!(error, ExecutorError::Configuration(message) if message.contains("empty column name"))
        );
        assert!(
            !path.as_path().exists(),
            "schema rejection must not create output"
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn native_biff8_sink_round_trips_and_failed_overwrite_preserves_target() {
        use calamine::{Data, Reader, Xls};
        fs::create_dir_all("target/tmp").unwrap();
        let directory = tempfile::Builder::new().tempdir_in("target/tmp").unwrap();
        let relative_directory = directory
            .path()
            .strip_prefix(std::env::current_dir().unwrap())
            .expect("test directory should be beneath the working directory");
        let path = RelativeOutputPath::try_from(
            relative_directory
                .join("result.xls")
                .to_string_lossy()
                .into_owned(),
        )
        .unwrap();
        let target = DataFrameWriteTarget::new(&path, "excel");
        let mut dataframe = df!("name" => ["alice", "+SUM(1,2)"], "count" => [3_i32, 4]).unwrap();
        write_dataframe_to_file(&mut dataframe, target).unwrap();

        let saved = fs::read(path.as_path()).unwrap();
        assert!(saved.starts_with(&seaglass_data_io::spreadsheet::XLS_COMPOUND_FILE_SIGNATURE));
        let mut workbook = Xls::new(Cursor::new(&saved)).unwrap();
        let range = workbook.worksheet_range("Data").unwrap();
        assert_eq!(range.get((1, 0)), Some(&Data::String("alice".to_string())));
        let count = match range.get((1, 1)) {
            Some(Data::Int(value)) => Some(*value as f64),
            Some(Data::Float(value)) => Some(*value),
            _ => None,
        };
        assert_eq!(count, Some(3.0));
        assert_eq!(
            range.get((2, 0)),
            Some(&Data::String("'+SUM(1,2)".to_string()))
        );

        let mut nested = DataFrame::new(
            1,
            vec![Series::new("tags".into(), [Series::new("".into(), [1_i32])]).into()],
        )
        .unwrap();
        let error = write_dataframe_to_file(
            &mut nested,
            DataFrameWriteTarget::new(&path, "xls").with_overwrite(true),
        )
        .unwrap_err();
        assert!(matches!(error, ExecutorError::DataLoading(_)));
        assert_eq!(fs::read(path.as_path()).unwrap(), saved);
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
    }

    /// A scratch directory beneath the working directory and an `.xlsx` path in it.
    #[cfg(not(target_arch = "wasm32"))]
    fn scratch_workbook() -> (tempfile::TempDir, RelativeOutputPath) {
        fs::create_dir_all("target/tmp").unwrap();
        let directory = tempfile::Builder::new().tempdir_in("target/tmp").unwrap();
        let relative_directory = directory
            .path()
            .strip_prefix(std::env::current_dir().unwrap())
            .expect("test directory should be beneath the working directory");
        let path = RelativeOutputPath::try_from(
            relative_directory
                .join("result.xlsx")
                .to_string_lossy()
                .into_owned(),
        )
        .unwrap();
        (directory, path)
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn xlsx_sink_rejects_integers_beyond_the_exact_range_and_preserves_the_target() {
        let (directory, path) = scratch_workbook();
        let mut exact = df!("id" => [9_007_199_254_740_991_i64, -9_007_199_254_740_991]).unwrap();
        write_dataframe_to_file(&mut exact, DataFrameWriteTarget::new(&path, "excel")).unwrap();
        let saved = fs::read(path.as_path()).unwrap();

        for mut inexact in [
            df!("id" => [1_i64, 9_007_199_254_740_993]).unwrap(),
            df!("id" => [u64::MAX]).unwrap(),
        ] {
            let error = write_dataframe_to_file(
                &mut inexact,
                DataFrameWriteTarget::new(&path, "excel").with_overwrite(true),
            )
            .unwrap_err();

            let message = error.to_string();
            assert!(matches!(error, ExecutorError::DataLoading(_)), "{message}");
            assert!(message.contains("column 'id'"), "{message}");
            assert!(message.contains("exactly"), "{message}");
            assert_eq!(fs::read(path.as_path()).unwrap(), saved);
            assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn xlsx_sink_writes_scalar_backed_strings_as_plain_text() {
        use calamine::{Data, Reader};
        let (_directory, path) = scratch_workbook();
        let mut frame = df!("id" => [1_i32, 2]).unwrap();
        frame
            .with_column(Column::new_scalar(
                "label".into(),
                Scalar::new(DataType::String, AnyValue::StringOwned("constant".into())),
                frame.height(),
            ))
            .unwrap();

        write_dataframe_to_file(&mut frame, DataFrameWriteTarget::new(&path, "excel")).unwrap();

        let mut workbook = calamine::open_workbook_auto(path.as_path()).unwrap();
        let range = workbook.worksheet_range("Sheet1").unwrap();
        for row in [1, 2] {
            assert_eq!(
                range.get((row, 1)),
                Some(&Data::String("constant".to_string()))
            );
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn xlsx_sink_names_the_worksheet_and_rejects_invalid_names() {
        use calamine::Reader;
        let (_directory, path) = scratch_workbook();
        let mut frame = df!("id" => [1_i32, 2]).unwrap();

        write_dataframe_to_file(
            &mut frame,
            DataFrameWriteTarget::new(&path, "excel").with_sheet_name(Some("Report")),
        )
        .unwrap();

        let mut workbook = calamine::open_workbook_auto(path.as_path()).unwrap();
        assert_eq!(workbook.sheet_names(), vec!["Report".to_string()]);
        assert!(workbook.worksheet_range("Report").is_ok());

        // An empty name means "default sheet", so it is not an error.
        write_dataframe_to_file(
            &mut frame,
            DataFrameWriteTarget::new(&path, "excel")
                .with_overwrite(true)
                .with_sheet_name(Some("")),
        )
        .unwrap();
        let workbook = calamine::open_workbook_auto(path.as_path()).unwrap();
        assert_eq!(workbook.sheet_names(), vec!["Sheet1".to_string()]);

        for invalid in ["x".repeat(32), "bad[name]".to_string(), "a:b".to_string()] {
            let error = write_dataframe_to_file(
                &mut frame,
                DataFrameWriteTarget::new(&path, "excel")
                    .with_overwrite(true)
                    .with_sheet_name(Some(invalid.as_str())),
            )
            .unwrap_err();
            let message = error.to_string();
            assert!(
                matches!(error, ExecutorError::Configuration(_)),
                "{message}"
            );
            assert!(message.contains("Invalid Excel sheet name"), "{message}");
        }
    }

    #[test]
    fn csv_output_names_nested_columns_instead_of_a_generic_writer_error() {
        let mut nested = DataFrame::new(
            1,
            vec![
                Series::new("id".into(), [1_i32]).into(),
                Series::new("parts".into(), [Series::new("".into(), ["a", "b"])]).into(),
            ],
        )
        .expect("nested frame should build");

        let error = dataframe_to_csv_with_delimiter(&mut nested, CsvDelimiter::Comma)
            .expect_err("CSV cannot store a list column");
        let message = error.to_string();
        assert!(
            message.contains("CSV output cannot store nested data"),
            "{message}"
        );
        assert!(message.contains("'parts'"), "{message}");
        assert!(!message.contains("'id'"), "{message}");
        assert!(message.contains("set `index` on a `Split`"), "{message}");
    }

    #[test]
    fn excel_output_names_nested_columns_instead_of_stringifying_them() {
        let mut nested = DataFrame::new(
            1,
            vec![
                Series::new("id".into(), [1_i32]).into(),
                Series::new("parts".into(), [Series::new("".into(), ["a", "b"])]).into(),
            ],
        )
        .expect("nested frame should build");
        let path =
            RelativeOutputPath::try_from(format!("target/tmp/nested-{}.xlsx", std::process::id()))
                .expect("relative test path should parse");

        let error = write_excel_file_with_overwrite(&mut nested, &path, true, None)
            .expect_err("Excel cannot store a list column");
        let message = error.to_string();
        assert!(
            message.contains("Excel output cannot store nested data"),
            "{message}"
        );
        assert!(message.contains("'parts'"), "{message}");
        assert!(message.contains("set `index` on a `Split`"), "{message}");
        assert!(!path.as_path().exists(), "no workbook is published");
    }

    #[test]
    fn preserves_sink_paths_reject_before_create_or_truncate() {
        let absent_path = RelativeOutputPath::try_from(format!(
            "target/tmp/preserves-absent-{}.pr",
            std::process::id()
        ))
        .expect("relative test path should parse");
        let existing_path = RelativeOutputPath::try_from(format!(
            "target/tmp/preserves-existing-{}.prb",
            std::process::id()
        ))
        .expect("relative test path should parse");
        fs::create_dir_all("target/tmp").expect("target tmp dir should exist");
        let _ = fs::remove_file(absent_path.as_path());
        fs::write(existing_path.as_path(), "preserve-me").expect("existing target should write");
        let mut dataframe = df!("name" => ["alice"]).expect("dataframe should build");

        for target in [
            DataFrameWriteTarget::new(&absent_path, "csv"),
            DataFrameWriteTarget::new(&existing_path, "csv").with_overwrite(true),
        ] {
            let error = write_dataframe_to_file(&mut dataframe, target)
                .expect_err("Preserves sink path must reject before writing");
            assert!(matches!(
                error,
                ExecutorError::UnsupportedFormat(ref message)
                    if message == PRESERVES_TABULAR_DATA_IO_UNSUPPORTED_REASON
            ));
        }

        assert!(!absent_path.as_path().exists());
        assert_eq!(
            fs::read_to_string(existing_path.as_path()).expect("existing target should remain"),
            "preserve-me"
        );
        fs::remove_file(existing_path.as_path()).expect("test output should be removed");
    }

    #[test]
    fn yaml_sink_boundary_rejects_before_output_file_creation() {
        let path = RelativeOutputPath::try_from("pipeline-yaml-sink-unsupported.yaml".to_string())
            .expect("relative test path should parse");
        let target = DataFrameWriteTarget::new(&path, "yaml");
        let mut df = df!("name" => ["alice"]).expect("dataframe should build");

        let error = write_dataframe_to_file(&mut df, target)
            .expect_err("YAML tabular sink should reject before writing");

        assert!(
            matches!(error, ExecutorError::UnsupportedFormat(ref message) if message.contains("not part of the CSV/Parquet/Excel/JSON/generated XML")),
            "unexpected error: {error}"
        );
        assert!(
            !path.as_path().exists(),
            "unsupported YAML sink must not create an output file"
        );
    }

    #[test]
    fn json_sink_output_round_trips_through_shared_parser() {
        let path = relative_test_output("semantic-json-sink.json");
        let target = DataFrameWriteTarget::new(&path, "json");
        let mut df = df! {
            "name" => ["A&B <C> \"D'", "Bob"],
            "age" => [30_i64, 25_i64],
        }
        .unwrap();

        let exported = write_dataframe_to_file(&mut df, target).expect("JSON sink should write");
        assert_eq!(exported.csv_formula_policy, None);

        let output = fs::read(path.as_path()).expect("JSON sink output should be readable");
        let parsed = read_json_to_dataframe(&output).expect("JSON sink output should parse back");
        assert_eq!(parsed.height(), 2);
        assert_eq!(
            parsed.column("name").unwrap().str().unwrap().get(0),
            Some("A&B <C> \"D'")
        );
        assert_eq!(
            parsed.column("age").unwrap().i64().unwrap().get(1),
            Some(25)
        );
        fs::remove_file(path.as_path()).expect("test output should be removed");
    }

    #[test]
    fn csv_sink_explicit_overwrite_replaces_existing_file() {
        let path = relative_test_output("sink-overwrite-success.csv");
        fs::write(path.as_path(), b"previous").expect("existing output should be seeded");
        let target = DataFrameWriteTarget::new(&path, "csv").with_overwrite(true);
        let mut df = df!("name" => ["=SUM(1,2)"]).expect("dataframe should build");

        let exported =
            write_dataframe_to_file(&mut df, target).expect("explicit overwrite should write");
        assert_eq!(exported.csv_formula_policy, Some(CsvFormulaPolicy::Escape));

        let written = fs::read_to_string(path.as_path()).expect("output should be readable");
        let rows = csv::Reader::from_reader(written.as_bytes())
            .records()
            .collect::<std::result::Result<Vec<_>, _>>()
            .expect("CSV output should parse");
        assert_eq!(rows.len(), 1);
        assert_eq!(&rows[0][0], "'=SUM(1,2)");
        assert!(!written.contains("previous"));
        fs::remove_file(path.as_path()).expect("test output should be removed");
    }

    #[test]
    fn atomic_write_failure_preserves_existing_file_and_removes_temp() {
        let path = relative_test_output("sink-atomic-failure.csv");
        fs::write(path.as_path(), b"previous").expect("existing output should be seeded");

        let error = atomic_default_output_file(&path, true, |file| {
            file.write_all(b"partial")
                .map_err(|source| ExecutorError::IoError(source.to_string()))?;
            Err(ExecutorError::DataLoading(
                "simulated writer failure".to_string(),
            ))
        })
        .expect_err("simulated writer failure should propagate");

        assert!(
            matches!(error, ExecutorError::DataLoading(message) if message.contains("simulated"))
        );
        assert_eq!(
            fs::read(path.as_path()).expect("seeded file should remain readable"),
            b"previous",
            "atomic failure must preserve previous output"
        );
        let target_file_name = path
            .as_path()
            .file_name()
            .and_then(|name| name.to_str())
            .expect("path should have a utf-8 file name");
        let temp_entries = fs::read_dir(path.as_path().parent().expect("path should have parent"))
            .expect("parent directory should be readable")
            .filter_map(Result::ok)
            .filter(|entry| {
                let entry_name = entry.file_name().to_string_lossy().into_owned();
                entry_name.starts_with(target_file_name) && entry_name.ends_with(".tmp")
            })
            .count();
        assert_eq!(temp_entries, 0);
        fs::remove_file(path.as_path()).expect("test output should be removed");
    }

    #[test]
    fn csv_sink_overwrite_policy_rejects_before_truncate() {
        assert_sink_overwrite_policy_precedes_writes("csv");
    }

    #[test]
    fn parquet_sink_overwrite_policy_rejects_before_truncate() {
        assert_sink_overwrite_policy_precedes_writes("parquet");
    }

    #[test]
    fn xml_sink_overwrite_policy_rejects_before_truncate() {
        assert_sink_overwrite_policy_precedes_writes("xml");
    }

    fn assert_sink_overwrite_policy_precedes_writes(format: &str) {
        let path = relative_test_output(&format!("sink-policy.{format}"));
        fs::write(path.as_path(), b"keep me").expect("existing output should be seeded");
        let target = DataFrameWriteTarget::new(&path, format);
        let mut df = DataFrame::default();

        let error = write_dataframe_to_file(&mut df, target)
            .expect_err("sink overwrite policy should reject before file writing");

        assert!(
            matches!(error, ExecutorError::OutputPathRejected { .. }),
            "unexpected error: {error}"
        );
        assert_eq!(
            fs::read(path.as_path()).expect("seeded file should remain readable"),
            b"keep me",
            "sink policy must reject before truncating existing output"
        );
        fs::remove_file(path.as_path()).expect("test output should be removed");
    }
}
