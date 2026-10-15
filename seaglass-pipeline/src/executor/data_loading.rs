//! Data loading logic for the pipeline executor.
//!
//! This module handles reading data from various file formats (CSV, Parquet,
//! JSON, Excel). Output formatting and writing lives in `data_format`.

use super::ExecutorError;
use crate::schema::IoConfig;
use polars::prelude::*;
use polars_io::prelude::{CsvEncoding, CsvParseOptions};
use seaglass_data_io::file_formats::{
    FileFormat, PRESERVES_TABULAR_DATA_IO_UNSUPPORTED_REASON, TabularFileBoundary,
    TabularFileDirection, TabularFilePlatform, ensure_tabular_path_supported,
};
use std::fs::File;
use std::io::Cursor;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) fn csv_read_options(has_header: bool) -> CsvReadOptions {
    CsvReadOptions {
        path: None,
        rechunk: false,
        n_threads: None,
        low_memory: false,
        n_rows: None,
        row_index: None,
        columns: None,
        projection: None,
        schema: None,
        schema_overwrite: None,
        column_names_overwrite: None,
        dtype_overwrite: None,
        parse_options: Arc::new(csv_parse_options()),
        has_header,
        chunk_size: 1 << 18,
        skip_rows: 0,
        skip_lines: 0,
        skip_rows_after_header: 0,
        infer_schema_length: Some(100),
        infer_schema_files: NonZeroUsize::MAX,
        raise_if_empty: true,
        ignore_errors: false,
        fields_to_cast: Vec::new(),
    }
}

fn csv_parse_options() -> CsvParseOptions {
    CsvParseOptions {
        separator: b',',
        quote_char: Some(b'"'),
        eol_char: b'\n',
        encoding: CsvEncoding::Utf8,
        null_values: None,
        missing_is_null: true,
        truncate_ragged_lines: false,
        comment_prefix: None,
        try_parse_dates: false,
        decimal_comma: false,
    }
}

const JSON_SCHEMA_INFER_ROW_COUNT: usize = 100;
const BYTES_PER_KIBIBYTE: u64 = 1024;
const KIBIBYTES_PER_MEBIBYTE: u64 = 1024;
const DEFAULT_WHOLE_FILE_READ_LIMIT_MIB: u64 = 64;
const MISSING_INPUT_SCHEMA_VALUE: &str = "<missing>";
const ABSENT_INPUT_SCHEMA_VALUE: &str = "<absent>";

fn json_infer_schema_len() -> Result<NonZeroUsize, ExecutorError> {
    NonZeroUsize::new(JSON_SCHEMA_INFER_ROW_COUNT).ok_or_else(|| {
        ExecutorError::Configuration(
            "JSON schema inference row count must be greater than zero".to_string(),
        )
    })
}

/// Supported data formats
#[derive(Debug, Clone)]
pub enum DataFormat {
    Csv,
    Parquet,
    Json,
    Excel,
    Xml,
}

impl DataFormat {
    /// Functional core: detect format from file extension.
    pub fn from_extension(file_path: &str) -> Option<Self> {
        let ext = file_path.split('.').next_back()?.to_lowercase();
        match ext.as_str() {
            "csv" => Some(DataFormat::Csv),
            "parquet" => Some(DataFormat::Parquet),
            "json" => Some(DataFormat::Json),
            "xlsx" | "xls" | "xlsm" => Some(DataFormat::Excel),
            "xml" => Some(DataFormat::Xml),
            _ => None,
        }
    }

    /// Functional core: parse format from string configuration.
    pub fn from_config_string(format: &str) -> Result<Self, ExecutorError> {
        match format {
            "csv" => Ok(DataFormat::Csv),
            "parquet" => Ok(DataFormat::Parquet),
            "json" => Ok(DataFormat::Json),
            "excel" | "xlsx" | "xls" => Ok(DataFormat::Excel),
            "xml" => Ok(DataFormat::Xml),
            "yaml" | "yml" | "toml" => Err(ExecutorError::UnsupportedFormat(
                "format is not part of the CSV/Parquet/Excel/JSON/generated XML tabular source/sink matrix".to_string(),
            )),
            "pr" | "prb" | "preserves" => Err(ExecutorError::UnsupportedFormat(
                PRESERVES_TABULAR_DATA_IO_UNSUPPORTED_REASON.to_string(),
            )),
            _ => Err(ExecutorError::UnsupportedFormat(format.to_string())),
        }
    }

    /// Functional core: get string representation of the format.
    pub fn as_str(&self) -> &'static str {
        match self {
            DataFormat::Csv => "CSV",
            DataFormat::Parquet => "Parquet",
            DataFormat::Json => "JSON",
            DataFormat::Excel => "Excel",
            DataFormat::Xml => "XML",
        }
    }

    /// Functional core: map pipeline formats to tabular file I/O formats.
    pub fn tabular_file_format(&self) -> Option<FileFormat> {
        match self {
            DataFormat::Csv => Some(FileFormat::Csv),
            DataFormat::Parquet => Some(FileFormat::Parquet),
            DataFormat::Json => Some(FileFormat::Json),
            DataFormat::Excel => Some(FileFormat::Excel),
            DataFormat::Xml => Some(FileFormat::Xml),
        }
    }

    /// Functional core: resolve a tabular source/sink boundary descriptor.
    pub fn tabular_file_boundary(
        &self,
        direction: TabularFileDirection,
        platform: TabularFilePlatform,
    ) -> Option<TabularFileBoundary> {
        self.tabular_file_format()
            .map(|format| format.tabular_file_boundary(direction, platform))
    }
}

fn current_tabular_platform() -> TabularFilePlatform {
    #[cfg(not(target_arch = "wasm32"))]
    {
        TabularFilePlatform::Native
    }
    #[cfg(target_arch = "wasm32")]
    {
        TabularFilePlatform::Wasm
    }
}

pub(crate) fn tabular_boundary_for_format(
    format: &DataFormat,
    direction: TabularFileDirection,
) -> Option<TabularFileBoundary> {
    format.tabular_file_boundary(direction, current_tabular_platform())
}

pub(crate) fn ensure_tabular_boundary_supported(
    format: &DataFormat,
    direction: TabularFileDirection,
) -> Result<(), ExecutorError> {
    ensure_tabular_boundary_supported_for_platform(format, direction, current_tabular_platform())
}

pub(crate) fn ensure_tabular_boundary_supported_for_platform(
    format: &DataFormat,
    direction: TabularFileDirection,
    platform: TabularFilePlatform,
) -> Result<(), ExecutorError> {
    if let Some(boundary) = format.tabular_file_boundary(direction, platform) {
        if !boundary.is_supported() {
            return Err(ExecutorError::UnsupportedFormat(
                boundary
                    .unsupported_reason()
                    .unwrap_or("tabular file boundary is not supported")
                    .to_string(),
            ));
        }
    }
    Ok(())
}

/// Data loading configuration extracted from IoConfig (pure data)
#[derive(Debug, Clone)]
pub struct DataLoadConfig {
    pub format: DataFormat,
    pub has_header: bool,
    pub excel_sheet_name: Option<String>,
}

impl DataLoadConfig {
    /// Functional core: create from IoConfig.
    pub fn from_io_config(io_config: &IoConfig) -> Result<Self, ExecutorError> {
        Ok(Self {
            format: DataFormat::from_config_string(io_config.input_format.as_str())?,
            has_header: io_config.has_header,
            excel_sheet_name: io_config.excel_sheet_name.clone(),
        })
    }
}

/// Default whole-file read limit for native path-based loaders.
pub const DEFAULT_WHOLE_FILE_READ_LIMIT_BYTES: u64 = DEFAULT_WHOLE_FILE_READ_LIMIT_MIB
    .saturating_mul(KIBIBYTES_PER_MEBIBYTE)
    .saturating_mul(BYTES_PER_KIBIBYTE);

/// Shell-owned policy for native path loading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileLoadPolicy {
    pub approved_roots: Vec<PathBuf>,
    pub max_whole_file_read_bytes: u64,
}

impl FileLoadPolicy {
    pub fn new(approved_roots: Vec<PathBuf>, max_whole_file_read_bytes: u64) -> Self {
        Self {
            approved_roots,
            max_whole_file_read_bytes,
        }
    }

    pub fn for_input_files(input_files: &[String]) -> Self {
        let approved_roots = input_files
            .iter()
            .map(|path| approval_root_for_path(path))
            .collect();
        Self::new(approved_roots, DEFAULT_WHOLE_FILE_READ_LIMIT_BYTES)
    }
}

fn approval_root_for_path(file_path: &str) -> PathBuf {
    let requested = Path::new(file_path);
    requested
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf()
}

pub(crate) fn canonicalize_approved_roots(
    policy: &FileLoadPolicy,
) -> Result<Vec<PathBuf>, ExecutorError> {
    policy
        .approved_roots
        .iter()
        .map(|root| {
            root.canonicalize().map_err(|error| {
                ExecutorError::IoError(format!(
                    "Failed to canonicalize approved root '{}': {error}",
                    root.display()
                ))
            })
        })
        .collect()
}

pub(crate) fn validate_input_path(
    file_path: &str,
    policy: &FileLoadPolicy,
) -> Result<PathBuf, ExecutorError> {
    if file_path.trim().is_empty() {
        return Err(ExecutorError::Configuration(
            "Input path must not be empty".to_string(),
        ));
    }
    ensure_whole_file_read_limit_policy(policy)?;

    debug_assert!(!file_path.trim().is_empty(), "input path must not be empty");
    debug_assert!(
        policy.max_whole_file_read_bytes > 0,
        "whole-file read limit must be positive"
    );

    let requested = Path::new(file_path);
    let canonical_path = requested.canonicalize().map_err(|error| {
        ExecutorError::IoError(format!(
            "Failed to canonicalize input path '{}': {error}",
            requested.display()
        ))
    })?;
    let canonical_roots = canonicalize_approved_roots(policy)?;

    if canonical_roots
        .iter()
        .any(|approved_root| canonical_path.starts_with(approved_root))
    {
        return Ok(canonical_path);
    }

    Err(ExecutorError::PathNotApproved {
        path: canonical_path,
        approved_roots: canonical_roots,
    })
}

pub(crate) fn enforce_whole_file_read_limit(
    path: &Path,
    policy: &FileLoadPolicy,
) -> Result<u64, ExecutorError> {
    ensure_whole_file_read_limit_policy(policy)?;
    let size_bytes = std::fs::metadata(path)
        .map_err(|error| {
            ExecutorError::IoError(format!("Failed to stat '{}': {error}", path.display()))
        })?
        .len();
    if size_bytes > policy.max_whole_file_read_bytes {
        return Err(ExecutorError::WholeFileReadLimitExceeded {
            path: path.to_path_buf(),
            size_bytes,
            limit_bytes: policy.max_whole_file_read_bytes,
        });
    }
    Ok(size_bytes)
}

fn ensure_whole_file_read_limit_policy(policy: &FileLoadPolicy) -> Result<(), ExecutorError> {
    if policy.max_whole_file_read_bytes == 0 {
        return Err(ExecutorError::Configuration(
            "Whole-file read limit must be positive".to_string(),
        ));
    }
    Ok(())
}

pub(crate) fn admit_multi_input_file_set(
    input_files: &[String],
    policy: &FileLoadPolicy,
) -> Result<(), ExecutorError> {
    ensure_whole_file_read_limit_policy(policy)?;
    let mut aggregate_size_bytes = 0_u64;
    for input_file in input_files {
        let approved_path = validate_input_path(input_file, policy)?;
        let size_bytes = enforce_whole_file_read_limit(&approved_path, policy)?;
        aggregate_size_bytes = aggregate_size_bytes
            .checked_add(size_bytes)
            .ok_or_else(|| ExecutorError::AggregateInputReadLimitExceeded {
                path: approved_path.clone(),
                aggregate_size_bytes: u64::MAX,
                limit_bytes: policy.max_whole_file_read_bytes,
            })?;
        if aggregate_size_bytes > policy.max_whole_file_read_bytes {
            return Err(ExecutorError::AggregateInputReadLimitExceeded {
                path: approved_path,
                aggregate_size_bytes,
                limit_bytes: policy.max_whole_file_read_bytes,
            });
        }
    }
    Ok(())
}

pub(crate) fn append_matching_input_frame(
    combined: &mut DataFrame,
    next: DataFrame,
    input_file: &str,
) -> Result<(), ExecutorError> {
    let aligned = align_matching_input_schema(combined, next, input_file)?;
    let expected_rows =
        checked_aggregate_row_count(combined.height(), aligned.height(), Path::new(input_file))?;
    combined.vstack_mut(&aligned).map_err(|error| {
        ExecutorError::DataLoading(format!(
            "Failed to concatenate input '{}': {error}",
            input_file
        ))
    })?;
    debug_assert_eq!(
        combined.height(),
        expected_rows,
        "vertical input concatenation must preserve the checked row total"
    );
    Ok(())
}

fn align_matching_input_schema(
    expected: &DataFrame,
    actual: DataFrame,
    input_file: &str,
) -> Result<DataFrame, ExecutorError> {
    for expected_column in expected.columns() {
        let column_name = expected_column.name().as_str();
        let actual_column = actual.column(column_name).map_err(|_| {
            input_schema_mismatch(
                input_file,
                column_name,
                schema_dtype_name(expected_column.dtype()),
                MISSING_INPUT_SCHEMA_VALUE.to_string(),
            )
        })?;
        if expected_column.dtype() != actual_column.dtype() {
            return Err(input_schema_mismatch(
                input_file,
                column_name,
                schema_dtype_name(expected_column.dtype()),
                schema_dtype_name(actual_column.dtype()),
            ));
        }
    }
    for actual_column in actual.columns() {
        let column_name = actual_column.name().as_str();
        if expected.column(column_name).is_err() {
            return Err(input_schema_mismatch(
                input_file,
                column_name,
                ABSENT_INPUT_SCHEMA_VALUE.to_string(),
                schema_dtype_name(actual_column.dtype()),
            ));
        }
    }

    let aligned_columns = expected
        .columns()
        .iter()
        .map(|column| actual.column(column.name().as_str()).cloned())
        .collect::<PolarsResult<Vec<_>>>()?;
    DataFrame::new(actual.height(), aligned_columns).map_err(ExecutorError::from)
}

fn input_schema_mismatch(
    input_file: &str,
    column: &str,
    expected: String,
    actual: String,
) -> ExecutorError {
    ExecutorError::InputSchemaMismatch {
        path: PathBuf::from(input_file),
        column: column.to_string(),
        expected,
        actual,
    }
}

fn schema_dtype_name(dtype: &DataType) -> String {
    format!("{dtype:?}")
}

fn checked_aggregate_row_count(
    current_rows: usize,
    additional_rows: usize,
    path: &Path,
) -> Result<usize, ExecutorError> {
    current_rows.checked_add(additional_rows).ok_or_else(|| {
        let current_rows = u128::try_from(current_rows).unwrap_or(u128::MAX);
        let additional_rows = u128::try_from(additional_rows).unwrap_or(u128::MAX);
        ExecutorError::AggregateInputRowLimitExceeded {
            path: path.to_path_buf(),
            requested_rows: current_rows.saturating_add(additional_rows),
            limit_rows: u128::try_from(usize::MAX).unwrap_or(u128::MAX),
        }
    })
}

/// Trait for loading data - allows dependency injection
pub trait DataLoader {
    fn load_data_from_path(
        &self,
        path: &str,
        config: &DataLoadConfig,
    ) -> Result<DataFrame, ExecutorError>;
}

/// Async trait for loading data - non-blocking I/O operations.
/// Note: This trait is used internally and doesn't require Send bounds.
/// Native only — uses tokio::task::spawn_blocking.
#[cfg(not(target_arch = "wasm32"))]
#[allow(async_fn_in_trait)]
pub trait AsyncDataLoader {
    async fn load_data_from_path_async(
        &self,
        path: String,
        config: DataLoadConfig,
    ) -> Result<DataFrame, ExecutorError>;
}

/// Default implementation using Polars
pub struct PolarsDataLoader;

/// Imperative shell: core loading logic shared between sync and async implementations.
/// Tiger Style: Extract shared logic to eliminate duplication.
fn load_data_by_format(
    path: &str,
    config: &DataLoadConfig,
    policy: &FileLoadPolicy,
) -> Result<DataFrame, ExecutorError> {
    ensure_tabular_path_supported(path)
        .map_err(|error| ExecutorError::UnsupportedFormat(error.to_string()))?;
    ensure_tabular_boundary_supported(&config.format, TabularFileDirection::Source)?;
    let approved_path = validate_input_path(path, policy)?;
    debug_assert!(
        !approved_path.as_os_str().is_empty(),
        "approved data input path must not be empty"
    );
    debug_assert!(
        policy.max_whole_file_read_bytes > 0,
        "whole-file read limit must be positive"
    );

    match config.format {
        DataFormat::Csv => {
            let file = File::open(&approved_path)
                .map_err(|e| ExecutorError::IoError(format!("Failed to open CSV file: {e}")))?;
            load_csv_from_file(file, config.has_header)
        }
        DataFormat::Parquet => {
            let file = File::open(&approved_path)
                .map_err(|e| ExecutorError::IoError(format!("Failed to open Parquet file: {e}")))?;
            load_parquet_from_file(file)
        }
        DataFormat::Json => {
            let file = File::open(&approved_path)
                .map_err(|e| ExecutorError::IoError(format!("Failed to open JSON file: {e}")))?;
            load_json_from_file_with_policy(file, &approved_path, policy)
        }
        DataFormat::Excel => {
            ensure_native_excel_source_path_is_xlsx(&approved_path)?;
            load_excel_data(approved_path.as_path(), config.excel_sheet_name.as_deref())
        }
        DataFormat::Xml => load_generated_xml_data(&approved_path, policy),
    }
}

fn ensure_native_excel_source_path_is_xlsx(path: &Path) -> Result<(), ExecutorError> {
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase);
    if extension.as_deref() != Some("xlsx") {
        return Err(ExecutorError::UnsupportedFormat(
            "only native .xlsx Excel sources are supported; legacy .xls and macro-enabled .xlsm workbooks remain unsupported".to_string(),
        ));
    }
    Ok(())
}

impl DataLoader for PolarsDataLoader {
    fn load_data_from_path(
        &self,
        path: &str,
        config: &DataLoadConfig,
    ) -> Result<DataFrame, ExecutorError> {
        let policy = FileLoadPolicy::for_input_files(&[path.to_string()]);
        load_data_by_format(path, config, &policy)
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl AsyncDataLoader for PolarsDataLoader {
    async fn load_data_from_path_async(
        &self,
        path: String,
        config: DataLoadConfig,
    ) -> Result<DataFrame, ExecutorError> {
        // Move file I/O and data loading to background thread
        let policy = FileLoadPolicy::for_input_files(std::slice::from_ref(&path));
        tokio::task::spawn_blocking(move || load_data_by_format(&path, &config, &policy))
            .await
            .map_err(|e| ExecutorError::IoError(format!("Background data loading failed: {e}")))?
    }
}

/// Functional core: validate pipeline IO configuration.
pub fn validate_io_config(io_config: &IoConfig) -> Result<(), ExecutorError> {
    if io_config.input_files.is_empty() {
        return Err(ExecutorError::Configuration(
            "No input files specified".to_string(),
        ));
    }

    // Validate format and every configured input path before executor I/O.
    DataFormat::from_config_string(io_config.input_format.as_str())?;
    for input_file in &io_config.input_files {
        ensure_tabular_path_supported(input_file)
            .map_err(|error| ExecutorError::UnsupportedFormat(error.to_string()))?;
    }

    Ok(())
}

/// Imperative shell: load input data from pipeline configuration.
pub fn load_input_data(pipeline: &crate::schema::Pipeline) -> Result<DataFrame, ExecutorError> {
    let policy = FileLoadPolicy::for_input_files(&pipeline.io.input_files);
    load_input_data_with_policy(pipeline, &policy)
}

/// Imperative shell: load input data using an explicit shell-supplied policy.
pub fn load_input_data_with_policy(
    pipeline: &crate::schema::Pipeline,
    policy: &FileLoadPolicy,
) -> Result<DataFrame, ExecutorError> {
    validate_io_config(&pipeline.io)?;
    let config = DataLoadConfig::from_io_config(&pipeline.io)?;
    let mut input_files = pipeline.io.input_files.iter();
    let first_input = input_files
        .next()
        .ok_or_else(|| ExecutorError::Configuration("No input files specified".to_string()))?;

    if pipeline.io.input_files.len() == 1 {
        return load_data_from_file_with_policy(first_input, &config, policy);
    }

    admit_multi_input_file_set(&pipeline.io.input_files, policy)?;
    let mut combined = load_data_from_file_with_policy(first_input, &config, policy)?;
    for input_file in input_files {
        let next = load_data_from_file_with_policy(input_file, &config, policy)?;
        append_matching_input_frame(&mut combined, next, input_file)?;
    }
    Ok(combined)
}

/// Imperative shell: I/O function separated from business logic.
pub fn load_data_from_file(
    file_path: &str,
    config: &DataLoadConfig,
) -> Result<DataFrame, ExecutorError> {
    let policy = FileLoadPolicy::for_input_files(&[file_path.to_string()]);
    load_data_from_file_with_policy(file_path, config, &policy)
}

/// Imperative shell: I/O function with explicit path approval and size policy.
pub fn load_data_from_file_with_policy(
    file_path: &str,
    config: &DataLoadConfig,
    policy: &FileLoadPolicy,
) -> Result<DataFrame, ExecutorError> {
    load_data_by_format(file_path, config, policy)
}

/// Imperative shell: load CSV data from file.
fn load_csv_from_file(file: File, has_header: bool) -> Result<DataFrame, ExecutorError> {
    csv_read_options(has_header)
        .into_reader_with_file_handle(file)
        .finish()
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to read CSV: {e}")))
}

/// Imperative shell: load Parquet data from file.
fn load_parquet_from_file(file: File) -> Result<DataFrame, ExecutorError> {
    ParquetReader::new(file)
        .finish()
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to read Parquet: {e}")))
}

/// Imperative shell: load JSON data from file.
///
/// Auto-detects format: JSON array (`[{...}]`) vs NDJSON (`{...}\n{...}`).
/// Peeks at the first non-whitespace byte to decide.
pub(crate) fn load_json_from_file_with_policy(
    file: File,
    path: &Path,
    policy: &FileLoadPolicy,
) -> Result<DataFrame, ExecutorError> {
    use std::io::Read;

    enforce_whole_file_read_limit(path, policy)?;

    let mut buf = Vec::new();
    let mut file = file;
    file.read_to_end(&mut buf)
        .map_err(|e| ExecutorError::IoError(format!("Failed to read JSON file: {e}")))?;

    load_json_from_bytes_autodetect(&buf)
}

/// Functional core: load CSV data from bytes (in-memory, no file I/O).
pub fn load_csv_from_bytes(data: &[u8], has_header: bool) -> Result<DataFrame, ExecutorError> {
    let cursor = Cursor::new(data);
    csv_read_options(has_header)
        .into_reader_with_file_handle(cursor)
        .finish()
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to read CSV from bytes: {e}")))
}

/// Functional core: load JSON data from bytes (in-memory, no file I/O).
///
/// Auto-detects format: JSON array (`[{...}]`) vs NDJSON (`{...}\n{...}`).
pub fn load_json_from_bytes(data: &[u8]) -> Result<DataFrame, ExecutorError> {
    load_json_from_bytes_autodetect(data)
}

/// Functional core: detect JSON format and parse accordingly.
///
/// Peeks at the first non-whitespace byte:
/// - `[` → JSON array format
/// - `{` → NDJSON (newline-delimited JSON)
/// - anything else → try JSON array as fallback
fn load_json_from_bytes_autodetect(data: &[u8]) -> Result<DataFrame, ExecutorError> {
    let format = detect_json_format(data);
    let cursor = Cursor::new(data);
    JsonReader::new(cursor)
        .with_json_format(format)
        .infer_schema_len(Some(json_infer_schema_len()?))
        .finish()
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to read JSON from bytes: {e}")))
}

/// Functional core: detect whether bytes contain a JSON array or NDJSON.
fn detect_json_format(data: &[u8]) -> JsonFormat {
    // Skip BOM if present (UTF-8 BOM: EF BB BF)
    let data = if data.starts_with(&[0xEF, 0xBB, 0xBF]) {
        &data[3..]
    } else {
        data
    };

    // Find first non-whitespace byte
    for &byte in data {
        match byte {
            b' ' | b'\t' | b'\n' | b'\r' => continue,
            b'[' => return JsonFormat::Json,
            b'{' => return JsonFormat::JsonLines,
            _ => return JsonFormat::Json, // fallback
        }
    }

    JsonFormat::Json // empty input fallback
}

/// Imperative shell: load the bounded XML shape emitted by Seaglass XML sinks.
fn load_generated_xml_data(
    file_path: &Path,
    policy: &FileLoadPolicy,
) -> Result<DataFrame, ExecutorError> {
    enforce_whole_file_read_limit(file_path, policy)?;
    let xml = std::fs::read_to_string(file_path)
        .map_err(|e| ExecutorError::IoError(format!("Failed to read XML file: {e}")))?;
    load_generated_xml_from_str(&xml)
}

/// Functional core: load the bounded XML shape emitted by Seaglass XML sinks.
fn load_generated_xml_from_str(xml: &str) -> Result<DataFrame, ExecutorError> {
    seaglass_data_io::markup::read_generated_xml_to_dataframe(xml).map_err(generated_xml_error)
}

fn generated_xml_error(error: seaglass_data_io::markup::GeneratedXmlError) -> ExecutorError {
    match error {
        error @ seaglass_data_io::markup::GeneratedXmlError::UnsupportedShape(_) => {
            ExecutorError::UnsupportedFormat(error.to_string())
        }
        error @ (seaglass_data_io::markup::GeneratedXmlError::Parse(_)
        | seaglass_data_io::markup::GeneratedXmlError::DataFrame(_)) => {
            ExecutorError::DataLoading(error.to_string())
        }
    }
}

/// Imperative shell: load Excel data using external utils.
fn load_excel_data(file_path: &Path, sheet_name: Option<&str>) -> Result<DataFrame, ExecutorError> {
    use seaglass_data_io::excel::read_excel_to_dataframe;

    read_excel_to_dataframe(file_path.to_string_lossy().as_ref(), sheet_name)
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to read Excel: {e}")))
}

/// Functional core: add original row indices to DataFrame if not already present.
pub fn ensure_original_indices(df: &DataFrame) -> Result<DataFrame, ExecutorError> {
    if df.column("_original_row_index").is_ok() {
        Ok(df.clone())
    } else {
        let indices: Vec<i32> = (0..df.height() as i32).collect();
        let idx_series = Series::new("_original_row_index".into(), indices);
        let mut temp_df = df.clone();
        temp_df
            .with_column(idx_series.into())
            .map_err(|e| ExecutorError::DataAccess(format!("Failed to add index column: {e}")))?;
        Ok(temp_df)
    }
}

/// Functional core: remove original row indices from DataFrame if present.
pub fn remove_original_indices(df: DataFrame) -> Result<DataFrame, ExecutorError> {
    if df.column("_original_row_index").is_ok() {
        Ok(df
            .drop("_original_row_index")
            .map_err(|e| ExecutorError::DataAccess(format!("Failed to drop index column: {e}")))?)
    } else {
        Ok(df)
    }
}

/// Functional core: extract original row index from a DataFrame row.
///
/// Tiger Style: Bounds-checked type conversion to prevent undefined behavior
/// from negative values or values exceeding platform limits.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::usize_in_public_api,
        reason = "Polars row access API indexes rows with usize"
    )
)]
pub fn extract_original_row_index(df: &DataFrame, row: usize) -> Option<usize> {
    df.column("_original_row_index")
        .ok()
        .and_then(|col| col.get(row).ok())
        .and_then(|value| {
            if let polars::prelude::AnyValue::Int32(row_index) = value {
                return normalize_original_row_index_i32(row_index);
            }
            if let polars::prelude::AnyValue::Int64(row_index) = value {
                return normalize_original_row_index_i64(row_index);
            }
            None
        })
}

fn normalize_original_row_index_i32(row_index: i32) -> Option<usize> {
    if row_index < 0 {
        return None;
    }

    usize::try_from(row_index).ok()
}

fn normalize_original_row_index_i64(row_index: i64) -> Option<usize> {
    if row_index < 0 {
        return None;
    }

    usize::try_from(row_index).ok()
}

/// Functional core: create a DataFrame from CSV data (in-memory, no file I/O).
pub fn csv_to_dataframe(csv_data: &str) -> Result<DataFrame, ExecutorError> {
    let cursor = Cursor::new(csv_data.as_bytes());

    CsvReader::new(cursor)
        .finish()
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to parse CSV: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    const CONCATENATED_ROW_COUNT: usize = 3;
    const LAST_CONCATENATED_ROW_INDEX: usize = CONCATENATED_ROW_COUNT - 1;

    fn temp_root(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "seaglass-source-policy-{name}-{}",
            std::process::id()
        ));
        cleanup_temp_root(&root);
        fs::create_dir_all(&root).expect("temp root should be created");
        root
    }

    fn cleanup_temp_root(root: &Path) {
        match fs::remove_dir_all(root) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => panic!("temp root should be removable: {error}"),
        }
    }

    #[test]
    fn json_schema_inference_row_count_is_explicitly_nonzero() -> Result<(), ExecutorError> {
        let row_count = json_infer_schema_len()?;

        assert_eq!(row_count.get(), JSON_SCHEMA_INFER_ROW_COUNT);
        assert!(row_count.get() > 0);
        Ok(())
    }

    #[test]
    fn generated_xml_source_loads_rows_and_nulls() -> Result<(), ExecutorError> {
        let xml = r#"<dataset><metadata><column_count>2</column_count><row_count>2</row_count></metadata><data><row><name>Ada</name><city null="true"/></row><row><name>Grace</name><city>London</city></row></data></dataset>"#;

        let df = load_generated_xml_from_str(xml)?;

        assert_eq!(df.height(), 2);
        assert_eq!(df.width(), 2);
        assert!(df.column("name")?.get(0)?.to_string().contains("Ada"));
        assert!(df.column("name")?.get(1)?.to_string().contains("Grace"));
        assert_eq!(df.column("city")?.get(0)?.to_string(), "null");
        assert!(df.column("city")?.get(1)?.to_string().contains("London"));
        Ok(())
    }

    #[test]
    fn generated_xml_source_accepts_empty_metadata_sentinel() -> Result<(), ExecutorError> {
        let xml = r#"<dataset><metadata/><data><row><name>ALICE</name><value>1</value></row><row><name>BOB</name><value>2</value></row></data></dataset>"#;

        let df = load_generated_xml_from_str(xml)?;

        assert!(df.column("name").is_ok());
        assert!(df.column("value").is_ok());
        Ok(())
    }

    #[test]
    fn generated_xml_source_rejects_arbitrary_shape() {
        let error = load_generated_xml_from_str("<rows><row><name>Ada</name></row></rows>")
            .expect_err("arbitrary XML shape should not be accepted as generated XML");

        assert!(
            matches!(error, ExecutorError::UnsupportedFormat(ref message) if message.contains("only Seaglass-generated XML datasets")),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn generated_xml_source_file_loader_uses_policy() -> Result<(), ExecutorError> {
        let root = temp_root("generated-xml-source");
        let input = root.join("source.xml");
        fs::write(
            &input,
            r#"<dataset><metadata/><data><row><name>Ada</name></row></data></dataset>"#,
        )
        .expect("XML fixture should write");
        let input_path = input.to_string_lossy().to_string();
        let policy = FileLoadPolicy::for_input_files(std::slice::from_ref(&input_path));
        let config = DataLoadConfig {
            format: DataFormat::Xml,
            has_header: true,
            excel_sheet_name: None,
        };

        let df = load_data_by_format(&input_path, &config, &policy)?;

        assert_eq!(df.height(), 1);
        assert!(df.column("name")?.get(0)?.to_string().contains("Ada"));
        cleanup_temp_root(&root);
        Ok(())
    }

    #[test]
    fn legacy_excel_source_boundary_rejects_before_workbook_parse() {
        let root = temp_root("legacy-excel-source");
        let input = root.join("legacy.xls");
        fs::write(&input, b"not an xlsx workbook").expect("legacy placeholder should write");
        let input_path = input.to_string_lossy().to_string();
        let policy = FileLoadPolicy::for_input_files(std::slice::from_ref(&input_path));
        let config = DataLoadConfig {
            format: DataFormat::Excel,
            has_header: true,
            excel_sheet_name: None,
        };

        let error = load_data_by_format(&input_path, &config, &policy)
            .expect_err("legacy Excel source should reject before workbook parsing");

        assert!(
            matches!(error, ExecutorError::UnsupportedFormat(ref message) if message.contains("only native .xlsx Excel sources are supported")),
            "unexpected error: {error}"
        );
        cleanup_temp_root(&root);
    }

    #[test]
    fn preserves_source_paths_reject_before_approval_or_parser_io() {
        let missing_source = "target/tmp/missing-preserves-source.pr";
        let config = DataLoadConfig {
            format: DataFormat::Csv,
            has_header: true,
            excel_sheet_name: None,
        };
        let policy = FileLoadPolicy::for_input_files(&[missing_source.to_string()]);

        let error = load_data_by_format(missing_source, &config, &policy)
            .expect_err("Preserves path must reject before source I/O");

        assert!(matches!(
            error,
            ExecutorError::UnsupportedFormat(ref message)
                if message == PRESERVES_TABULAR_DATA_IO_UNSUPPORTED_REASON
        ));
    }

    #[test]
    fn preserves_format_configuration_is_rejected_explicitly() {
        for format in ["pr", "prb", "preserves"] {
            let error = DataFormat::from_config_string(format)
                .expect_err("Preserves format selector must fail closed");
            assert!(matches!(
                error,
                ExecutorError::UnsupportedFormat(ref message)
                    if message == PRESERVES_TABULAR_DATA_IO_UNSUPPORTED_REASON
            ));
        }
    }

    #[test]
    fn wasm_tabular_boundaries_reject_before_path_io() {
        for (format, direction, expected_message) in [
            (
                DataFormat::Csv,
                TabularFileDirection::Source,
                "WASM CSV source support requires browser byte input",
            ),
            (
                DataFormat::Csv,
                TabularFileDirection::Sink,
                "WASM CSV sink support is not implemented",
            ),
            (
                DataFormat::Parquet,
                TabularFileDirection::Source,
                "Parquet file source/sink support is native-only",
            ),
            (
                DataFormat::Parquet,
                TabularFileDirection::Sink,
                "Parquet file source/sink support is native-only",
            ),
            (
                DataFormat::Json,
                TabularFileDirection::Source,
                "JSON path-based file source/sink support is native-only",
            ),
            (
                DataFormat::Json,
                TabularFileDirection::Sink,
                "JSON path-based file source/sink support is native-only",
            ),
            (
                DataFormat::Xml,
                TabularFileDirection::Source,
                "generated-shape XML path-based file source/sink support is native-only",
            ),
            (
                DataFormat::Xml,
                TabularFileDirection::Sink,
                "generated-shape XML path-based file source/sink support is native-only",
            ),
        ] {
            let error = ensure_tabular_boundary_supported_for_platform(
                &format,
                direction,
                TabularFilePlatform::Wasm,
            )
            .expect_err("unsupported WASM tabular path boundary should reject");

            assert!(
                matches!(error, ExecutorError::UnsupportedFormat(ref message) if message.contains(expected_message)),
                "unexpected error for {format:?} {direction:?}: {error}"
            );
        }
    }

    #[test]
    fn multi_input_csv_files_concatenate_in_declaration_order() -> Result<(), ExecutorError> {
        let root = temp_root("multi-input-concat");
        let first = root.join("first.csv");
        let second = root.join("second.csv");
        fs::write(&first, "name,value\nfirst,1\nsecond,2\n")
            .expect("first CSV fixture should write");
        fs::write(&second, "value,name\n3,third\n").expect("second CSV fixture should write");
        let input_files = vec![
            first.to_string_lossy().to_string(),
            second.to_string_lossy().to_string(),
        ];
        let pipeline = csv_input_pipeline(input_files.clone());
        let policy = FileLoadPolicy::for_input_files(&input_files);

        let dataframe = load_input_data_with_policy(&pipeline, &policy)?;

        assert_eq!(dataframe.height(), CONCATENATED_ROW_COUNT);
        let names = dataframe.column("name")?.str()?;
        assert_eq!(names.get(0), Some("first"));
        assert_eq!(names.get(LAST_CONCATENATED_ROW_INDEX), Some("third"));
        cleanup_temp_root(&root);
        Ok(())
    }

    #[test]
    fn multi_input_schema_mismatch_names_file_and_column() {
        let root = temp_root("multi-input-mismatch");
        let first = root.join("first.csv");
        let second = root.join("second.csv");
        fs::write(&first, "name,value\nfirst,1\n").expect("first CSV fixture should write");
        fs::write(&second, "name,value\nsecond,text\n").expect("second CSV fixture should write");
        let input_files = vec![
            first.to_string_lossy().to_string(),
            second.to_string_lossy().to_string(),
        ];
        let pipeline = csv_input_pipeline(input_files.clone());
        let policy = FileLoadPolicy::for_input_files(&input_files);

        let error = load_input_data_with_policy(&pipeline, &policy)
            .expect_err("mismatched second schema must fail closed");

        assert!(matches!(
            error,
            ExecutorError::InputSchemaMismatch {
                ref path,
                ref column,
                ..
            } if path == &second && column == "value"
        ));
        cleanup_temp_root(&root);
    }

    #[test]
    fn multi_input_aggregate_byte_limit_fails_before_loading() {
        let root = temp_root("multi-input-byte-limit");
        let first = root.join("first.csv");
        let second = root.join("second.csv");
        fs::write(&first, "name\nfirst\n").expect("first CSV fixture should write");
        fs::write(&second, "name\nsecond\n").expect("second CSV fixture should write");
        let input_files = vec![
            first.to_string_lossy().to_string(),
            second.to_string_lossy().to_string(),
        ];
        let first_size = fs::metadata(&first)
            .expect("first CSV metadata should load")
            .len();
        let second_size = fs::metadata(&second)
            .expect("second CSV metadata should load")
            .len();
        let per_file_limit = first_size.max(second_size);
        let pipeline = csv_input_pipeline(input_files.clone());
        let policy = FileLoadPolicy::new(vec![root.clone()], per_file_limit);

        let error = load_input_data_with_policy(&pipeline, &policy)
            .expect_err("aggregate input bytes above the existing cap must fail");

        assert!(matches!(
            error,
            ExecutorError::AggregateInputReadLimitExceeded {
                aggregate_size_bytes,
                limit_bytes,
                ..
            } if aggregate_size_bytes == first_size + second_size
                && limit_bytes == per_file_limit
        ));
        cleanup_temp_root(&root);
    }

    #[test]
    fn single_input_path_retains_direct_loader_behavior() -> Result<(), ExecutorError> {
        let root = temp_root("single-input-compatible");
        let input = root.join("single.csv");
        fs::write(&input, "name,value\nonly,1\n").expect("single CSV fixture should write");
        let input_path = input.to_string_lossy().to_string();
        let input_files = vec![input_path.clone()];
        let pipeline = csv_input_pipeline(input_files.clone());
        let policy = FileLoadPolicy::for_input_files(&input_files);
        let config = DataLoadConfig::from_io_config(&pipeline.io)?;

        let runtime_frame = load_input_data_with_policy(&pipeline, &policy)?;
        let direct_frame = load_data_from_file_with_policy(&input_path, &config, &policy)?;

        assert_eq!(runtime_frame, direct_frame);
        cleanup_temp_root(&root);
        Ok(())
    }

    #[test]
    fn aggregate_row_count_overflow_returns_typed_error() {
        let path = Path::new("overflow.csv");
        let error = checked_aggregate_row_count(usize::MAX, 1, path)
            .expect_err("row-count overflow must fail closed");

        assert!(matches!(
            error,
            ExecutorError::AggregateInputRowLimitExceeded {
                ref path,
                limit_rows,
                ..
            } if path == Path::new("overflow.csv")
                && limit_rows == u128::try_from(usize::MAX).unwrap_or(u128::MAX)
        ));
    }

    #[test]
    fn missing_second_input_file_still_fails_before_partial_loading() {
        let root = temp_root("multi-input-missing");
        let first = root.join("first.csv");
        let missing = root.join("missing.csv");
        fs::write(&first, "name\nfirst\n").expect("first CSV fixture should write");
        let input_files = vec![
            first.to_string_lossy().to_string(),
            missing.to_string_lossy().to_string(),
        ];
        let pipeline = csv_input_pipeline(input_files.clone());
        let policy = FileLoadPolicy::new(vec![root.clone()], DEFAULT_WHOLE_FILE_READ_LIMIT_BYTES);

        let error = load_input_data_with_policy(&pipeline, &policy)
            .expect_err("missing second input must fail before any partial result returns");

        assert!(
            matches!(error, ExecutorError::IoError(ref reason) if reason.contains("missing.csv"))
        );
        cleanup_temp_root(&root);
    }

    #[test]
    fn empty_input_file_list_still_fails_configuration_validation() {
        let pipeline = csv_input_pipeline(Vec::new());
        let policy = FileLoadPolicy::new(
            vec![PathBuf::from(".")],
            DEFAULT_WHOLE_FILE_READ_LIMIT_BYTES,
        );

        let error = load_input_data_with_policy(&pipeline, &policy)
            .expect_err("empty input list must fail before I/O");

        assert!(
            matches!(error, ExecutorError::Configuration(ref reason) if reason == "No input files specified")
        );
    }

    fn csv_input_pipeline(input_files: Vec<String>) -> crate::schema::Pipeline {
        let mut pipeline = crate::schema::Pipeline::new();
        pipeline.io.input_files = input_files;
        pipeline.io.input_format = seaglass_types::parsed::ParsedFileFormat::Csv;
        pipeline.io.has_header = true;
        pipeline
    }

    #[test]
    fn csv_source_path_policy_rejects_before_parser_open() {
        assert_source_path_policy_precedes_loading(DataFormat::Csv, "csv");
    }

    #[test]
    fn parquet_source_path_policy_rejects_before_parser_open() {
        assert_source_path_policy_precedes_loading(DataFormat::Parquet, "parquet");
    }

    #[test]
    fn json_source_path_policy_rejects_before_parser_open() {
        assert_source_path_policy_precedes_loading(DataFormat::Json, "json");
    }

    #[test]
    fn xml_source_path_policy_rejects_before_parser_open() {
        assert_source_path_policy_precedes_loading(DataFormat::Xml, "xml");
    }

    fn assert_source_path_policy_precedes_loading(format: DataFormat, extension: &str) {
        let approved_root = temp_root(extension);
        let outside_root = temp_root(&format!("outside-{extension}"));
        let outside_file = outside_root.join(format!("source.{extension}"));
        fs::write(&outside_file, b"not a valid table")
            .expect("outside source fixture should be written");
        let policy = FileLoadPolicy::new(
            vec![approved_root.clone()],
            DEFAULT_WHOLE_FILE_READ_LIMIT_BYTES,
        );
        let config = DataLoadConfig {
            format,
            has_header: true,
            excel_sheet_name: None,
        };

        let error = load_data_by_format(outside_file.to_string_lossy().as_ref(), &config, &policy)
            .expect_err("source path policy should reject before format parser opens the file");

        assert!(
            matches!(error, ExecutorError::PathNotApproved { .. }),
            "unexpected error: {error}"
        );
        cleanup_temp_root(&approved_root);
        cleanup_temp_root(&outside_root);
    }
}
