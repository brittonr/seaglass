//! Data output formatting and file writing.
//!
//! Functional core (in-memory conversions) and imperative shell (file I/O)
//! for converting DataFrames to CSV, XML, Excel, Parquet, and JSON.

use super::ExecutorError;
use crate::schema::IoConfig;
use polars::prelude::*;
use quick_xml::events::{BytesEnd, BytesStart, BytesText, Event};
use quick_xml::writer::Writer;
#[cfg(not(target_arch = "wasm32"))]
use rust_xlsxwriter::{Workbook, Worksheet};
use std::fs::{File, OpenOptions};
use std::io::{Cursor, Write};
use std::sync::atomic::{AtomicU64, Ordering};

use super::data_loading::{DataFormat, ensure_tabular_boundary_supported};
use super::output_path_policy::{RelativeOutputPath, validate_default_output_path};
use seaglass_data_io::file_formats::{
    PRESERVES_TABULAR_DATA_IO_UNSUPPORTED_REASON, TabularFileDirection,
    ensure_tabular_path_supported,
};
use seaglass_data_io::formats::CsvDelimiter;
#[cfg(target_arch = "wasm32")]
use tracing::warn;

#[cfg(not(target_arch = "wasm32"))]
const EXCEL_HEADER_ROW_INDEX: u32 = 0;
#[cfg(not(target_arch = "wasm32"))]
const EXCEL_DATA_ROW_OFFSET_COUNT: usize = 1;
const DEFAULT_NATIVE_SINK_MAX_ROWS: usize = 1_000_000;
const DEFAULT_NATIVE_SINK_MAX_COLUMNS: usize = 10_000;
const DEFAULT_NATIVE_SINK_MAX_SCHEMA_FIELDS: usize = DEFAULT_NATIVE_SINK_MAX_COLUMNS;
const DEFAULT_NATIVE_SINK_MAX_ESTIMATED_BYTES: usize = 200_000_000;
const DEFAULT_NATIVE_SINK_BYTES_PER_CELL: usize = 64;
const NATIVE_OUTPUT_TEMP_EXTENSION: &str = "tmp";

static NATIVE_OUTPUT_TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Functional core: determine the output file path from IO configuration.
pub fn determine_output_path(io_config: &IoConfig) -> String {
    io_config
        .output_file
        .clone()
        .unwrap_or_else(|| "output.csv".to_string())
}

/// Canonical native file output sink format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeFileSinkFormat {
    Csv,
    Parquet,
    Json,
    Xlsx,
    Xml,
}

impl NativeFileSinkFormat {
    fn from_requested(format: &str) -> Result<Self, ExecutorError> {
        match format.trim().to_ascii_lowercase().as_str() {
            "csv" => Ok(Self::Csv),
            "parquet" => Ok(Self::Parquet),
            "json" => Ok(Self::Json),
            "excel" | "xlsx" => Ok(Self::Xlsx),
            "xml" => Ok(Self::Xml),
            "xls" => Err(ExecutorError::UnsupportedFormat(
                "legacy .xls export is not supported; write .xlsx Excel workbooks instead"
                    .to_string(),
            )),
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
            Self::Xlsx => Some(DataFormat::Excel),
            Self::Json | Self::Xml => None,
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
        let estimated_byte_count = estimate_native_sink_byte_count(row_count, column_count);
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
}

impl<'a> DataFrameWriteTarget<'a> {
    pub fn new(file_path: &'a RelativeOutputPath, format: &'a str) -> Self {
        Self {
            file_path,
            format,
            allow_overwrite: false,
            limits: NativeFileSinkLimits::default(),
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
}

/// Pure native output sink policy request.
#[derive(Debug, Clone, Copy)]
pub struct NativeFileSinkPolicyRequest<'a> {
    pub file_path: &'a RelativeOutputPath,
    pub format: &'a str,
    pub allow_overwrite: bool,
    pub limits: NativeFileSinkLimits,
    pub shape: NativeFileSinkShape,
}

impl<'a> NativeFileSinkPolicyRequest<'a> {
    pub fn new(target: DataFrameWriteTarget<'a>, shape: NativeFileSinkShape) -> Self {
        Self {
            file_path: target.file_path,
            format: target.format,
            allow_overwrite: target.allow_overwrite,
            limits: target.limits,
            shape,
        }
    }
}

/// Explicit native sink plan produced before file-system effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NativeFileSinkPlan<'a> {
    pub file_path: &'a RelativeOutputPath,
    pub format: NativeFileSinkFormat,
    pub allow_overwrite: bool,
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
    let format = NativeFileSinkFormat::from_requested(request.format)?;
    validate_native_sink_shape(request.shape, request.limits)?;
    Ok(NativeFileSinkPlan {
        file_path: request.file_path,
        format,
        allow_overwrite: request.allow_overwrite,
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
        return Err(ExecutorError::Configuration(
            "native file sink schema contains an empty column name".to_string(),
        ));
    }
    if shape.row_count > limits.max_rows {
        return Err(ExecutorError::MemoryBudgetExceeded {
            requested_bytes: saturating_usize_to_u64(shape.row_count),
            limit_bytes: saturating_usize_to_u64(limits.max_rows),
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

const fn estimate_native_sink_byte_count(row_count: usize, column_count: usize) -> usize {
    row_count
        .saturating_mul(column_count)
        .saturating_mul(DEFAULT_NATIVE_SINK_BYTES_PER_CELL)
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
) -> Result<(), ExecutorError> {
    save_output_with_overwrite(df, pipeline, false)
}

pub(crate) fn save_output_with_overwrite(
    df: &mut DataFrame,
    pipeline: &crate::schema::Pipeline,
    allow_overwrite: bool,
) -> Result<(), ExecutorError> {
    let output_path = determine_output_path(&pipeline.io);
    let relative_output_path = RelativeOutputPath::try_from(output_path)?;
    let target =
        DataFrameWriteTarget::new(&relative_output_path, pipeline.io.output_format.as_str())
            .with_overwrite(allow_overwrite);
    write_dataframe_to_file(df, target)
}

/// Imperative shell: write DataFrame to file based on format.
pub fn write_dataframe_to_file(
    df: &mut DataFrame,
    target: DataFrameWriteTarget<'_>,
) -> Result<(), ExecutorError> {
    let shape = NativeFileSinkShape::from_dataframe(df);
    let plan = plan_native_file_sink(NativeFileSinkPolicyRequest::new(target, shape))?;
    write_planned_dataframe_to_file(df, plan)
}

/// Imperative shell: execute an already planned native file sink.
pub fn write_planned_dataframe_to_file(
    df: &mut DataFrame,
    plan: NativeFileSinkPlan<'_>,
) -> Result<(), ExecutorError> {
    ensure_output_format_supported(plan.format)?;
    validate_default_output_path(plan.file_path, plan.allow_overwrite)?;

    match plan.format {
        NativeFileSinkFormat::Csv => {
            write_csv_file_with_overwrite(df, plan.file_path, plan.allow_overwrite)
        }
        NativeFileSinkFormat::Parquet => {
            write_parquet_file_with_overwrite(df, plan.file_path, plan.allow_overwrite)
        }
        NativeFileSinkFormat::Json => {
            write_json_file_with_overwrite(df, plan.file_path, plan.allow_overwrite)
        }
        NativeFileSinkFormat::Xlsx => {
            write_excel_file_with_overwrite(df, plan.file_path, plan.allow_overwrite)
        }
        NativeFileSinkFormat::Xml => {
            write_xml_file_with_overwrite(df, plan.file_path, plan.allow_overwrite)
        }
    }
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

    std::fs::rename(&resolved_temp, &resolved_target).map_err(ExecutorError::from)
}

/// Imperative shell: write DataFrame as CSV format.
pub fn write_csv_file(df: &mut DataFrame, path: &RelativeOutputPath) -> Result<(), ExecutorError> {
    write_csv_file_with_overwrite(df, path, false)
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
    let mut write_df = seaglass_data_io::csv_formula::apply_csv_formula_policy(
        df,
        seaglass_data_io::csv_formula::CsvFormulaPolicy::Escape,
    )
    .map_err(|error| {
        ExecutorError::DataLoading(format!("Failed to apply CSV formula policy: {error}"))
    })?;
    atomic_default_output_file(path, allow_overwrite, |file| {
        CsvWriter::new(file)
            .with_separator(delimiter.as_byte())
            .include_header(true)
            .finish(&mut write_df)
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to write CSV: {e}")))
    })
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
    atomic_default_output_file(path, allow_overwrite, |file| {
        ParquetWriter::new(file)
            .with_compression(ParquetCompression::Snappy)
            .finish(df)
            .map(|_| ())
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to write Parquet: {e}")))
    })
}

/// Imperative shell: write DataFrame as JSON format.
///
/// Writes a JSON array (`[{...}, {...}]`) — valid JSON that any parser can read.
/// For newline-delimited JSON (NDJSON/JSONL), use the streaming writer.
pub fn write_json_file(df: &mut DataFrame, path: &RelativeOutputPath) -> Result<(), ExecutorError> {
    write_json_file_with_overwrite(df, path, false)
}

pub(crate) fn write_json_file_with_overwrite(
    df: &mut DataFrame,
    path: &RelativeOutputPath,
    allow_overwrite: bool,
) -> Result<(), ExecutorError> {
    atomic_default_output_file(path, allow_overwrite, |file| {
        JsonWriter::new(file)
            .with_json_format(JsonFormat::Json)
            .finish(df)
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to write JSON: {e}")))
    })
}

/// Imperative shell: write DataFrame as native Excel XLSX format.
#[cfg(not(target_arch = "wasm32"))]
pub fn write_excel_file(
    df: &mut DataFrame,
    path: &RelativeOutputPath,
) -> Result<(), ExecutorError> {
    write_excel_file_with_overwrite(df, path, false)
}

/// Imperative shell: write DataFrame as native Excel XLSX format with an explicit overwrite policy.
#[cfg(not(target_arch = "wasm32"))]
pub fn write_excel_file_with_overwrite(
    df: &mut DataFrame,
    path: &RelativeOutputPath,
    allow_overwrite: bool,
) -> Result<(), ExecutorError> {
    ensure_native_excel_sink_path_is_xlsx(path)?;
    let mut workbook = Workbook::new();
    let worksheet = workbook.add_worksheet();

    write_dataframe_to_worksheet(df, worksheet)?;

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
            "only native .xlsx Excel sinks are supported; legacy .xls and macro-enabled .xlsm workbooks remain unsupported".to_string(),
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
    write_excel_file_with_overwrite(df, path, false)
}

/// Imperative shell: write DataFrame as CSV fallback for WASM with overwrite policy.
#[cfg(target_arch = "wasm32")]
pub fn write_excel_file_with_overwrite(
    df: &mut DataFrame,
    path: &RelativeOutputPath,
    allow_overwrite: bool,
) -> Result<(), ExecutorError> {
    warn!("Native Excel writing not available in WASM. Saving as CSV format.");
    write_csv_file_with_overwrite(df, path, allow_overwrite)
}

/// Write a single cell value to an Excel worksheet.
///
/// Converts Polars AnyValue to the appropriate Excel type.
#[cfg(not(target_arch = "wasm32"))]
fn write_cell_value(
    worksheet: &mut Worksheet,
    row: u32,
    column: u16,
    value: AnyValue,
) -> Result<(), ExecutorError> {
    match value {
        AnyValue::Null => Ok(()),
        AnyValue::Boolean(b) => worksheet
            .write_boolean(row, column, b)
            .map(|_| ())
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to write boolean: {e}"))),
        AnyValue::Int8(i) => worksheet
            .write_number(row, column, i as f64)
            .map(|_| ())
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to write number: {e}"))),
        AnyValue::Int16(i) => worksheet
            .write_number(row, column, i as f64)
            .map(|_| ())
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to write number: {e}"))),
        AnyValue::Int32(i) => worksheet
            .write_number(row, column, i as f64)
            .map(|_| ())
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to write number: {e}"))),
        AnyValue::Int64(i) => worksheet
            .write_number(row, column, i as f64)
            .map(|_| ())
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to write number: {e}"))),
        AnyValue::UInt8(i) => worksheet
            .write_number(row, column, i as f64)
            .map(|_| ())
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to write number: {e}"))),
        AnyValue::UInt16(i) => worksheet
            .write_number(row, column, i as f64)
            .map(|_| ())
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to write number: {e}"))),
        AnyValue::UInt32(i) => worksheet
            .write_number(row, column, i as f64)
            .map(|_| ())
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to write number: {e}"))),
        AnyValue::UInt64(i) => worksheet
            .write_number(row, column, i as f64)
            .map(|_| ())
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to write number: {e}"))),
        AnyValue::Float32(f) => worksheet
            .write_number(row, column, f as f64)
            .map(|_| ())
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to write number: {e}"))),
        AnyValue::Float64(f) => worksheet
            .write_number(row, column, f)
            .map(|_| ())
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to write number: {e}"))),
        AnyValue::String(s) => worksheet
            .write_string(row, column, s)
            .map(|_| ())
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to write string: {e}"))),
        AnyValue::Date(d) => worksheet
            .write_string(row, column, d.to_string())
            .map(|_| ())
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to write date: {e}"))),
        AnyValue::Datetime(dt, _, _) => worksheet
            .write_string(row, column, dt.to_string())
            .map(|_| ())
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to write datetime: {e}"))),
        _ => worksheet
            .write_string(row, column, value.to_string())
            .map(|_| ())
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to write value: {e}"))),
    }
}

/// Write DataFrame data to an Excel worksheet.
#[cfg(not(target_arch = "wasm32"))]
fn write_dataframe_to_worksheet(
    df: &mut DataFrame,
    worksheet: &mut Worksheet,
) -> Result<(), ExecutorError> {
    let columns = df.columns();
    let row_count = df.height();
    debug_assert_eq!(
        columns.len(),
        df.width(),
        "DataFrame width must match columns"
    );
    debug_assert!(
        u32::try_from(row_count.saturating_add(EXCEL_DATA_ROW_OFFSET_COUNT)).is_ok(),
        "Excel row index must fit rust_xlsxwriter row type"
    );

    // Write headers
    for (column_index, column) in columns.iter().enumerate() {
        let worksheet_column_index = u16::try_from(column_index).map_err(|_| {
            ExecutorError::DataLoading("Excel column index exceeds supported range".to_string())
        })?;
        worksheet
            .write_string(
                EXCEL_HEADER_ROW_INDEX,
                worksheet_column_index,
                column.name().as_str(),
            )
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to write header: {e}")))?;
    }

    // Write data rows
    for row_index in 0..row_count {
        let worksheet_row_index =
            u32::try_from(row_index.saturating_add(EXCEL_DATA_ROW_OFFSET_COUNT)).map_err(|_| {
                ExecutorError::DataLoading("Excel row index exceeds supported range".to_string())
            })?;

        for (column_index, column) in columns.iter().enumerate() {
            let worksheet_column_index = u16::try_from(column_index).map_err(|_| {
                ExecutorError::DataLoading("Excel column index exceeds supported range".to_string())
            })?;
            let cell_value = column.get(row_index).map_err(|e| {
                ExecutorError::DataLoading(format!("Failed to get cell value: {e}"))
            })?;

            write_cell_value(
                worksheet,
                worksheet_row_index,
                worksheet_column_index,
                cell_value,
            )?;
        }
    }

    Ok(())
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

/// Functional core: convert a DataFrame to CSV string (in-memory, no file I/O).
pub fn dataframe_to_csv(df: &mut DataFrame) -> Result<String, ExecutorError> {
    dataframe_to_csv_with_delimiter(df, CsvDelimiter::Comma)
}

/// Functional core: convert a DataFrame to CSV string with an explicit delimiter.
pub fn dataframe_to_csv_with_delimiter(
    df: &mut DataFrame,
    delimiter: CsvDelimiter,
) -> Result<String, ExecutorError> {
    let mut buffer = Cursor::new(Vec::new());

    CsvWriter::new(&mut buffer)
        .with_separator(delimiter.as_byte())
        .include_header(true)
        .finish(df)
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to convert to CSV: {e}")))?;

    let data = buffer.into_inner();
    String::from_utf8(data)
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to convert bytes to string: {e}")))
}

/// Functional core: convert a DataFrame to XML string (in-memory, no file I/O).
pub fn dataframe_to_xml(df: &mut DataFrame) -> Result<String, ExecutorError> {
    let columns = df.columns();
    let row_count = df.height();
    debug_assert_eq!(
        columns.len(),
        df.width(),
        "DataFrame width must match columns"
    );
    debug_assert!(
        columns
            .iter()
            .all(|column| !column.name().as_str().trim().is_empty()),
        "XML column element names must not be empty"
    );

    let buffer = Cursor::new(Vec::new());
    let mut writer = Writer::new(buffer);

    writer
        .write_event(Event::Start(BytesStart::new("dataset")))
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to write XML start: {e}")))?;

    write_xml_metadata_to_writer(&mut writer, df)?;

    write_xml_data_to_writer(&mut writer, columns, row_count)?;

    writer
        .write_event(Event::End(BytesEnd::new("dataset")))
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to write dataset end: {e}")))?;

    let buffer = writer.into_inner();
    let data = buffer.into_inner();
    String::from_utf8(data).map_err(|e| {
        ExecutorError::DataLoading(format!("Failed to convert XML bytes to string: {e}"))
    })
}

fn write_xml_data_to_writer<W: std::io::Write>(
    writer: &mut Writer<W>,
    columns: &[Column],
    row_count: usize,
) -> Result<(), ExecutorError> {
    debug_assert!(
        columns
            .iter()
            .all(|column| !column.name().as_str().trim().is_empty()),
        "XML data column names must not be empty"
    );
    debug_assert!(
        columns.iter().all(|column| column.len() == row_count),
        "XML row count must match every column length"
    );

    writer
        .write_event(Event::Start(BytesStart::new("data")))
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to write data start: {e}")))?;

    for row_index in 0..row_count {
        write_xml_row_to_writer(writer, columns, row_index)?;
    }

    writer
        .write_event(Event::End(BytesEnd::new("data")))
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to write data end: {e}")))?;

    Ok(())
}

fn write_xml_row_to_writer<W: std::io::Write>(
    writer: &mut Writer<W>,
    columns: &[Column],
    row_index: usize,
) -> Result<(), ExecutorError> {
    debug_assert!(
        columns
            .iter()
            .all(|column| !column.name().as_str().trim().is_empty()),
        "XML row column names must not be empty"
    );
    debug_assert!(
        columns.iter().all(|column| row_index < column.len()),
        "XML row index must be valid for every column"
    );

    writer
        .write_event(Event::Start(BytesStart::new("row")))
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to write row start: {e}")))?;

    for column in columns {
        write_xml_cell_to_writer(writer, column, row_index)?;
    }

    writer
        .write_event(Event::End(BytesEnd::new("row")))
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to write row end: {e}")))?;

    Ok(())
}

fn write_xml_cell_to_writer<W: std::io::Write>(
    writer: &mut Writer<W>,
    column: &Column,
    row_index: usize,
) -> Result<(), ExecutorError> {
    let column_name = column.name();
    debug_assert!(
        !column_name.as_str().trim().is_empty(),
        "XML cell column name must not be empty"
    );
    debug_assert!(
        row_index < column.len(),
        "XML cell row index must be in bounds"
    );

    let cell_value = column
        .get(row_index)
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to get cell value: {e}")))?;

    match cell_value {
        AnyValue::Null => {
            let mut elem = BytesStart::new(column_name as &str);
            elem.push_attribute(("null", "true"));
            writer
                .write_event(Event::Empty(elem))
                .map_err(|e| ExecutorError::DataLoading(format!("Failed to write null value: {e}")))
        }
        _ => write_xml_text_cell_to_writer(writer, column_name as &str, cell_value),
    }
}

fn write_xml_text_cell_to_writer<W: std::io::Write>(
    writer: &mut Writer<W>,
    column_name: &str,
    cell_value: AnyValue,
) -> Result<(), ExecutorError> {
    debug_assert!(
        !column_name.trim().is_empty(),
        "XML text cell name must not be empty"
    );
    debug_assert!(
        !matches!(cell_value, AnyValue::Null),
        "XML text cell helper requires non-null values"
    );

    writer
        .write_event(Event::Start(BytesStart::new(column_name)))
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to write column start: {e}")))?;

    let value_str = format_xml_value(cell_value);
    writer
        .write_event(Event::Text(BytesText::new(&value_str)))
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to write value: {e}")))?;

    writer
        .write_event(Event::End(BytesEnd::new(column_name)))
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to write column end: {e}")))?;

    Ok(())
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

/// Functional core: write XML metadata section to a writer (in-memory, no file I/O).
fn write_xml_metadata_to_writer<W: std::io::Write>(
    writer: &mut Writer<W>,
    df: &DataFrame,
) -> Result<(), ExecutorError> {
    let columns = df.columns();
    let column_count = df.width();
    let row_count = df.height();
    debug_assert_eq!(
        column_count,
        columns.len(),
        "DataFrame width must match columns"
    );
    debug_assert!(
        columns
            .iter()
            .all(|column| !column.name().as_str().trim().is_empty()),
        "XML metadata column names must not be empty"
    );

    writer
        .write_event(Event::Start(BytesStart::new("metadata")))
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to write metadata start: {e}")))?;

    writer
        .write_event(Event::Start(BytesStart::new("column_count")))
        .map_err(|e| {
            ExecutorError::DataLoading(format!("Failed to write column_count start: {e}"))
        })?;
    writer
        .write_event(Event::Text(BytesText::new(&column_count.to_string())))
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to write column count: {e}")))?;
    writer
        .write_event(Event::End(BytesEnd::new("column_count")))
        .map_err(|e| {
            ExecutorError::DataLoading(format!("Failed to write column_count end: {e}"))
        })?;

    writer
        .write_event(Event::Start(BytesStart::new("row_count")))
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to write row_count start: {e}")))?;
    writer
        .write_event(Event::Text(BytesText::new(&row_count.to_string())))
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to write row count: {e}")))?;
    writer
        .write_event(Event::End(BytesEnd::new("row_count")))
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to write row_count end: {e}")))?;

    writer
        .write_event(Event::Start(BytesStart::new("schema")))
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to write schema start: {e}")))?;

    for column in columns {
        let mut elem = BytesStart::new("column");
        elem.push_attribute(("name", column.name().as_str()));
        elem.push_attribute(("type", column.dtype().to_string().as_str()));
        writer.write_event(Event::Empty(elem)).map_err(|e| {
            ExecutorError::DataLoading(format!("Failed to write column schema: {e}"))
        })?;
    }

    writer
        .write_event(Event::End(BytesEnd::new("schema")))
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to write schema end: {e}")))?;

    writer
        .write_event(Event::End(BytesEnd::new("metadata")))
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to write metadata end: {e}")))?;

    Ok(())
}

/// Functional core: format a Polars AnyValue for XML output.
pub fn format_xml_value(value: AnyValue) -> String {
    match value {
        AnyValue::Null => String::new(),
        AnyValue::Boolean(b) => b.to_string(),
        AnyValue::Int8(i) => i.to_string(),
        AnyValue::Int16(i) => i.to_string(),
        AnyValue::Int32(i) => i.to_string(),
        AnyValue::Int64(i) => i.to_string(),
        AnyValue::UInt8(i) => i.to_string(),
        AnyValue::UInt16(i) => i.to_string(),
        AnyValue::UInt32(i) => i.to_string(),
        AnyValue::UInt64(i) => i.to_string(),
        AnyValue::Float32(f) => f.to_string(),
        AnyValue::Float64(f) => f.to_string(),
        AnyValue::String(s) => escape_xml_text(s),
        AnyValue::Date(d) => d.to_string(),
        AnyValue::Datetime(dt, _, _) => dt.to_string(),
        _ => value.to_string(),
    }
}

/// Functional core: escape special XML characters in text.
pub fn escape_xml_text(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use seaglass_data_io::json::read_json_to_dataframe;
    use std::fs;

    const POLICY_TEST_ROWS: usize = 2;
    const POLICY_TEST_COLUMNS: usize = 1;
    const POLICY_TEST_SCHEMA_FIELDS: usize = POLICY_TEST_COLUMNS;
    const POLICY_TEST_ESTIMATED_BYTES: usize = 128;
    const OVERSIZE_REQUEST_ROWS: usize = 3;
    const OVERSIZE_LIMIT_ROWS: usize = 2;

    fn relative_test_output(name: &str) -> RelativeOutputPath {
        fs::create_dir_all("target/tmp").expect("target tmp dir should exist");
        RelativeOutputPath::try_from(format!("target/tmp/{name}-{}", std::process::id()))
            .expect("relative test path should parse")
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

        assert!(matches!(error, ExecutorError::MemoryBudgetExceeded { .. }));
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

    #[test]
    fn legacy_excel_sink_boundary_rejects_before_output_file_creation() {
        let path = RelativeOutputPath::try_from("pipeline-excel-sink-unsupported.xls".to_string())
            .expect("relative test path should parse");
        let target = DataFrameWriteTarget::new(&path, "xls");
        let mut df = DataFrame::default();

        let error = write_dataframe_to_file(&mut df, target)
            .expect_err("legacy Excel sink should reject before writing");

        assert!(
            matches!(error, ExecutorError::UnsupportedFormat(ref message) if message.contains("legacy .xls export is not supported") || message.contains("only native .xlsx Excel sinks are supported")),
            "unexpected error: {error}"
        );
        assert!(
            !path.as_path().exists(),
            "unsupported sink must not create an output file"
        );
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

        write_dataframe_to_file(&mut df, target).expect("JSON sink should write");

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
        let mut df = df!("name" => ["alice"]).expect("dataframe should build");

        write_dataframe_to_file(&mut df, target).expect("explicit overwrite should write");

        let written = fs::read_to_string(path.as_path()).expect("output should be readable");
        assert!(written.contains("name"));
        assert!(written.contains("alice"));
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
