//! Data loading logic for the pipeline executor.
//!
//! This module handles reading data from various file formats (CSV, Parquet,
//! JSON, Excel). Output formatting and writing lives in `data_format`.

use super::ExecutorError;
use crate::lazy_execution::column_analyzer::{plan_source_projection, SourceProjectionRequest};
use crate::schema::IoConfig;
use chrono::{DateTime, Utc};
use polars::prelude::*;
use polars_io::mmap::MmapBytesReader;
use polars_io::prelude::{CsvEncoding, CsvParseOptions};
use seaglass_data_io::file_formats::{
    ensure_tabular_path_supported, FileFormat, TabularFileBoundary, TabularFileDirection,
    TabularFilePlatform, PRESERVES_TABULAR_DATA_IO_UNSUPPORTED_REASON,
};
use seaglass_data_io::formats::CsvDelimiter;
use std::fs::File;
use std::io::{Cursor, Read, Seek, SeekFrom};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The pipeline CSV dialect is shared by file loading, source-bounded reading,
/// and file sinks. An empty config uses the default comma; never silently
/// interpret a nonempty unsupported delimiter as comma.
pub(crate) fn pipeline_csv_delimiter(configured: &str) -> Result<u8, ExecutorError> {
    let delimiter = CsvDelimiter::from_string(if configured.is_empty() {
        crate::constants::DEFAULT_CSV_DELIMITER
    } else {
        configured
    })
    .map_err(|error| ExecutorError::UnsupportedFormat(format!("CSV delimiter: {error}")))?;
    let byte = delimiter.as_byte();
    if byte == 0 || byte == b'\n' || byte == b'\r' || byte == b'"' {
        return Err(ExecutorError::UnsupportedFormat(
            "CSV delimiter must be one nonzero byte distinct from quote and newline".to_string(),
        ));
    }
    Ok(byte)
}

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

pub(crate) fn csv_read_options_with_delimiter(has_header: bool, delimiter: u8) -> CsvReadOptions {
    let mut options = csv_read_options(has_header);
    let mut parse_options = csv_parse_options();
    parse_options.separator = delimiter;
    options.parse_options = Arc::new(parse_options);
    options
}

const BYTES_PER_KIBIBYTE: u64 = 1024;
const KIBIBYTES_PER_MEBIBYTE: u64 = 1024;
const DEFAULT_WHOLE_FILE_READ_LIMIT_MIB: u64 = 64;
/// Reads as prose in the operator message: `<missing>`/`<absent>` sentinels used to leak into
/// `expected Int64, found <absent>`.
const NO_SUCH_COLUMN_SCHEMA_VALUE: &str = "no such column";

/// Bytes read from the start of a CSV source to resolve its column names
/// before a projected load.
const CSV_PROJECTION_PROBE_BYTES: usize = 1 << 20;

/// Which source columns the eager CSV/Parquet readers load.
#[derive(Clone, Copy)]
pub(crate) enum SourceColumnSelection<'a> {
    /// Read every column.
    All,
    /// Read only the columns `pipeline` provably needs. Other formats and
    /// anything the analysis cannot model exactly read every column.
    RequiredBy {
        pipeline: &'a crate::schema::Pipeline,
        /// Timestamp for building transformation expressions during analysis.
        now_utc: DateTime<Utc>,
    },
}

impl SourceColumnSelection<'_> {
    /// Ascending indices of `source_columns` to read, or `None` for all.
    fn projection(self, source_columns: &[PlSmallStr]) -> Option<Vec<usize>> {
        let Self::RequiredBy { pipeline, now_utc } = self else {
            return None;
        };
        let projection = plan_source_projection(&SourceProjectionRequest {
            pipeline,
            source_columns,
            now_utc,
        })?;
        debug_assert!(projection.len() < source_columns.len());
        tracing::debug!(
            "Projected source load: reading {} of {} columns",
            projection.len(),
            source_columns.len()
        );
        Some(projection)
    }
}

/// Select which source columns an execution input load reads.
///
/// Only plain non-eager runs may read a subset: eager materialization hashes
/// every node input (receipts and cache keys), and type inference, memory
/// budgets, dry runs and skip-unchanged checks observe the loaded frame.
pub(crate) fn execution_source_columns<'a>(
    pipeline: &'a crate::schema::Pipeline,
    options: &super::ExecutionOptions,
) -> SourceColumnSelection<'a> {
    // Mirrors the planner's materialization choice for every sink policy.
    let eager_materialization =
        options.track_memory || options.enable_cache || !options.fully_lazy_execution;
    let observes_loaded_frame = options.enable_type_inference
        || options.enable_memory_budget
        || options.dry_run
        || options.skip_unchanged;
    if eager_materialization || observes_loaded_frame {
        return SourceColumnSelection::All;
    }
    SourceColumnSelection::RequiredBy {
        pipeline,
        now_utc: options
            .execution_timestamp
            .unwrap_or_else(|| DateTime::<Utc>::from(std::time::UNIX_EPOCH)),
    }
}

/// Supported data formats
#[derive(Debug, Clone)]
pub enum DataFormat {
    Csv,
    Parquet,
    Json,
    Excel,
    Xml,
    /// Arrow IPC (`Arrow`/`.arrow`, `.ipc`, `.feather`); native only.
    Arrow,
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
            "arrow" | "ipc" | "feather" => Some(DataFormat::Arrow),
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
            "arrow" | "ipc" | "feather" => Ok(DataFormat::Arrow),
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
            DataFormat::Arrow => "Arrow IPC",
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
            DataFormat::Arrow => None,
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
    pub csv_delimiter: u8,
    pub excel_sheet_name: Option<String>,
    pub json_row_pointer: Option<String>,
    pub json_column_paths: Option<std::collections::BTreeMap<String, String>>,
    pub xml_row_path: Option<String>,
    pub xml_column_paths: Option<std::collections::BTreeMap<String, String>>,
}

/// A structured selector is only meaningful for its own input format, and the row selector and
/// the column paths only work as a pair. Report those two mistakes separately: a selector on a
/// CSV input is not fixed by supplying its missing partner.
pub(crate) fn validate_structured_selectors(
    input_format: &str,
    json_row_pointer: bool,
    json_column_paths: bool,
    xml_row_path: bool,
    xml_column_paths: bool,
) -> Result<(), ExecutorError> {
    for (label, expected, row, columns) in [
        (
            "JSON row pointer and column paths",
            "JSON",
            json_row_pointer,
            json_column_paths,
        ),
        (
            "XML row path and column paths",
            "XML",
            xml_row_path,
            xml_column_paths,
        ),
    ] {
        if !row && !columns {
            continue;
        }
        if !input_format.eq_ignore_ascii_case(expected) {
            return Err(ExecutorError::Configuration(format!(
                "{label} apply only to a {expected} input format, but this pipeline reads {input_format}"
            )));
        }
        if !row || !columns {
            return Err(ExecutorError::Configuration(format!(
                "{label} must be supplied together"
            )));
        }
    }
    Ok(())
}

/// Validate the static shape of explicit JSON/XML selectors: pointer syntax, the
/// absolute XML row path, and the column-name maps. The pair and format rules live in
/// [`validate_structured_selectors`]; these can be checked without reading the file, so
/// `validate` reports them before a run starts.
pub(crate) fn validate_selector_syntax(io_config: &IoConfig) -> Result<(), ExecutorError> {
    if let (Some(pointer), Some(columns)) =
        (&io_config.json_row_pointer, &io_config.json_column_paths)
    {
        seaglass_data_io::records::validate_mapped_json_selectors(pointer, columns)
            .map_err(|reason| ExecutorError::Configuration(format!("JSON mapping: {reason}")))?;
    }
    if let (Some(path), Some(columns)) = (&io_config.xml_row_path, &io_config.xml_column_paths) {
        seaglass_data_io::markup::validate_mapped_xml_selectors(path, columns)
            .map_err(|reason| ExecutorError::Configuration(format!("XML mapping: {reason}")))?;
    }
    Ok(())
}

impl DataLoadConfig {
    /// Functional core: create from IoConfig.
    pub fn from_io_config(io_config: &IoConfig) -> Result<Self, ExecutorError> {
        let format = DataFormat::from_config_string(io_config.input_format.as_str())?;
        validate_structured_selectors(
            format.as_str(),
            io_config.json_row_pointer.is_some(),
            io_config.json_column_paths.is_some(),
            io_config.xml_row_path.is_some(),
            io_config.xml_column_paths.is_some(),
        )?;
        validate_selector_syntax(io_config)?;
        let csv_delimiter = if matches!(&format, DataFormat::Csv) {
            pipeline_csv_delimiter(&io_config.delimiter)?
        } else {
            b','
        };
        Ok(Self {
            format,
            has_header: io_config.has_header,
            csv_delimiter,
            excel_sheet_name: io_config.excel_sheet_name.clone(),
            json_row_pointer: io_config.json_row_pointer.clone(),
            json_column_paths: io_config.json_column_paths.clone(),
            xml_row_path: io_config.xml_row_path.clone(),
            xml_column_paths: io_config.xml_column_paths.clone(),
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

/// Public preflight: refuse an input whose canonical path escapes the approved roots.
///
/// The executor builds one policy from the whole input list, so an input may resolve into
/// another input's directory. Validate that same list once; `seaglass-cli validate` used to
/// open a symlink and report OK, while the run later withheld a redacted policy failure.
pub fn validate_input_file_paths(file_paths: &[String]) -> Result<(), String> {
    let policy = FileLoadPolicy::for_input_files(file_paths);
    for file_path in file_paths {
        if validate_input_path(file_path, &policy).is_err() {
            return Err(format!(
                "Input path '{}' is outside approved roots",
                input_file_label(Path::new(file_path))
            ));
        }
    }
    Ok(())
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
        label: input_file_label(requested),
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
    // A file with no rows carries no column types (the CSV reader infers text for every
    // column of a header-only file), so it takes the other input's types; its column set
    // must still match.
    if combined.height() == 0 && next.height() > 0 {
        *combined = adopt_column_types(combined, &next)?;
    }
    let next = if next.height() == 0 {
        adopt_column_types(&next, combined)?
    } else {
        next
    };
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

/// `empty` (a frame with no rows) with each column cast to the type of the same-named
/// column of `typed`; columns `typed` lacks keep their type for the schema check to report.
fn adopt_column_types(empty: &DataFrame, typed: &DataFrame) -> Result<DataFrame, ExecutorError> {
    debug_assert_eq!(empty.height(), 0);
    let columns = empty
        .columns()
        .iter()
        .map(|column| match typed.column(column.name().as_str()) {
            Ok(model) if model.dtype() != column.dtype() => column.cast(model.dtype()),
            _ => Ok(column.clone()),
        })
        .collect::<PolarsResult<Vec<_>>>()?;
    DataFrame::new(0, columns).map_err(ExecutorError::from)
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
                NO_SUCH_COLUMN_SCHEMA_VALUE.to_string(),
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
                NO_SUCH_COLUMN_SCHEMA_VALUE.to_string(),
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
fn load_data_by_format(
    path: &str,
    config: &DataLoadConfig,
    policy: &FileLoadPolicy,
) -> Result<DataFrame, ExecutorError> {
    load_data_by_format_with_columns(path, config, policy, SourceColumnSelection::All)
}

fn load_data_by_format_with_columns(
    path: &str,
    config: &DataLoadConfig,
    policy: &FileLoadPolicy,
    columns: SourceColumnSelection<'_>,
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
            let projection = csv_source_projection(&approved_path, config, columns);
            let file = File::open(&approved_path)
                .map_err(|e| ExecutorError::IoError(format!("Failed to open CSV file: {e}")))?;
            let frame = match projection {
                None => load_csv_from_file(file, config, None, &input_file_label(&approved_path))?,
                Some((source_columns, indices)) => {
                    let loaded = load_csv_from_file(
                        file,
                        config,
                        Some(indices),
                        &input_file_label(&approved_path),
                    )?;
                    restore_skipped_columns(loaded, &source_columns)?
                }
            };
            warn_duplicated_raw_csv_headers(
                &input_file_label(&approved_path),
                &approved_path,
                config,
            );
            warn_blank_csv_records(&approved_path);
            Ok(frame)
        }
        DataFormat::Parquet => {
            let file = File::open(&approved_path)
                .map_err(|e| ExecutorError::IoError(format!("Failed to open Parquet file: {e}")))?;
            load_parquet_from_file(file, columns)
        }
        DataFormat::Json => {
            let file = File::open(&approved_path)
                .map_err(|e| ExecutorError::IoError(format!("Failed to open JSON file: {e}")))?;
            load_json_from_file_with_mapping(
                file,
                &approved_path,
                policy,
                config.json_row_pointer.as_deref(),
                config.json_column_paths.as_ref(),
            )
        }
        DataFormat::Excel => {
            ensure_native_excel_source_path_is_supported(&approved_path)?;
            load_excel_data(approved_path.as_path(), config.excel_sheet_name.as_deref())
        }
        DataFormat::Arrow => load_arrow_from_file(&approved_path, columns),
        DataFormat::Xml => load_generated_xml_data(
            &approved_path,
            policy,
            config.xml_row_path.as_deref(),
            config.xml_column_paths.as_ref(),
        ),
    }
}

/// Public preflight: refuse a CSV header containing an empty column name.
///
/// Every sink (CSV, JSON, Parquet, Excel) rejects an empty output column name, and an empty
/// CSV header cannot be addressed by a transformation to rename or remove it. The header is
/// decoded with the same `csv-core` parser as the quoted-header repair.
pub fn validate_csv_input_header(path: &Path, delimiter: u8) -> Result<(), String> {
    let label = input_file_label(path);
    let mut file =
        std::fs::File::open(path).map_err(|error| format!("Failed to open CSV file: {error}"))?;
    let mut prefix = Vec::new();
    file.by_ref()
        .take(CSV_PROJECTION_PROBE_BYTES as u64)
        .read_to_end(&mut prefix)
        .map_err(|error| format!("Failed to read CSV file: {error}"))?;
    let Some(names) = csv_header_names(&prefix, delimiter, b'"') else {
        return Ok(());
    };
    if names.iter().any(|name| name.trim().is_empty()) {
        return Err(format!(
            "CSV input '{label}' has an empty column name; remove the extra delimiter or name the column"
        ));
    }
    Ok(())
}

/// Warn about CSV headers Polars renamed because an earlier column had the same name.
///
/// The names come from the raw header, not the loaded schema: a file that already has
/// columns `id` and `id_duplicated_0` is not a duplicate, but its loaded schema is
/// indistinguishable from one where Polars renamed a repeated `id`.
pub(crate) fn warn_duplicated_raw_csv_headers(label: &str, path: &Path, config: &DataLoadConfig) {
    debug_assert!(!label.is_empty());
    if !config.has_header {
        return;
    }
    for warning in csv_header_name_warnings(path, config.csv_delimiter) {
        tracing::warn!("{warning}");
    }
}

/// Detect a blank physical CSV record outside quoted fields.
///
/// Polars pads a blank line in a multi-column file into an all-null row. The scan carries
/// quote state across read chunks so a newline inside a quoted field is not a record.
fn csv_has_blank_record<R: std::io::Read>(mut reader: R) -> bool {
    let mut buffer = [0_u8; 8192];
    let mut in_quotes = false;
    let mut pending_quote = false;
    let mut line_has_content = false;
    loop {
        let Ok(read) = reader.read(&mut buffer) else {
            return false;
        };
        if read == 0 {
            return false;
        }
        let mut index = 0;
        while index < read {
            let byte = buffer[index];
            if pending_quote {
                pending_quote = false;
                if byte == b'"' {
                    line_has_content = true;
                    index += 1;
                    continue;
                }
                in_quotes = false;
            }
            if byte == b'"' {
                line_has_content = true;
                if in_quotes {
                    if index + 1 < read {
                        if buffer[index + 1] == b'"' {
                            index += 2;
                            continue;
                        }
                        in_quotes = false;
                        index += 1;
                        continue;
                    }
                    pending_quote = true;
                    index += 1;
                    continue;
                }
                in_quotes = true;
            } else if byte == b'\n' && !in_quotes {
                if !line_has_content {
                    return true;
                }
                line_has_content = false;
            } else if byte != b'\r' {
                line_has_content = true;
            }
            index += 1;
        }
    }
}

/// Whether a CSV has any data after its first (possibly quoted multi-line) record.
fn csv_has_data_after_header<R: std::io::Read>(mut reader: R) -> bool {
    let mut buffer = [0_u8; 8192];
    let mut in_quotes = false;
    let mut pending_quote = false;
    let mut header_ended = false;
    loop {
        let Ok(read) = reader.read(&mut buffer) else {
            return false;
        };
        if read == 0 {
            return false;
        }
        for &byte in &buffer[..read] {
            if header_ended {
                if byte != b'\n' && byte != b'\r' {
                    return true;
                }
                continue;
            }
            if pending_quote {
                pending_quote = false;
                if byte == b'"' {
                    continue;
                }
                in_quotes = false;
            }
            if byte == b'"' {
                if in_quotes {
                    pending_quote = true;
                } else {
                    in_quotes = true;
                }
            } else if byte == b'\n' && !in_quotes {
                header_ended = true;
            }
        }
    }
}

/// Warning text for a lone header-only CSV.
fn header_only_csv_warning(label: &str) -> String {
    format!(
        "CSV input '{label}' has no data rows; its columns read as text, so numeric \
         aggregations (sum, mean) and numeric comparisons fail — populate the file \
         or convert the column first"
    )
}

/// Warning text for a header-only CSV input, or `None` when it has data.
pub fn csv_header_only_warning(path: &Path) -> Option<String> {
    let metadata = std::fs::metadata(path).ok()?;
    if metadata.len() == 0 {
        return None;
    }
    let file = File::open(path).ok()?;
    if csv_has_data_after_header(file) {
        return None;
    }
    Some(header_only_csv_warning(&input_file_label(path)))
}

/// Warning text for a CSV with a blank record that Polars will load as an all-null row.
pub fn blank_csv_record_warning(path: &Path) -> Option<String> {
    let file = File::open(path).ok()?;
    csv_has_blank_record(file).then(|| {
        let label = input_file_label(path);
        format!(
            "CSV input '{label}' has a blank line; Polars loads it as a row of null values. \
             Remove blank lines or filter them"
        )
    })
}

/// Warn when a CSV has a blank record.
pub fn warn_blank_csv_records(path: &Path) {
    if let Some(warning) = blank_csv_record_warning(path) {
        tracing::warn!("{warning}");
    }
}

/// Warnings for CSV headers that name a repeated column or lookalike whitespace variants.
///
/// `seaglass-cli validate` prints these before a run, and the loader logs the same text.
pub fn csv_header_name_warnings(path: &Path, delimiter: u8) -> Vec<String> {
    let label = input_file_label(path);
    let Some(headers) = csv_raw_header_names(path, delimiter) else {
        return Vec::new();
    };
    let mut warnings = Vec::new();
    for (name, renamed) in duplicated_raw_csv_headers(&headers) {
        warnings.push(format!(
            "CSV input '{label}' repeats the column name '{name}'; the repeat loads as \
             '{renamed}', so steps and rules that name '{name}' read only the first. \
             Rename one of them in the file"
        ));
    }
    for (first, second) in whitespace_variant_csv_headers(&headers) {
        warnings.push(format!(
            "CSV input '{label}' has column names '{first}' and '{second}' that differ only \
             by surrounding whitespace; address them exactly as written"
        ));
    }
    if let Some(other) = other_csv_delimiter(&headers, delimiter) {
        warnings.push(format!(
            "CSV input '{label}' loads as one column, but its header contains '{}'; if the \
             file separates fields with it, set io.delimiter = \"{}\"",
            other.escape_default(),
            match other {
                '\t' => "tab",
                ';' => "semicolon",
                _ => "pipe",
            }
        ));
    }
    warnings
}

/// Pure: a common field separator other than `delimiter` in a single-column header,
/// the shape a semicolon- or tab-separated file takes under the default comma.
fn other_csv_delimiter(headers: &[String], delimiter: u8) -> Option<char> {
    let [header] = headers else { return None };
    [';', '\t', '|']
        .into_iter()
        .filter(|candidate| u8::try_from(*candidate).ok() != Some(delimiter))
        .find(|candidate| header.contains(*candidate))
}

/// Pure: `(first, second)` for headers whose trimmed forms are equal but raw forms differ.
fn whitespace_variant_csv_headers(headers: &[String]) -> Vec<(String, String)> {
    let mut first_by_trimmed = std::collections::BTreeMap::<&str, &str>::new();
    let mut variants = Vec::new();
    for header in headers {
        let trimmed = header.trim();
        if trimmed.is_empty() {
            continue;
        }
        match first_by_trimmed.insert(trimmed, header.as_str()) {
            Some(first) if first != header => {
                variants.push((first.to_string(), header.clone()));
            }
            _ => {}
        }
    }
    variants
}

/// The column types a load would give a headed CSV file, inferred from the same
/// leading sample of records the load reads first. `None` when the file cannot be
/// read. A later record can still widen a column during the real load, so these
/// types describe the sample, not necessarily the whole file.
pub fn csv_sampled_input_schema(path: &Path, delimiter: u8) -> Option<Schema> {
    let mut options = csv_read_options_with_delimiter(true, delimiter);
    options.n_rows = options.infer_schema_length;
    let file = std::fs::File::open(path).ok()?;
    read_csv_with_sampled_types(options, file)
        .ok()
        .map(|frame| frame.schema().as_ref().clone())
}

/// The CSV header's column names as a load names them, or `None` when the file
/// cannot be read or repeats a name (the load renames repeats).
pub fn csv_input_column_names(path: &Path, delimiter: u8) -> Option<Vec<String>> {
    let headers = csv_raw_header_names(path, delimiter)?;
    duplicated_raw_csv_headers(&headers)
        .is_empty()
        .then_some(headers)
}

fn csv_raw_header_names(path: &Path, delimiter: u8) -> Option<Vec<String>> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut prefix = Vec::new();
    file.by_ref()
        .take(CSV_PROJECTION_PROBE_BYTES as u64)
        .read_to_end(&mut prefix)
        .ok()?;
    csv_header_names(&prefix, delimiter, b'"')
}

/// Pure: `(name, renamed)` for each raw CSV header Polars repeats as
/// `name`, `name_duplicated_0`, `name_duplicated_1`, ...
fn duplicated_raw_csv_headers(headers: &[String]) -> Vec<(String, String)> {
    let mut counts = std::collections::BTreeMap::<&str, usize>::new();
    let mut duplicates = Vec::new();
    for header in headers {
        let count = counts.entry(header.as_str()).or_insert(0);
        if *count > 0 {
            duplicates.push((
                header.clone(),
                format!("{header}_duplicated_{}", *count - 1),
            ));
        }
        *count = count.saturating_add(1);
    }
    duplicates
}

/// The file name of an input path, for diagnostics that must not print private directories.
pub(crate) fn input_file_label(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

pub(crate) fn ensure_native_excel_source_path_is_supported(
    path: &Path,
) -> Result<(), ExecutorError> {
    let extension = path.extension().and_then(|extension| extension.to_str());
    if !extension.is_some_and(|extension| {
        extension.eq_ignore_ascii_case("xlsx") || extension.eq_ignore_ascii_case("xls")
    }) {
        return Err(ExecutorError::UnsupportedFormat(
            "only native .xlsx and bounded BIFF .xls Excel sources are supported; .xlsm remains unsupported".to_string(),
        ));
    }
    Ok(())
}

/// Public preflight: refuse an Excel path that cannot be a supported workbook.
///
/// Checks the same extension rule as the loader and the workbook container signature;
/// `seaglass-cli validate` uses it so a text file named `.xlsx`/`.xls` fails before a run.
pub fn validate_excel_input_file(path: &Path) -> Result<(), String> {
    ensure_native_excel_source_path_is_supported(path).map_err(|error| error.to_string())?;
    let label = input_file_label(path);
    let mut file =
        File::open(path).map_err(|error| format!("Failed to open Excel file: {error}"))?;
    let mut prefix = [0_u8; 8];
    let read = file
        .read(&mut prefix)
        .map_err(|error| format!("Failed to read Excel file: {error}"))?;
    let prefix = &prefix[..read];
    let is_xlsx = path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("xlsx"));
    let valid = if is_xlsx {
        prefix.starts_with(b"PK")
    } else {
        prefix == [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]
    };
    if valid {
        Ok(())
    } else if is_xlsx {
        Err(format!("Excel input '{label}' is not a ZIP workbook"))
    } else {
        Err(format!(
            "Excel input '{label}' lacks the BIFF compound-file signature"
        ))
    }
}

/// Public preflight: refuse a JSON path whose first content is not an array or object.
///
/// The row loaders accept a flat array or NDJSON, both of which start with `[` or `{` after
/// an optional UTF-8 BOM and whitespace. `seaglass-cli validate` uses this so CSV text named
/// `.json` fails before a run.
pub fn validate_json_input_file(path: &Path) -> Result<(), String> {
    let label = input_file_label(path);
    let mut file =
        File::open(path).map_err(|error| format!("Failed to open JSON file: {error}"))?;
    let mut prefix = [0_u8; 4096];
    let read = file
        .read(&mut prefix)
        .map_err(|error| format!("Failed to read JSON file: {error}"))?;
    let mut bytes = &prefix[..read];
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        bytes = &bytes[3..];
    }
    let first = bytes
        .iter()
        .copied()
        .find(|byte| !byte.is_ascii_whitespace());
    if matches!(first, Some(b'[' | b'{')) {
        Ok(())
    } else {
        Err(format!(
            "JSON input '{label}' must start with a JSON array or object"
        ))
    }
}

/// Public preflight: refuse an XML path whose first content is not an XML tag.
///
/// Generated and explicitly mapped XML sources are XML documents; CSV text named `.xml`
/// otherwise reached the run before being refused.
pub fn validate_xml_input_file(path: &Path) -> Result<(), String> {
    let label = input_file_label(path);
    let mut file = File::open(path).map_err(|error| format!("Failed to open XML file: {error}"))?;
    let mut prefix = [0_u8; 4096];
    let read = file
        .read(&mut prefix)
        .map_err(|error| format!("Failed to read XML file: {error}"))?;
    let mut bytes = &prefix[..read];
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        bytes = &bytes[3..];
    }
    let first = bytes
        .iter()
        .copied()
        .find(|byte| !byte.is_ascii_whitespace());
    if first == Some(b'<') {
        Ok(())
    } else {
        Err(format!(
            "XML input '{label}' must start with '<' (generated or mapped XML dataset)"
        ))
    }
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
    if io_config.input_files().is_empty() {
        return Err(ExecutorError::Configuration(
            "No input files specified".to_string(),
        ));
    }

    // Validate format and every configured input path before executor I/O.
    let declared = DataFormat::from_config_string(io_config.input_format.as_str())?;
    for input_file in io_config.input_files() {
        ensure_tabular_path_supported(input_file)
            .map_err(|error| ExecutorError::UnsupportedFormat(error.to_string()))?;
        reject_text_format_read_as_csv(&declared, input_file)?;
    }

    Ok(())
}

/// Refuse a JSON or XML document read with the default CSV format.
///
/// Both are plain text, so the CSV reader accepts them: a `.json` array loaded as one
/// column of raw JSON, and the run then failed on a missing column or published the
/// document text. Binary formats are caught by their signatures in `reject_binary_csv`.
pub(crate) fn reject_text_format_read_as_csv(
    declared: &DataFormat,
    input_file: &str,
) -> Result<(), ExecutorError> {
    if !matches!(declared, DataFormat::Csv) {
        return Ok(());
    }
    let remedy = match std::path::Path::new(input_file)
        .extension()
        .and_then(std::ffi::OsStr::to_str)
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("json" | "jsonl" | "ndjson") => {
            "a JSON document; set input_format = \"json\" (rename the file if it really holds CSV rows)"
        }
        Some("xml") => {
            "XML; set input_format = \"xml\" and configure xml_row_path and xml_column_paths \
             (rename the file if it really holds CSV rows)"
        }
        _ => return Ok(()),
    };
    Err(ExecutorError::DataLoading(format!(
        "CSV input '{input_file}' is {remedy}"
    )))
}

/// Imperative shell: load input data from pipeline configuration.
pub fn load_input_data(pipeline: &crate::schema::Pipeline) -> Result<DataFrame, ExecutorError> {
    let policy = FileLoadPolicy::for_input_files(pipeline.io.input_files());
    load_input_data_with_policy(pipeline, &policy)
}

/// Imperative shell: load input data using an explicit shell-supplied policy.
pub fn load_input_data_with_policy(
    pipeline: &crate::schema::Pipeline,
    policy: &FileLoadPolicy,
) -> Result<DataFrame, ExecutorError> {
    load_input_data_with_columns(pipeline, policy, SourceColumnSelection::All)
}

/// Imperative shell: load input data, reading only `columns` from a single
/// CSV/Parquet input. Multi-file inputs always read every column.
pub(crate) fn load_input_data_with_columns(
    pipeline: &crate::schema::Pipeline,
    policy: &FileLoadPolicy,
    columns: SourceColumnSelection<'_>,
) -> Result<DataFrame, ExecutorError> {
    validate_io_config(&pipeline.io)?;
    let config = DataLoadConfig::from_io_config(&pipeline.io)?;
    let mut input_files = pipeline.io.input_files().iter();
    let first_input = input_files
        .next()
        .ok_or_else(|| ExecutorError::Configuration("No input files specified".to_string()))?;

    if pipeline.io.input_files().len() == 1 {
        let frame = load_data_by_format_with_columns(first_input, &config, policy, columns)?;
        warn_header_only_csv_inputs(
            &config,
            &[(
                input_file_label(Path::new(first_input)),
                is_header_only(&frame),
            )],
            frame.height(),
        );
        return Ok(frame);
    }

    admit_multi_input_file_set(pipeline.io.input_files(), policy)?;
    let mut combined = load_data_from_file_with_policy(first_input, &config, policy)?;
    let mut loaded_files = vec![(
        input_file_label(Path::new(first_input)),
        is_header_only(&combined),
    )];
    for input_file in input_files {
        let next = load_data_from_file_with_policy(input_file, &config, policy)?;
        loaded_files.push((
            input_file_label(Path::new(input_file)),
            is_header_only(&next),
        ));
        append_matching_input_frame(&mut combined, next, input_file)?;
    }
    warn_header_only_csv_inputs(&config, &loaded_files, combined.height());
    Ok(combined)
}

/// A header-only CSV has no value for Polars to sample, so its columns load as text.
fn is_header_only(frame: &DataFrame) -> bool {
    frame.height() == 0 && frame.width() > 0
}

/// Warn for header-only CSV inputs only when no file in the list supplies column types.
///
/// A header-only file beside populated files adopts their types
/// (`append_matching_input_frame`), so warning for it would claim text columns that the merged
/// frame does not have. A lone header-only CSV, or a list of only header-only files, keeps text
/// columns and the dtype failures that never name the empty input.
fn warn_header_only_csv_inputs(
    config: &DataLoadConfig,
    files: &[(String, bool)],
    combined_rows: usize,
) {
    debug_assert!(files.iter().all(|(label, _)| !label.is_empty()));
    if !matches!(config.format, DataFormat::Csv) || combined_rows > 0 {
        return;
    }
    for (label, header_only) in files {
        if *header_only {
            warn_header_only_csv(label);
        }
    }
}

/// One diagnostic for a CSV whose header is all it has, shared by the in-memory loader and the
/// source-bounded streaming source.
pub(crate) fn warn_header_only_csv(label: &str) {
    debug_assert!(!label.is_empty());
    tracing::warn!("{}", header_only_csv_warning(label));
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

/// Bytes read from the start of a CSV file to check its encoding and record
/// terminator before the readers see it.
const CSV_PREFIX_SNIFF_BYTES: u64 = 1 << 16;

const CR_ONLY_CSV_MESSAGE: &str = "CSV input ends its records with a bare carriage return (CR-only line endings, as written by Excel for Mac's \"CSV (Macintosh)\"); convert them to LF or CRLF first, for example with `tr '\\r' '\\n'`";

/// Functional core: refuse CSV bytes that open with a UTF-16 or UTF-32 byte order mark.
///
/// The CSV readers decode UTF-8 only. A UTF-16 file would otherwise load as
/// NUL-padded text under a replacement-character header and report success.
pub(crate) fn reject_wide_unicode_csv(prefix: &[u8]) -> Result<(), ExecutorError> {
    let encoding = match prefix {
        [0xFF, 0xFE, 0x00, 0x00, ..] => "UTF-32 (little-endian)",
        [0x00, 0x00, 0xFE, 0xFF, ..] => "UTF-32 (big-endian)",
        [0xFF, 0xFE, ..] => "UTF-16 (little-endian)",
        [0xFE, 0xFF, ..] => "UTF-16 (big-endian)",
        _ => return Ok(()),
    };
    Err(ExecutorError::DataLoading(format!(
        "CSV input is {encoding} text, not UTF-8; convert it first, for example with `iconv -f UTF-16 -t UTF-8`"
    )))
}

/// Functional core: refuse CSV text whose first record ends in a bare carriage return.
///
/// The readers split records on LF, accepting CRLF. A CR-only file would load as
/// one long header line with no rows and report success. Quoted fields may hold
/// carriage returns, so quotes are tracked. A prefix with no record end, or one
/// that stops right after a carriage return, is accepted.
pub(crate) fn reject_cr_only_csv(prefix: &[u8]) -> Result<(), ExecutorError> {
    let mut in_quotes = false;
    for (index, byte) in prefix.iter().enumerate() {
        match byte {
            b'"' => in_quotes = !in_quotes,
            b'\n' if !in_quotes => return Ok(()),
            b'\r' if !in_quotes => {
                return match prefix.get(index.saturating_add(1)) {
                    Some(next) if *next != b'\n' => {
                        Err(ExecutorError::DataLoading(CR_ONLY_CSV_MESSAGE.to_string()))
                    }
                    _ => Ok(()),
                };
            }
            _ => {}
        }
    }
    Ok(())
}

/// Functional core: refuse CSV bytes that start with the signature of a binary file.
///
/// A Parquet file or an Excel workbook read as CSV loads its bytes as column names and
/// cells, so a pass-through run publishes garbage with exit 0; a compressed file fails
/// with Polars advice to rebuild it with a `decompress` feature. Each is usually an
/// `input_format` that does not match the file, often after `--input` swaps the file.
/// A signature counts only when the prefix is also binary (a NUL byte or invalid
/// UTF-8), so a text header such as `PAR1,PAR2` still loads.
pub(crate) fn reject_binary_csv(prefix: &[u8]) -> Result<(), ExecutorError> {
    let known_remedy = match prefix {
        [b'P', b'A', b'R', b'1', ..] => Some("a Parquet file; set input_format = \"parquet\""),
        [b'P', b'K', 0x03, 0x04, ..] => Some(
            "a ZIP container such as an .xlsx workbook; set input_format = \"excel\" for a \
             workbook, or unzip the file",
        ),
        [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1, ..] => {
            Some("an .xls workbook; set input_format = \"excel\"")
        }
        [b'A', b'R', b'R', b'O', b'W', b'1', ..] => {
            Some("an Arrow IPC file; set input_format = \"arrow\"")
        }
        [0x1F, 0x8B, ..] => Some("gzip-compressed; decompress it first, for example with `gunzip`"),
        [0x28, 0xB5, 0x2F, 0xFD, ..] => Some("zstd-compressed; decompress it first with `unzstd`"),
        [b'B', b'Z', b'h', b'1'..=b'9', ..] => {
            Some("bzip2-compressed; decompress it first with `bunzip2`")
        }
        [0xFD, b'7', b'z', b'X', b'Z', 0x00, ..] => {
            Some("xz-compressed; decompress it first with `unxz`")
        }
        _ => None,
    };
    // A prefix cut inside a multi-byte character is incomplete text, not binary.
    let binary = prefix.contains(&0)
        || std::str::from_utf8(prefix).is_err_and(|error| error.error_len().is_some());
    if !binary {
        return Ok(());
    }
    // The signature list names a remedy; any other binary file is still refused, because a
    // NUL byte or invalid UTF-8 is never CSV text. A PNG named `.csv` used to load as rows of
    // replacement characters and publish garbage with exit 0.
    let remedy = known_remedy.unwrap_or(
        "binary data: it holds a NUL byte or an invalid utf-8 sequence; if the file is text in \
         a legacy encoding, re-encode it with `iconv -f WINDOWS-1252 -t UTF-8`, otherwise check \
         that it is the tabular data you meant",
    );
    Err(ExecutorError::DataLoading(format!(
        "CSV input is not CSV text: it is {remedy}"
    )))
}

/// Functional core: refuse CSV prefixes the readers would misread.
pub(crate) fn reject_unsupported_csv_prefix(prefix: &[u8]) -> Result<(), ExecutorError> {
    // A UTF-16/32 BOM is binary too; name the encoding before the generic binary refusal.
    reject_wide_unicode_csv(prefix)?;
    reject_binary_csv(prefix)?;
    reject_cr_only_csv(prefix)
}

/// Refuse a CSV prefix, naming the input when the caller knows it.
///
/// A multi-file `input_files` list reports one format for every file, so the refusal has
/// to say which file was not CSV text.
pub(crate) fn reject_unsupported_csv_prefix_in(
    prefix: &[u8],
    label: &str,
) -> Result<(), ExecutorError> {
    reject_unsupported_csv_prefix(prefix).map_err(|error| name_csv_input(error, label))
}

/// `CSV input is ...` becomes `CSV input 'b.parquet' is ...`.
pub(crate) fn name_csv_input(error: ExecutorError, label: &str) -> ExecutorError {
    match error {
        ExecutorError::DataLoading(message) => {
            ExecutorError::DataLoading(match message.strip_prefix("CSV input") {
                Some(rest) => format!("CSV input '{label}'{rest}"),
                None => message,
            })
        }
        other => other,
    }
}

/// Imperative shell: refuse a CSV file the readers would misread, then rewind it.
pub(crate) fn ensure_supported_csv_file(file: &mut File, label: &str) -> Result<(), ExecutorError> {
    let mut prefix = Vec::new();
    file.by_ref()
        .take(CSV_PREFIX_SNIFF_BYTES)
        .read_to_end(&mut prefix)
        .and_then(|_| file.seek(SeekFrom::Start(0)))
        .map_err(|error| ExecutorError::IoError(format!("Failed to read CSV file: {error}")))?;
    reject_unsupported_csv_prefix_in(&prefix, label)
}

/// Public preflight: refuse a CSV file the readers would misread without loading rows.
///
/// Runs the same prefix checks as the CSV readers (`reject_unsupported_csv_prefix`) and
/// names the file the way a load failure does. Used by `seaglass-cli validate`, which
/// otherwise said `[OK]` for a Parquet or ZIP file declared as CSV.
pub fn validate_csv_input_file(path: &std::path::Path) -> Result<(), String> {
    let mut file =
        std::fs::File::open(path).map_err(|error| format!("Failed to open CSV file: {error}"))?;
    let label = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("<input>");
    let mut prefix = Vec::new();
    file.by_ref()
        .take(CSV_PREFIX_SNIFF_BYTES)
        .read_to_end(&mut prefix)
        .and_then(|_| file.seek(SeekFrom::Start(0)))
        .map_err(|error| format!("Failed to read CSV file: {error}"))?;
    reject_unsupported_csv_prefix_in(&prefix, label).map_err(|error| error.to_string())?;
    let content = if prefix.starts_with(&[0xEF, 0xBB, 0xBF]) {
        &prefix[3..]
    } else {
        &prefix[..]
    };
    if !content.iter().any(|byte| !byte.is_ascii_whitespace()) {
        return Err(format!("Input file is empty: '{label}'"));
    }
    Ok(())
}

/// Start of the Polars error for a value that contradicts a column type
/// inferred from sampled records; the error has no structured variant.
const CSV_TYPE_CONFLICT_PREFIX: &str = "could not parse `";

/// Functional core: whether `error` reports a value contradicting a column type
/// inferred from sampled records.
pub(crate) fn is_csv_type_conflict(error: &PolarsError) -> bool {
    error.to_string().starts_with(CSV_TYPE_CONFLICT_PREFIX)
}

/// Functional core: whether `value` is a number written with leading zeros,
/// such as `01234`, `-007`, or `00.5`.
pub(crate) fn is_zero_padded_number(value: &str) -> bool {
    let unsigned = value.strip_prefix(['+', '-']).unwrap_or(value);
    let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    whole.len() > 1
        && whole.starts_with('0')
        && whole.bytes().all(|byte| byte.is_ascii_digit())
        && fraction.bytes().all(|byte| byte.is_ascii_digit())
}

/// Imperative shell: read zero-padded identifiers as text.
///
/// Type inference turns `01234` into the integer 1234, so a ZIP code, account
/// number, or phone number loses its leading zeros on the way through. A column
/// whose sampled records hold a zero-padded number is read as text instead.
pub(crate) fn keep_zero_padded_columns_as_text<R: MmapBytesReader>(
    mut options: CsvReadOptions,
    source: &mut R,
) -> CsvReadOptions {
    let Some(sampled_records) = options.infer_schema_length else {
        return options;
    };
    let mut probe = options.clone();
    probe.infer_schema_length = Some(0);
    probe.n_rows = Some(sampled_records);
    let Some(sample) = probe
        .into_reader_with_file_handle(source)
        .finish()
        .inspect_err(|error| tracing::debug!("CSV text-column probe could not read: {error}"))
        .ok()
    else {
        return options;
    };
    let text_columns: Schema = sample
        .columns()
        .iter()
        .filter(|column| {
            column
                .str()
                .is_ok_and(|text| text.iter().flatten().any(is_zero_padded_number))
        })
        .map(|column| Field::new(column.name().clone(), DataType::String))
        .collect();
    if !text_columns.is_empty() {
        options.schema_overwrite = Some(Arc::new(text_columns));
    }
    options
}

/// Imperative shell: read a CSV whose column types come from its first records.
///
/// Zero-padded identifiers stay text. A later value can contradict the sampled
/// type, such as `?` in a numeric column or a fraction in an integer column; the
/// sample then does not describe the input, so read it again inferring every
/// column from all records: the column widens to float or text instead of
/// failing the load. Inputs that match their sample are read once. Blank lines
/// after the last record are not records (see [`trailing_blank_lines`]).
pub(crate) fn read_csv_with_sampled_types<R: MmapBytesReader>(
    options: CsvReadOptions,
    mut source: R,
) -> PolarsResult<DataFrame> {
    let trailing_blanks = if options.n_rows.is_none() {
        trailing_blank_lines(&mut source)?
    } else {
        0
    };
    let options = keep_zero_padded_columns_as_text(options, &mut source);
    let sampled = options
        .clone()
        .into_reader_with_file_handle(&mut source)
        .finish();
    let read = match sampled {
        Err(error) if options.infer_schema_length.is_some() && is_csv_type_conflict(&error) => {
            tracing::info!(
                "A CSV value after the sampled records contradicted a sampled column type; \
                 inferring column types from every record"
            );
            source.rewind()?;
            let mut whole_input = options.clone();
            whole_input.infer_schema_length = None;
            whole_input
                .into_reader_with_file_handle(&mut source)
                .finish()
        }
        other => other,
    };
    let frame = read
        .map_err(|error| explain_overlong_csv_record(error, &mut source, &options))
        .map_err(|error| explain_unclosed_csv_quote(error, &mut source, &options))?;
    let mut frame = drop_trailing_null_rows(frame, trailing_blanks);
    repair_quoted_csv_headers(&mut frame, &mut source, &options)?;
    Ok(frame)
}

/// Polars' header inference strips the quotes around a quoted CSV header but leaves CSV's
/// doubled-quote escape in the name. Re-read the header with the `csv` parser and rename
/// columns whose names differ, keeping the data values and projected column order.
fn repair_quoted_csv_headers<R: MmapBytesReader>(
    frame: &mut DataFrame,
    source: &mut R,
    options: &CsvReadOptions,
) -> PolarsResult<()> {
    if !options.has_header || options.column_names_overwrite.is_some() {
        return Ok(());
    }
    let Some(quote) = options.parse_options.quote_char else {
        return Ok(());
    };
    source.rewind()?;
    let mut prefix = Vec::new();
    source
        .by_ref()
        .take(CSV_PROJECTION_PROBE_BYTES as u64)
        .read_to_end(&mut prefix)?;
    let Some(mut names) = csv_header_names(&prefix, options.parse_options.separator, quote) else {
        return Ok(());
    };
    if let Some(projection) = options.projection.as_deref() {
        let mut selected = Vec::with_capacity(projection.len());
        for &index in projection {
            let Some(name) = names.get(index) else {
                return Ok(());
            };
            selected.push(name.clone());
        }
        names = selected;
    }
    rename_csv_headers(frame, &names)
}

/// Pure: decode a CSV header record from bounded bytes into column names.
///
/// Returns `None` when the prefix does not contain one complete record, has no
/// fields, or has invalid field offsets. `csv-core` strips a UTF-8 BOM and
/// decodes CSV's doubled-quote escape, which Polars' header inference leaves in
/// quoted names.
pub(crate) fn csv_header_names(prefix: &[u8], delimiter: u8, quote: u8) -> Option<Vec<String>> {
    debug_assert!(!prefix.is_empty());
    let mut reader = csv_core::ReaderBuilder::new()
        .delimiter(delimiter)
        .quote(quote)
        .build();
    let mut field_data = vec![0_u8; prefix.len().saturating_add(1)];
    let mut field_ends = vec![0_usize; 1024];
    let (result, _, written, end_count) =
        reader.read_record(prefix, &mut field_data, &mut field_ends);
    if result != csv_core::ReadRecordResult::Record || end_count == 0 {
        return None;
    }
    let mut names = Vec::with_capacity(end_count);
    let mut start = 0;
    for &end in &field_ends[..end_count] {
        if end < start || end > written {
            return None;
        }
        names.push(String::from_utf8_lossy(&field_data[start..end]).into_owned());
        start = end;
    }
    Some(names)
}

/// Rename `frame` columns to `names` when the target list is a unique permutation
/// candidate; duplicate targets or conflicts with an existing unrelated name leave
/// the frame untouched.
pub(crate) fn rename_csv_headers(frame: &mut DataFrame, names: &[String]) -> PolarsResult<()> {
    if names.len() != frame.width() {
        return Ok(());
    }
    debug_assert_eq!(names.len(), frame.width());
    // Polars de-duplicates repeated headers as `name_duplicated_0`; do the same after
    // decoding quoted names, where the repeat only becomes visible post-unescape.
    let mut targets = Vec::with_capacity(names.len());
    let mut counts = std::collections::BTreeMap::<&str, usize>::new();
    for name in names {
        let count = counts.entry(name.as_str()).or_insert(0);
        if *count == 0 {
            targets.push(name.clone());
        } else {
            targets.push(format!("{name}_duplicated_{}", *count - 1));
        }
        *count = count.saturating_add(1);
    }
    let mut unique = std::collections::BTreeSet::new();
    if !targets.iter().all(|name| unique.insert(name.as_str())) {
        return Ok(());
    }
    let current: Vec<String> = frame
        .get_column_names()
        .iter()
        .map(|name| name.to_string())
        .collect();
    debug_assert_eq!(current.len(), frame.width());
    for (index, target) in targets.iter().enumerate() {
        if current[index] == *target {
            continue;
        }
        if current
            .iter()
            .enumerate()
            .any(|(other, name)| other != index && name == target)
        {
            return Ok(());
        }
        debug_assert_ne!(current[index], *target);
        frame.rename(current[index].as_str(), PlSmallStr::from_str(target))?;
    }
    debug_assert_eq!(frame.width(), current.len());
    Ok(())
}

/// Blank lines after the last record of a CSV source, counted from its end and
/// leaving the source rewound. Polars reads each such line as a row of nulls, while
/// the source-bounded streaming reader (csv-core) skips them, so an editor's extra
/// final newline added empty rows to in-memory output only.
fn trailing_blank_lines<R: Read + Seek>(source: &mut R) -> std::io::Result<usize> {
    let mut buffer = [0_u8; 4096];
    let mut position = source.seek(SeekFrom::End(0))?;
    let mut newlines: usize = 0;
    'scan: while position > 0 {
        let start = position.saturating_sub(buffer.len() as u64);
        let length = usize::try_from(position - start).unwrap_or(buffer.len());
        source.seek(SeekFrom::Start(start))?;
        source.read_exact(&mut buffer[..length])?;
        for &byte in buffer[..length].iter().rev() {
            match byte {
                b'\n' => newlines = newlines.saturating_add(1),
                b'\r' => {}
                _ => break 'scan,
            }
        }
        position = start;
    }
    source.rewind()?;
    // The first line feed ends the last record.
    Ok(newlines.saturating_sub(1))
}

/// Pure: drop the last `rows` rows when every value in them is null, the shape
/// Polars gives trailing blank lines; any other tail is kept.
fn drop_trailing_null_rows(frame: DataFrame, rows: usize) -> DataFrame {
    let height = frame.height();
    if rows == 0 || rows > height || frame.width() == 0 {
        return frame;
    }
    let kept = height - rows;
    let tail = frame.slice(i64::try_from(kept).unwrap_or(i64::MAX), rows);
    let all_null = tail
        .columns()
        .iter()
        .all(|column| column.null_count() == rows);
    if all_null {
        frame.slice(0, kept)
    } else {
        frame
    }
}

/// Text Polars uses when a CSV record has more fields than the header.
const CSV_OVERLONG_RECORD_MARKER: &str = "found more fields than defined in 'Schema'";

/// Whether a CSV read failed because a record has more fields than the header.
pub(crate) fn is_overlong_csv_record(error: &PolarsError) -> bool {
    error.to_string().contains(CSV_OVERLONG_RECORD_MARKER)
}

/// Replace Polars' ragged-record error, which names no record and advises a reader option
/// (`truncate_ragged_lines`) Seaglass does not expose, with the line of the first record
/// that has more fields than the header.
fn explain_overlong_csv_record<R: MmapBytesReader>(
    error: PolarsError,
    source: &mut R,
    options: &CsvReadOptions,
) -> PolarsError {
    if !is_overlong_csv_record(&error) {
        return error;
    }
    let parse = &options.parse_options;
    let record = source.rewind().ok().and_then(|()| {
        first_overlong_csv_record(&mut *source, parse.separator, parse.quote_char)
            .inspect_err(|scan| tracing::debug!("CSV record scan failed: {scan}"))
            .ok()
            .flatten()
    });
    polars_err!(ComputeError: "{}", overlong_csv_record_text(record.as_ref(), parse.separator, options.has_header))
}

/// Replace a read failure caused by a quoted field that never closes (Polars reports it as
/// an unparseable value at a byte offset) with the line where the quote opens.
fn explain_unclosed_csv_quote<R: MmapBytesReader>(
    error: PolarsError,
    source: &mut R,
    options: &CsvReadOptions,
) -> PolarsError {
    let Some(quote) = options.parse_options.quote_char else {
        return error;
    };
    let opened = source.rewind().ok().and_then(|()| {
        unclosed_csv_quote_line(&mut *source, quote)
            .inspect_err(|scan| tracing::debug!("CSV quote scan failed: {scan}"))
            .ok()
            .flatten()
    });
    match opened {
        Some(line) => polars_err!(ComputeError: "{}", unclosed_csv_quote_text(line, quote)),
        None => error,
    }
}

/// Pure: the diagnostic for a quoted field that is still open at the end of the file.
pub(crate) fn unclosed_csv_quote_text(line: u64, quote: u8) -> String {
    let quote = char::from(quote);
    format!(
        "line {line} opens a quoted field ({quote}) that is never closed; close it, or write a \
         literal {quote} inside a quoted field as {quote}{quote}"
    )
}

/// The 1-based line where the quote still open at the end of `source` was opened, if any.
/// A doubled quote toggles twice, so an escaped quote leaves the state unchanged.
pub(crate) fn unclosed_csv_quote_line(
    mut source: impl Read,
    quote: u8,
) -> std::io::Result<Option<u64>> {
    let mut buffer = [0_u8; 8192];
    let mut line: u64 = 1;
    let mut opened_on: Option<u64> = None;
    loop {
        let read = source.read(&mut buffer)?;
        if read == 0 {
            return Ok(opened_on);
        }
        for &byte in &buffer[..read] {
            if byte == quote {
                opened_on = match opened_on {
                    Some(_) => None,
                    None => Some(line),
                };
            } else if byte == b'\n' {
                line = line.saturating_add(1);
            }
        }
    }
}

/// A CSV record with more fields than the first record.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct OverlongCsvRecord {
    /// 1-based line on which the record starts.
    pub(crate) line: u64,
    pub(crate) fields: usize,
    pub(crate) first_record_fields: usize,
}

/// Pure: the diagnostic for a record with more fields than the header (or, without a
/// header, the first record).
pub(crate) fn overlong_csv_record_text(
    record: Option<&OverlongCsvRecord>,
    delimiter: u8,
    has_header: bool,
) -> String {
    let first = if has_header {
        "the header"
    } else {
        "the first record"
    };
    let location = record.map_or_else(
        || format!("a record has more fields than {first}"),
        |record| {
            format!(
                "line {} has {} fields but {first} has {}",
                record.line, record.fields, record.first_record_fields
            )
        },
    );
    format!(
        "{location}; quote values that contain the delimiter '{}', or set io.delimiter to \
         the file's separator",
        char::from(delimiter).escape_default()
    )
}

/// Scan CSV bytes for the first record with more fields than the first record. Fields are
/// split on `delimiter` outside `quote` characters (a doubled quote toggles twice, so an
/// escaped quote stays inside its field), records end at a line feed outside quotes, and
/// lines are counted by line feeds, quoted ones included.
pub(crate) fn first_overlong_csv_record(
    mut source: impl Read,
    delimiter: u8,
    quote: Option<u8>,
) -> std::io::Result<Option<OverlongCsvRecord>> {
    let mut buffer = [0_u8; 8192];
    let mut line: u64 = 1;
    let mut record_line: u64 = 1;
    let mut in_quotes = false;
    let mut record_started = false;
    let mut fields: usize = 1;
    let mut first_record_fields: Option<usize> = None;
    let mut end_record = |fields: usize, record_line: u64| match first_record_fields {
        None => {
            first_record_fields = Some(fields);
            None
        }
        Some(first) if fields > first => Some(OverlongCsvRecord {
            line: record_line,
            fields,
            first_record_fields: first,
        }),
        Some(_) => None,
    };
    loop {
        let read = source.read(&mut buffer)?;
        if read == 0 {
            return Ok(if record_started {
                end_record(fields, record_line)
            } else {
                None
            });
        }
        for &byte in &buffer[..read] {
            if byte == b'\n' && !in_quotes {
                if record_started {
                    if let Some(found) = end_record(fields, record_line) {
                        return Ok(Some(found));
                    }
                }
                record_started = false;
                fields = 1;
                line += 1;
                continue;
            }
            if byte == b'\r' && !in_quotes {
                continue;
            }
            if !record_started {
                record_started = true;
                record_line = line;
            }
            if byte == b'\n' {
                line += 1;
            } else if Some(byte) == quote {
                in_quotes = !in_quotes;
            } else if byte == delimiter && !in_quotes {
                fields += 1;
            }
        }
    }
}

/// Imperative shell: load CSV data from file, optionally reading only the
/// projected column indices.
fn load_csv_from_file(
    mut file: File,
    config: &DataLoadConfig,
    projection: Option<Vec<usize>>,
    label: &str,
) -> Result<DataFrame, ExecutorError> {
    ensure_supported_csv_file(&mut file, label)?;
    let options = csv_read_options_with_delimiter(config.has_header, config.csv_delimiter)
        .with_projection(projection.map(Arc::new));
    read_csv_with_sampled_types(options, file)
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to read CSV: {e}")))
}

/// Imperative shell: resolve CSV column names and plan a projected read, returning the
/// source column names with the indices to read.
///
/// Any probe failure reads every column, so the full read reports the error. Projected
/// loads stay eager: a Polars lazy scan would need `new_streaming`.
fn csv_source_projection(
    path: &Path,
    config: &DataLoadConfig,
    columns: SourceColumnSelection<'_>,
) -> Option<(Vec<PlSmallStr>, Vec<usize>)> {
    if matches!(columns, SourceColumnSelection::All) {
        return None;
    }
    let source_columns = csv_source_column_names(path, config)?;
    let indices = columns.projection(&source_columns)?;
    Some((source_columns, indices))
}

/// Widen a projected load back to every source column, in source order.
///
/// A column the projection skipped returns as an all-null `Null` placeholder (a scalar
/// column, so it allocates no rows). `plan_source_projection` skips only columns that
/// no step reads and that are gone before every observation point, so placeholder
/// values never reach an output, while the steps that drop, rename, or reorder those
/// columns see the same names as after a full load and behave the same way.
fn restore_skipped_columns(
    loaded: DataFrame,
    source_columns: &[PlSmallStr],
) -> Result<DataFrame, ExecutorError> {
    debug_assert!(loaded.width() < source_columns.len());
    let height = loaded.height();
    let columns: Vec<Column> = source_columns
        .iter()
        .map(|name| {
            loaded
                .column(name)
                .cloned()
                .unwrap_or_else(|_| Column::full_null(name.clone(), height, &DataType::Null))
        })
        .collect();
    DataFrame::new(height, columns).map_err(|error| {
        ExecutorError::DataLoading(format!("Failed to restore skipped source columns: {error}"))
    })
}

/// Column names of a CSV source exactly as the full reader would name them.
///
/// Parses a bounded prefix with the full reader's options. Names come from the
/// header and schema inference over the first `infer_schema_length` records,
/// so a cut prefix is exact once it holds more records than that window.
fn csv_source_column_names(path: &Path, config: &DataLoadConfig) -> Option<Vec<PlSmallStr>> {
    let options = csv_read_options_with_delimiter(config.has_header, config.csv_delimiter);
    let inference_records = options.infer_schema_length?;
    let probe_limit = u64::try_from(CSV_PROJECTION_PROBE_BYTES).ok()?;
    let mut prefix = Vec::new();
    File::open(path)
        .and_then(|file| {
            file.take(probe_limit.saturating_add(1))
                .read_to_end(&mut prefix)
        })
        .inspect_err(|error| tracing::debug!("CSV projection probe could not read: {error}"))
        .ok()?;
    let truncated = prefix.len() > CSV_PROJECTION_PROBE_BYTES;
    let probe = options
        .into_reader_with_file_handle(Cursor::new(prefix))
        .finish()
        .inspect_err(|error| tracing::debug!("CSV projection probe could not parse: {error}"))
        .ok()?;
    if truncated && probe.height() <= inference_records {
        return None;
    }
    Some(probe.get_column_names_owned())
}

/// Imperative shell: load Parquet data from file, reading only the columns
/// `columns` requires when the footer schema allows an exact plan.
fn load_parquet_from_file(
    file: File,
    columns: SourceColumnSelection<'_>,
) -> Result<DataFrame, ExecutorError> {
    let read_error =
        |e: PolarsError| ExecutorError::DataLoading(format!("Failed to read Parquet: {e}"));
    let mut reader = ParquetReader::new(file);
    let mut projected_source = None;
    if !matches!(columns, SourceColumnSelection::All) {
        // `finish` reads the same footer schema first, so errors are unchanged.
        let schema = reader.schema().map_err(read_error)?;
        let source_columns: Vec<PlSmallStr> = schema.iter_names().cloned().collect();
        if let Some(indices) = columns.projection(&source_columns) {
            reader = reader.with_projection(Some(indices));
            projected_source = Some(source_columns);
        }
    }
    let loaded = reader.finish().map_err(read_error)?;
    match projected_source {
        Some(source_columns) => restore_skipped_columns(loaded, &source_columns),
        None => Ok(loaded),
    }
}

/// Load an Arrow IPC file natively; the web build has no IPC codec support.
#[cfg(not(target_arch = "wasm32"))]
fn load_arrow_from_file(
    path: &Path,
    columns: SourceColumnSelection<'_>,
) -> Result<DataFrame, ExecutorError> {
    debug_assert!(!path.as_os_str().is_empty());
    let file = File::open(path)
        .map_err(|e| ExecutorError::IoError(format!("Failed to open Arrow IPC file: {e}")))?;
    let read_error =
        |e: PolarsError| ExecutorError::DataLoading(format!("Failed to read Arrow IPC: {e}"));
    let mut reader = IpcReader::new(file);
    let mut projected_source = None;
    if !matches!(columns, SourceColumnSelection::All) {
        let schema = reader.schema().map_err(read_error)?;
        let source_columns: Vec<PlSmallStr> = schema.iter_names().cloned().collect();
        if let Some(indices) = columns.projection(&source_columns) {
            reader = reader.with_projection(Some(indices));
            projected_source = Some(source_columns);
        }
    }
    let loaded = reader.finish().map_err(read_error)?;
    match projected_source {
        Some(source_columns) => restore_skipped_columns(loaded, &source_columns),
        None => Ok(loaded),
    }
}

/// The web build refuses Arrow IPC before any read.
#[cfg(target_arch = "wasm32")]
fn load_arrow_from_file(
    _path: &Path,
    _columns: SourceColumnSelection<'_>,
) -> Result<DataFrame, ExecutorError> {
    Err(ExecutorError::UnsupportedFormat(
        "Arrow IPC files are not read in the web build; use parquet or csv".to_string(),
    ))
}

/// Load bounded JSON bytes from a file, applying paired explicit nested
/// selectors when present; otherwise preserve flat JSON/NDJSON semantics.
pub(crate) fn load_json_from_file_with_mapping(
    file: File,
    path: &Path,
    policy: &FileLoadPolicy,
    row_pointer: Option<&str>,
    column_paths: Option<&std::collections::BTreeMap<String, String>>,
) -> Result<DataFrame, ExecutorError> {
    let buf = read_bounded_source_bytes(file, path, policy)?;
    match (row_pointer, column_paths) {
        (Some(row_pointer), Some(column_paths)) => {
            seaglass_data_io::records::read_mapped_json_to_dataframe(
                &buf,
                row_pointer,
                column_paths,
            )
            .map_err(|error| {
                ExecutorError::DataLoading(format!("Failed to read mapped JSON: {error}"))
            })
        }
        (None, None) => load_json_from_bytes_autodetect(&buf),
        _ => Err(ExecutorError::Configuration(
            "JSON row/column selectors must be paired".to_string(),
        )),
    }
}

/// Functional core: load CSV data from bytes (in-memory, no file I/O).
pub fn load_csv_from_bytes(data: &[u8], has_header: bool) -> Result<DataFrame, ExecutorError> {
    reject_unsupported_csv_prefix(data)?;
    read_csv_with_sampled_types(csv_read_options(has_header), Cursor::new(data))
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to read CSV from bytes: {e}")))
}

/// Functional core: load JSON data from bytes (in-memory, no file I/O).
///
/// Auto-detects format: JSON array (`[{...}]`) vs NDJSON (`{...}\n{...}`).
pub fn load_json_from_bytes(data: &[u8]) -> Result<DataFrame, ExecutorError> {
    load_json_from_bytes_autodetect(data)
}

/// Functional core: load a flat JSON array or NDJSON document from bytes.
///
/// Column types come from every row, so a key, a fraction, or a value that first
/// appears after the first records is kept instead of dropped or truncated.
fn load_json_from_bytes_autodetect(data: &[u8]) -> Result<DataFrame, ExecutorError> {
    seaglass_data_io::records::read_json_to_dataframe(data).map_err(|error| {
        ExecutorError::DataLoading(format!("Failed to read JSON from bytes: {error}"))
    })
}

/// Bounded native whole-file read, including protection from growth after stat.
fn read_bounded_source_bytes(
    file: File,
    path: &Path,
    policy: &FileLoadPolicy,
) -> Result<Vec<u8>, ExecutorError> {
    use std::io::Read;
    enforce_whole_file_read_limit(path, policy)?;
    let mut buf = Vec::new();
    file.take(policy.max_whole_file_read_bytes.saturating_add(1))
        .read_to_end(&mut buf)
        .map_err(|error| {
            ExecutorError::IoError(format!("Failed to read '{}': {error}", path.display()))
        })?;
    if buf.len() as u64 > policy.max_whole_file_read_bytes {
        return Err(ExecutorError::WholeFileReadLimitExceeded {
            path: path.to_path_buf(),
            size_bytes: buf.len() as u64,
            limit_bytes: policy.max_whole_file_read_bytes,
        });
    }
    Ok(buf)
}

/// Load bounded generated XML or explicitly mapped external XML.
pub(super) fn load_generated_xml_data(
    file_path: &Path,
    policy: &FileLoadPolicy,
    row_path: Option<&str>,
    column_paths: Option<&std::collections::BTreeMap<String, String>>,
) -> Result<DataFrame, ExecutorError> {
    let file = File::open(file_path)
        .map_err(|e| ExecutorError::IoError(format!("Failed to open XML file: {e}")))?;
    let xml = String::from_utf8(read_bounded_source_bytes(file, file_path, policy)?)
        .map_err(|e| ExecutorError::DataLoading(format!("XML source is not UTF-8: {e}")))?;
    match (row_path, column_paths) {
        (Some(row_path), Some(columns)) => {
            seaglass_data_io::markup::read_mapped_xml_to_dataframe(&xml, row_path, columns)
                .map_err(generated_xml_error)
        }
        (None, None) => load_generated_xml_from_str(&xml),
        _ => Err(ExecutorError::Configuration(
            "XML row/column selectors must be paired".to_string(),
        )),
    }
}

/// Functional core: load the bounded XML shape emitted by Seaglass XML sinks.
fn load_generated_xml_from_str(xml: &str) -> Result<DataFrame, ExecutorError> {
    seaglass_data_io::markup::read_generated_xml_to_dataframe(xml).map_err(generated_xml_error)
}

fn generated_xml_error(error: seaglass_data_io::markup::GeneratedXmlError) -> ExecutorError {
    match error {
        error @ (seaglass_data_io::markup::GeneratedXmlError::UnsupportedShape(_)
        | seaglass_data_io::markup::GeneratedXmlError::Mapped(_)) => {
            ExecutorError::UnsupportedFormat(error.to_string())
        }
        error @ (seaglass_data_io::markup::GeneratedXmlError::Parse(_)
        | seaglass_data_io::markup::GeneratedXmlError::DataFrame(_)
        | seaglass_data_io::markup::GeneratedXmlError::InvalidCharacter { .. }) => {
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
/// Bounds-checked type conversion to prevent undefined behavior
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
    fn structured_selectors_report_a_wrong_format_separately_from_a_missing_partner() {
        // A selector on a CSV input is not fixed by supplying its partner.
        let wrong_format = validate_structured_selectors("CSV", true, false, false, false)
            .expect_err("a JSON selector on CSV input is refused");
        assert_eq!(
            wrong_format.to_string(),
            "Configuration error: JSON row pointer and column paths apply only to a JSON input format, but this pipeline reads CSV"
        );

        // The right format with only one half set is a pairing mistake.
        for (row, columns) in [(true, false), (false, true)] {
            let unpaired = validate_structured_selectors("JSON", row, columns, false, false)
                .expect_err("half a selector pair is refused");
            assert_eq!(
                unpaired.to_string(),
                "Configuration error: JSON row pointer and column paths must be supplied together"
            );
        }

        assert!(validate_structured_selectors("JSON", true, true, false, false).is_ok());
        assert!(validate_structured_selectors("XML", false, false, true, true).is_ok());
        assert!(validate_structured_selectors("CSV", false, false, false, false).is_ok());
    }

    #[test]
    fn json_columns_first_seen_after_the_first_records_are_kept() -> Result<(), ExecutorError> {
        let ndjson = format!(
            "{}\n{{\"a\":1,\"late\":2}}\n",
            vec![r#"{"a":1}"#; 150].join("\n")
        );
        let array = format!(
            "[{},{{\"a\":1,\"late\":2}}]",
            vec![r#"{"a":1}"#; 150].join(",")
        );

        for (layout, text) in [("ndjson", ndjson), ("array", array)] {
            let frame = load_json_from_bytes(text.as_bytes())?;

            assert_eq!(frame.get_column_names(), ["a", "late"], "{layout}");
            assert_eq!(
                frame.column("late")?.get(150)?,
                AnyValue::Int64(2),
                "{layout}"
            );
            assert_eq!(frame.column("late")?.null_count(), 150, "{layout}");
        }
        Ok(())
    }

    #[test]
    fn json_numbers_after_the_first_records_widen_instead_of_truncating(
    ) -> Result<(), ExecutorError> {
        let rows = vec![r#"{"a":1}"#; 150].join(",");

        let frame = load_json_from_bytes(format!("[{rows},{{\"a\":2.5}}]").as_bytes())?;

        assert_eq!(frame.column("a")?.dtype(), &DataType::Float64);
        assert_eq!(frame.column("a")?.f64()?.get(150), Some(2.5));
        Ok(())
    }

    #[test]
    fn json_column_null_in_the_first_records_takes_later_values() -> Result<(), ExecutorError> {
        let rows = vec![r#"{"a":null}"#; 150].join("\n");

        let frame = load_json_from_bytes(format!("{rows}\n{{\"a\":7}}\n").as_bytes())?;

        assert_eq!(frame.column("a")?.dtype(), &DataType::Int64);
        assert_eq!(frame.column("a")?.i64()?.get(150), Some(7));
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
    fn external_xml_loader_requires_mapping_and_preserves_selected_cells(
    ) -> Result<(), ExecutorError> {
        let root = temp_root("mapped-xml-source");
        let input = root.join("external.xml");
        fs::write(&input, "<feed><entries><item><title>Ada</title><code>7</code></item><item><title>Grace</title><code>9</code></item></entries></feed>")
            .expect("XML input should write");
        let path = input.to_string_lossy().to_string();
        let policy = FileLoadPolicy::for_input_files(std::slice::from_ref(&path));
        let config = DataLoadConfig {
            format: DataFormat::Xml,
            has_header: true,
            csv_delimiter: b',',
            excel_sheet_name: None,
            json_row_pointer: None,
            json_column_paths: None,
            xml_row_path: Some("/feed/entries/item".into()),
            xml_column_paths: Some(std::collections::BTreeMap::from([
                ("name".into(), "title".into()),
                ("id".into(), "code".into()),
            ])),
        };
        let frame = load_data_by_format(&path, &config, &policy)?;
        assert_eq!(frame.height(), 2);
        assert_eq!(frame.column("name")?.str()?.get(1), Some("Grace"));
        cleanup_temp_root(&root);
        Ok(())
    }

    #[test]
    fn nested_json_loader_requires_mapping_and_rejects_missing_selected_cells(
    ) -> Result<(), ExecutorError> {
        let root = temp_root("mapped-json-source");
        let input = root.join("external.json");
        fs::write(
            &input,
            r#"{"payload":{"rows":[{"person":{"name":"Ada"}},{"person":{"name":"Grace"}}]}}"#,
        )
        .expect("JSON input should write");
        let path = input.to_string_lossy().to_string();
        let policy = FileLoadPolicy::for_input_files(std::slice::from_ref(&path));
        let mut config = DataLoadConfig {
            format: DataFormat::Json,
            has_header: true,
            csv_delimiter: b',',
            excel_sheet_name: None,
            json_row_pointer: Some("/payload/rows".into()),
            json_column_paths: Some(std::collections::BTreeMap::from([(
                "name".into(),
                "/person/name".into(),
            )])),
            xml_row_path: None,
            xml_column_paths: None,
        };
        let frame = load_data_by_format(&path, &config, &policy)?;
        assert_eq!(frame.column("name")?.str()?.get(1), Some("Grace"));
        config
            .json_column_paths
            .as_mut()
            .unwrap()
            .insert("missing".into(), "/person/absent".into());
        assert!(load_data_by_format(&path, &config, &policy).is_err());
        cleanup_temp_root(&root);
        Ok(())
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
            csv_delimiter: b',',
            excel_sheet_name: None,
            json_row_pointer: None,
            json_column_paths: None,
            xml_row_path: None,
            xml_column_paths: None,
        };

        let df = load_data_by_format(&input_path, &config, &policy)?;

        assert_eq!(df.height(), 1);
        assert!(df.column("name")?.get(0)?.to_string().contains("Ada"));
        cleanup_temp_root(&root);
        Ok(())
    }

    #[test]
    fn legacy_excel_source_reads_biff_workbook_and_rejects_spoofed_content(
    ) -> Result<(), ExecutorError> {
        let root = temp_root("legacy-excel-source");
        let input = root.join("legacy.xls");
        fs::write(
            &input,
            include_bytes!("../../../examples/file_example_XLS_50.xls"),
        )
        .expect("BIFF fixture should write");
        let input_path = input.to_string_lossy().to_string();
        let policy = FileLoadPolicy::for_input_files(std::slice::from_ref(&input_path));
        let mut config = DataLoadConfig {
            format: DataFormat::Excel,
            has_header: true,
            csv_delimiter: b',',
            excel_sheet_name: None,
            json_row_pointer: None,
            json_column_paths: None,
            xml_row_path: None,
            xml_column_paths: None,
        };
        let frame = load_data_by_format(&input_path, &config, &policy)?;
        assert_eq!(frame.height(), 50);
        assert!(frame.width() > 1);
        fs::write(&input, b"not a BIFF workbook").expect("spoofed fixture should write");
        assert!(load_data_by_format(&input_path, &config, &policy).is_err());
        config.excel_sheet_name = Some("missing-sheet".into());
        assert!(load_data_by_format(&input_path, &config, &policy).is_err());
        cleanup_temp_root(&root);
        Ok(())
    }

    #[test]
    fn wide_unicode_byte_order_marks_are_refused_before_a_csv_is_read() {
        for (prefix, encoding) in [
            (&[0xFF, 0xFE, b'i', 0x00][..], "UTF-16 (little-endian)"),
            (&[0xFE, 0xFF, 0x00, b'i'][..], "UTF-16 (big-endian)"),
            (&[0xFF, 0xFE, 0x00, 0x00][..], "UTF-32 (little-endian)"),
            (&[0x00, 0x00, 0xFE, 0xFF][..], "UTF-32 (big-endian)"),
        ] {
            let error = reject_wide_unicode_csv(prefix).expect_err("a wide encoding is refused");
            assert!(error.to_string().contains(encoding), "{error}");
        }
        // UTF-8, its byte order mark, and short or empty prefixes read as before.
        for accepted in [&b""[..], b"\xFF", b"id,name\n", b"\xEF\xBB\xBFid,name\n"] {
            assert!(reject_wide_unicode_csv(accepted).is_ok(), "{accepted:?}");
        }
    }

    #[test]
    fn bare_carriage_return_records_are_refused_before_a_csv_is_read() {
        for refused in [
            &b"a,b\r1,x\r2,y\r"[..],
            b"\xEF\xBB\xBFa,b\r1,x\r",
            b"\"quoted\"\"\r\",b\r1,x\r",
        ] {
            let error = reject_cr_only_csv(refused).expect_err("CR-only records are refused");
            assert!(error.to_string().contains("carriage return"), "{error}");
        }
        // LF and CRLF records, a CR inside a quoted field, a CR at the very end of
        // the sampled prefix, and text with no record end read as before.
        for accepted in [
            &b"a,b\n1,x\n"[..],
            b"a,b\r\n1,x\r\n",
            b"a,\"b\rc\"\r\n1,x\r\n",
            b"a,b\r",
            b"a,b",
            b"",
        ] {
            assert!(reject_cr_only_csv(accepted).is_ok(), "{accepted:?}");
        }
    }

    #[test]
    fn csv_files_and_bytes_in_utf16_fail_instead_of_loading_garbage() {
        let mut utf16 = vec![0xFF, 0xFE];
        for unit in "id,name\n1,Ada\n".encode_utf16() {
            utf16.extend(unit.to_le_bytes());
        }
        let from_bytes = load_csv_from_bytes(&utf16, true).expect_err("UTF-16 bytes are refused");
        assert!(from_bytes.to_string().contains("UTF-16"), "{from_bytes}");

        let root = temp_root("utf16-csv-source");
        let input = root.join("wide.csv");
        fs::write(&input, &utf16).expect("UTF-16 fixture should write");
        let input_path = input.to_string_lossy().to_string();
        let policy = FileLoadPolicy::for_input_files(std::slice::from_ref(&input_path));
        let config = DataLoadConfig {
            format: DataFormat::Csv,
            has_header: true,
            csv_delimiter: b',',
            excel_sheet_name: None,
            json_row_pointer: None,
            json_column_paths: None,
            xml_row_path: None,
            xml_column_paths: None,
        };

        let from_file = load_data_by_format(&input_path, &config, &policy)
            .expect_err("a UTF-16 file is refused");

        assert!(from_file.to_string().contains("UTF-16"), "{from_file}");
        cleanup_temp_root(&root);
    }

    #[test]
    fn binary_files_read_as_csv_are_refused_by_kind() {
        // A Parquet file read as CSV loaded its bytes as column names, so a pass-through
        // run published garbage with exit 0.
        let mut parquet = Vec::new();
        ParquetWriter::new(&mut parquet)
            .with_compression(polars::prelude::ParquetCompression::Snappy)
            .finish(&mut df!("id" => [1_i64, 2]).expect("fixture should build"))
            .expect("Parquet bytes should write");
        let mut gzip = vec![0x1F, 0x8B, 0x08, 0x00];
        gzip.extend([0_u8; 8]);
        let zip = b"PK\x03\x04\x14\x00\x00\x00\x08\x00".to_vec();

        // A format the signature list does not know is still binary, not CSV text.
        let png = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR".to_vec();
        // An `Export` written with `output_path = "side.xls"` is a BIFF8 workbook behind an
        // OLE header; reading it back as CSV must name that shape.
        let biff8 = b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1\x00\x00".to_vec();

        for (bytes, kind) in [
            (parquet, "a Parquet file; set input_format = \"parquet\""),
            (zip, "a ZIP container such as an .xlsx workbook"),
            (gzip, "gzip-compressed; decompress it first"),
            (png, "binary data: it holds a NUL byte"),
            (biff8, "an .xls workbook; set input_format = \"excel\""),
        ] {
            let error = load_csv_from_bytes(&bytes, true).expect_err("binary input is refused");
            assert!(
                error
                    .to_string()
                    .contains(&format!("CSV input is not CSV text: it is {kind}")),
                "{error}"
            );
        }
        let text = load_csv_from_bytes(b"PAR1,PAR2\n1,2\n", true)
            .expect("a text header that starts like a signature still loads");
        assert_eq!(text.height(), 1);
    }

    #[test]
    fn a_multi_file_list_names_the_file_that_is_not_csv() {
        // `input_files` shares one `input_format`, so a list that mixes CSV with Parquet fails
        // on the Parquet file; the refusal named no file, leaving the operator to guess.
        let root = temp_root("mixed-input-formats");
        let csv = root.join("first.csv");
        let parquet = root.join("second.parquet");
        fs::write(&csv, "id,v\n1,x\n").expect("CSV fixture should write");
        let mut bytes = Vec::new();
        ParquetWriter::new(&mut bytes)
            .with_compression(polars::prelude::ParquetCompression::Snappy)
            .finish(&mut df!("id" => [1_i64]).expect("fixture should build"))
            .expect("Parquet bytes should write");
        fs::write(&parquet, bytes).expect("Parquet fixture should write");
        let input_files = vec![
            csv.to_string_lossy().to_string(),
            parquet.to_string_lossy().to_string(),
        ];

        let error = load_input_data_with_policy(
            &csv_input_pipeline(input_files.clone()),
            &FileLoadPolicy::for_input_files(&input_files),
        )
        .expect_err("a Parquet file in a CSV list is refused");

        assert!(
            error
                .to_string()
                .contains("CSV input 'second.parquet' is not CSV text: it is a Parquet file"),
            "{error}"
        );
        cleanup_temp_root(&root);
    }

    #[test]
    fn csv_columns_widen_when_a_value_after_the_sample_contradicts_their_type(
    ) -> Result<(), ExecutorError> {
        let rows: Vec<String> = (0..150).map(|row| format!("{row},{row},{row}")).collect();
        let csv = format!("id,ratio,note\n{}\n150,2.5,abc\n", rows.join("\n"));

        let frame = load_csv_from_bytes(csv.as_bytes(), true)?;

        assert_eq!(frame.height(), 151);
        assert_eq!(frame.column("id")?.dtype(), &DataType::Int64);
        assert_eq!(frame.column("ratio")?.dtype(), &DataType::Float64);
        assert_eq!(frame.column("note")?.dtype(), &DataType::String);
        let ratio = frame.column("ratio")?.f64()?;
        assert_eq!(ratio.get(7), Some(7.0));
        assert_eq!(ratio.get(150), Some(2.5));
        let note = frame.column("note")?.str()?;
        assert_eq!(note.get(7), Some("7"));
        assert_eq!(note.get(150), Some("abc"));
        Ok(())
    }

    #[test]
    fn overlong_csv_records_are_reported_by_line() {
        // Polars said only `found more fields than defined in 'Schema'` and advised
        // `truncate_ragged_lines=true`, a reader option Seaglass does not expose.
        let csv = "id,addr\n1,\"1 Main St, Apt 4\"\n2,\"multi\nline\"\n3,Elm St, Apt 9\n";

        let error = load_csv_from_bytes(csv.as_bytes(), true).expect_err("line 5 is overlong");

        let message = error.to_string();
        assert!(
            message.contains(
                "line 5 has 3 fields but the header has 2; quote values that contain the \
                 delimiter ','"
            ),
            "{message}"
        );
        assert!(!message.contains("truncate_ragged_lines"), "{message}");
    }

    #[test]
    fn overlong_record_scan_follows_quotes_line_endings_and_blank_lines() {
        let scan = |text: &str| {
            first_overlong_csv_record(text.as_bytes(), b',', Some(b'"')).expect("bytes read")
        };
        let found = |line, fields, first_record_fields| {
            Some(OverlongCsvRecord {
                line,
                fields,
                first_record_fields,
            })
        };

        assert_eq!(scan("a,b\r\n1,2\r\n\r\n3,4,5\r\n"), found(4, 3, 2));
        assert_eq!(
            scan("a,b\n\"say \"\"hi, there\"\"\",2\n1,2,3"),
            found(3, 3, 2)
        );
        assert_eq!(scan("a,b\n1,\"x\ny,z\"\n2,3\n"), None);
        assert_eq!(
            scan("a;b\n1;2;3\n"),
            None,
            "another delimiter splits nothing"
        );
        assert_eq!(
            overlong_csv_record_text(found(2, 4, 3).as_ref(), b'\t', false),
            "line 2 has 4 fields but the first record has 3; quote values that contain the \
             delimiter '\\t', or set io.delimiter to the file's separator"
        );
    }

    #[test]
    fn trailing_blank_lines_are_not_rows() -> Result<(), ExecutorError> {
        // Polars read each blank line after the last record as a row of nulls, so an extra
        // final newline added empty rows that the streaming reader did not produce.
        let trailing = load_csv_from_bytes(b"id,name\n1,a\n2,b\r\n\r\n\n", true)?;
        let empty_record = load_csv_from_bytes(b"id,name\n1,a\n,\n\n", true)?;
        let single_column = load_csv_from_bytes(b"id\n1\n2\n\n", true)?;
        let middle = load_csv_from_bytes(b"id,name\n1,a\n\n2,b\n", true)?;

        assert_eq!(trailing.height(), 2);
        assert_eq!(
            empty_record.height(),
            2,
            "a `,` record is a row of empty values"
        );
        assert_eq!(empty_record.column("id")?.null_count(), 1);
        assert_eq!(single_column.height(), 2);
        assert_eq!(
            middle.height(),
            3,
            "a blank line between records still loads as nulls"
        );
        Ok(())
    }

    #[test]
    fn zero_padded_numbers_are_recognised_without_catching_ordinary_values() {
        for padded in [
            "01234", "00501", "007", "00", "-007", "+05", "00.5", "01.25",
        ] {
            assert!(is_zero_padded_number(padded), "{padded}");
        }
        for ordinary in [
            "", "0", "5", "10", "-0", "0.5", "-0.5", "1.05", "100", "0x1F", "08:30:00", "1/5/2024",
            "2024-1-5", "1e05", "abc", " 07", "007a", "0 7", "00.5.1",
        ] {
            assert!(!is_zero_padded_number(ordinary), "{ordinary}");
        }
    }

    #[test]
    fn zero_padded_columns_load_as_text_while_other_numbers_stay_numeric(
    ) -> Result<(), ExecutorError> {
        let csv = "zip,phone,qty,price\n\
                   01234,0015551234,5,1.50\n\
                   90210,0015559876,10,2.25\n\
                   00501,0015550000,0,0.5\n";

        let frame = load_csv_from_bytes(csv.as_bytes(), true)?;

        assert_eq!(frame.column("zip")?.dtype(), &DataType::String);
        assert_eq!(frame.column("phone")?.dtype(), &DataType::String);
        assert_eq!(frame.column("qty")?.dtype(), &DataType::Int64);
        assert_eq!(frame.column("price")?.dtype(), &DataType::Float64);
        let zip = frame.column("zip")?.str()?;
        assert_eq!(zip.get(0), Some("01234"));
        assert_eq!(zip.get(1), Some("90210"));
        assert_eq!(zip.get(2), Some("00501"));
        Ok(())
    }

    #[test]
    fn preserves_source_paths_reject_before_approval_or_parser_io() {
        let missing_source = "target/tmp/missing-preserves-source.pr";
        let config = DataLoadConfig {
            format: DataFormat::Csv,
            has_header: true,
            csv_delimiter: b',',
            excel_sheet_name: None,
            json_row_pointer: None,
            json_column_paths: None,
            xml_row_path: None,
            xml_column_paths: None,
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
        for format in [
            DataFormat::Csv,
            DataFormat::Parquet,
            DataFormat::Excel,
            DataFormat::Json,
            DataFormat::Xml,
        ] {
            for direction in [TabularFileDirection::Source, TabularFileDirection::Sink] {
                let error = ensure_tabular_boundary_supported_for_platform(
                    &format,
                    direction,
                    TabularFilePlatform::Wasm,
                )
                .expect_err("WASM path-based tabular I/O must fail at the pure boundary");
                assert!(
                    matches!(&error, ExecutorError::UnsupportedFormat(_)),
                    "unexpected error for {format:?} {direction:?}: {error}"
                );
                ensure_tabular_boundary_supported_for_platform(
                    &format,
                    direction,
                    TabularFilePlatform::Native,
                )
                .expect("the same format and direction must remain available on native paths");
            }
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
    fn multi_input_column_direction_reads_as_prose() {
        // The `<absent>`/`<missing>` sentinels leaked into the operator message as
        // `expected <absent>, found Int64`; each direction now says which side lacks the column.
        let root = temp_root("multi-input-column-direction");
        let base = root.join("base.csv");
        let extra = root.join("extra.csv");
        let narrow = root.join("narrow.csv");
        fs::write(&base, "name,value\nfirst,1\n").expect("base CSV fixture should write");
        fs::write(&extra, "name,value,extra\nsecond,2,3\n")
            .expect("extra-column CSV fixture should write");
        fs::write(&narrow, "name\nthird\n").expect("narrow CSV fixture should write");
        let load = |files: &[&PathBuf]| {
            let input_files: Vec<String> = files
                .iter()
                .map(|file| file.to_string_lossy().to_string())
                .collect();
            load_input_data_with_policy(
                &csv_input_pipeline(input_files.clone()),
                &FileLoadPolicy::for_input_files(&input_files),
            )
        };

        let extra_error = load(&[&base, &extra])
            .expect_err("an extra column must fail closed")
            .to_string();
        assert!(
            extra_error.contains("column 'extra'")
                && extra_error.contains("expected no such column, found Int64"),
            "{extra_error}"
        );
        let missing_error = load(&[&base, &narrow])
            .expect_err("a missing column must fail closed")
            .to_string();
        assert!(
            missing_error.contains("column 'value'")
                && missing_error.contains("expected Int64, found no such column"),
            "{missing_error}"
        );
        assert!(
            !extra_error.contains('<') && !missing_error.contains('<'),
            "sentinel brackets must not reach the message"
        );
        cleanup_temp_root(&root);
    }

    #[test]
    fn header_only_inputs_take_the_column_types_of_the_others() -> Result<(), ExecutorError> {
        // A header-only CSV loads every column as text, so listing an empty export beside a
        // populated one failed with `expected Int64, found String`.
        let root = temp_root("multi-input-header-only");
        let empty = root.join("empty.csv");
        let full = root.join("full.csv");
        let renamed = root.join("renamed.csv");
        fs::write(&empty, "name,value\n").expect("empty CSV fixture should write");
        fs::write(&full, "name,value\nfirst,1\n").expect("full CSV fixture should write");
        fs::write(&renamed, "name,amount\n").expect("renamed CSV fixture should write");
        let load = |files: &[&PathBuf]| {
            let input_files: Vec<String> = files
                .iter()
                .map(|file| file.to_string_lossy().to_string())
                .collect();
            load_input_data_with_policy(
                &csv_input_pipeline(input_files.clone()),
                &FileLoadPolicy::for_input_files(&input_files),
            )
        };

        for files in [[&empty, &full], [&full, &empty]] {
            let frame = load(&files)?;
            assert_eq!(frame.height(), 1);
            assert_eq!(frame.column("value")?.dtype(), &DataType::Int64);
        }
        let error = load(&[&full, &renamed]).expect_err("an empty file still needs the columns");
        assert!(
            matches!(error, ExecutorError::InputSchemaMismatch { ref column, .. } if column == "value"),
            "{error}"
        );
        cleanup_temp_root(&root);
        Ok(())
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
        pipeline.io.input = seaglass_kernel::pipeline::InputEndpoint::Files(input_files);
        pipeline.io.input_format = seaglass_kernel::pipeline::ParsedFileFormat::Csv;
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
            csv_delimiter: b',',
            excel_sheet_name: None,
            json_row_pointer: None,
            json_column_paths: None,
            xml_row_path: None,
            xml_column_paths: None,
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

    const PROJECTION_SOURCE_WIDTH: usize = 4;
    const PROJECTION_KEPT_WIDTH: usize = 2;

    fn projection_fixture() -> DataFrame {
        df!(
            "id" => [1_i64, 2, 3],
            "name" => ["ada", "grace", "edsger"],
            "notes" => ["first", "second", "third"],
            "score" => [1.5_f64, 2.5, 3.5]
        )
        .expect("projection fixture should build")
    }

    fn projection_pipeline(
        input: &Path,
        format: seaglass_kernel::pipeline::ParsedFileFormat,
        transformations: Vec<crate::schema::Transformation>,
    ) -> crate::schema::Pipeline {
        let mut pipeline = csv_input_pipeline(vec![input.to_string_lossy().to_string()]);
        pipeline.io.input_format = format;
        let mut node =
            crate::schema::Node::new("trim".try_into().expect("valid fixture ID"), "Trim");
        node.transformations = transformations;
        pipeline.pipeline = vec![node];
        pipeline
    }

    fn drop_notes_and_score() -> crate::schema::Transformation {
        crate::schema::Transformation::new("RemoveColumn", "notes", "drop unused columns")
            .with_params(std::collections::HashMap::from([(
                "columns".to_string(),
                r#"["notes","score"]"#.to_string(),
            )]))
    }

    fn projection_options() -> crate::executor::ExecutionOptions {
        use chrono::TimeZone;

        crate::executor::ExecutionOptions {
            execution_timestamp: Some(
                Utc.with_ymd_and_hms(2024, 1, 2, 3, 4, 5)
                    .single()
                    .expect("fixed timestamp should be valid"),
            ),
            ..crate::executor::ExecutionOptions::default()
        }
    }

    /// Columns the execution load read from the file; columns the projection skipped
    /// are present only as `Null` placeholders, so a load keeps every source name.
    fn execution_load_width(
        pipeline: &crate::schema::Pipeline,
        options: &crate::executor::ExecutionOptions,
    ) -> usize {
        let policy = FileLoadPolicy::for_input_files(pipeline.io.input_files());
        let columns = execution_source_columns(pipeline, options);
        let loaded = load_input_data_with_columns(pipeline, &policy, columns)
            .expect("execution input should load");
        assert_eq!(
            loaded
                .get_column_names()
                .iter()
                .map(|name| name.as_str())
                .collect::<Vec<_>>(),
            ["id", "name", "notes", "score"],
            "a projected load keeps every source column name in order"
        );
        loaded
            .columns()
            .iter()
            .filter(|column| column.dtype() != &DataType::Null)
            .count()
    }

    /// A projected file load must be indistinguishable from a full load:
    /// same output frame, receipt and decision report.
    fn assert_projected_run_matches_full_load(pipeline: &crate::schema::Pipeline) {
        let options = projection_options();
        assert_eq!(
            execution_load_width(pipeline, &options),
            PROJECTION_KEPT_WIDTH
        );
        let timestamp = options
            .execution_timestamp
            .expect("projection options carry a timestamp");
        let facts = crate::executor::capture_execution_facts(pipeline, false, &options)
            .expect("facts should capture");
        let full_input = load_input_data(pipeline).expect("full input should load");
        assert_eq!(full_input.width(), PROJECTION_SOURCE_WIDTH);

        let mut projected_pipeline = pipeline.clone();
        let projected = crate::executor::execute_pipeline_with_options_and_facts_at(
            &mut projected_pipeline,
            None,
            options.clone(),
            facts.clone(),
            timestamp,
        )
        .expect("projected run should succeed");
        let mut full_pipeline = pipeline.clone();
        let full = crate::executor::execute_pipeline_with_options_and_facts_at(
            &mut full_pipeline,
            Some(full_input),
            options,
            facts,
            timestamp,
        )
        .expect("full-load run should succeed");

        assert_eq!(projected.output.as_ref(), full.output.as_ref());
        assert_eq!(projected.receipt, full.receipt);
        assert_eq!(projected.decision_report, full.decision_report);
    }

    #[test]
    fn projected_csv_load_matches_full_load() {
        let root = temp_root("projected-csv");
        let input = root.join("source.csv");
        let mut fixture = projection_fixture();
        CsvWriter::new(File::create(&input).expect("CSV fixture should open"))
            .finish(&mut fixture)
            .expect("CSV fixture should write");
        let pipeline = projection_pipeline(
            &input,
            seaglass_kernel::pipeline::ParsedFileFormat::Csv,
            vec![
                crate::schema::Transformation::new("UpperCase", "name", "upper names"),
                drop_notes_and_score(),
            ],
        );

        assert_projected_run_matches_full_load(&pipeline);
        cleanup_temp_root(&root);
    }

    #[test]
    fn projected_load_renames_a_column_it_then_removes() {
        // The projection skipped `notes` because it is removed, so renaming it first failed
        // with `Column 'notes' does not exist` in a projected run while a full load passed.
        let root = temp_root("projected-rename");
        let input = root.join("source.csv");
        let mut fixture = projection_fixture();
        CsvWriter::new(File::create(&input).expect("CSV fixture should open"))
            .finish(&mut fixture)
            .expect("CSV fixture should write");
        let rename_notes =
            crate::schema::Transformation::new("RenameColumn", "notes", "rename").with_params(
                std::collections::HashMap::from([("new_name".to_string(), "memo".to_string())]),
            );
        let drop_memo_and_score =
            crate::schema::Transformation::new("RemoveColumn", "*", "drop renamed columns")
                .with_params(std::collections::HashMap::from([(
                    "columns".to_string(),
                    r#"["memo","score"]"#.to_string(),
                )]));
        let pipeline = projection_pipeline(
            &input,
            seaglass_kernel::pipeline::ParsedFileFormat::Csv,
            vec![rename_notes, drop_memo_and_score],
        );

        assert_projected_run_matches_full_load(&pipeline);
        cleanup_temp_root(&root);
    }

    #[test]
    fn projected_parquet_load_matches_full_load() {
        let root = temp_root("projected-parquet");
        let input = root.join("source.parquet");
        let mut fixture = projection_fixture();
        ParquetWriter::new(File::create(&input).expect("Parquet fixture should open"))
            .with_compression(polars::prelude::ParquetCompression::Snappy)
            .finish(&mut fixture)
            .expect("Parquet fixture should write");
        let pipeline = projection_pipeline(
            &input,
            seaglass_kernel::pipeline::ParsedFileFormat::Parquet,
            vec![
                crate::schema::Transformation::new("UpperCase", "name", "upper names"),
                drop_notes_and_score(),
            ],
        );

        assert_projected_run_matches_full_load(&pipeline);
        cleanup_temp_root(&root);
    }

    #[test]
    fn unmodeled_steps_and_eager_runs_read_every_source_column() {
        let root = temp_root("projection-bail-out");
        let input = root.join("source.csv");
        let mut fixture = projection_fixture();
        CsvWriter::new(File::create(&input).expect("CSV fixture should open"))
            .finish(&mut fixture)
            .expect("CSV fixture should write");
        let csv = seaglass_kernel::pipeline::ParsedFileFormat::Csv;
        let sql_first = projection_pipeline(
            &input,
            csv.clone(),
            vec![
                crate::schema::Transformation::new("SqlQuery", "", "select all").with_params(
                    std::collections::HashMap::from([(
                        "query".to_string(),
                        "SELECT * FROM input".to_string(),
                    )]),
                ),
                drop_notes_and_score(),
            ],
        );
        let prunable = projection_pipeline(&input, csv, vec![drop_notes_and_score()]);
        let eager = crate::executor::ExecutionOptions {
            fully_lazy_execution: false,
            ..projection_options()
        };

        assert_eq!(
            execution_load_width(&sql_first, &projection_options()),
            PROJECTION_SOURCE_WIDTH
        );
        assert_eq!(
            execution_load_width(&prunable, &eager),
            PROJECTION_SOURCE_WIDTH
        );
        assert_eq!(
            execution_load_width(&prunable, &projection_options()),
            PROJECTION_KEPT_WIDTH
        );
        cleanup_temp_root(&root);
    }

    #[test]
    fn duplicated_csv_headers_pair_each_repeat_with_its_name() {
        let headers: Vec<String> = [
            "id",
            "id",
            "id",
            "name",
            "name_duplicated_x",
            "total_duplicated_0",
        ]
        .into_iter()
        .map(str::to_string)
        .collect();

        assert_eq!(
            duplicated_raw_csv_headers(&headers),
            [
                ("id".to_string(), "id_duplicated_0".to_string()),
                ("id".to_string(), "id_duplicated_1".to_string()),
            ]
        );
    }

    #[test]
    fn blank_csv_records_are_detected_outside_quotes() {
        assert!(csv_has_blank_record(std::io::Cursor::new(
            b"a,b\n1,2\n\n3,4\n"
        )));
        assert!(csv_has_blank_record(std::io::Cursor::new(
            b"a,b\r\n1,2\r\n\r\n3,4\r\n"
        )));
        assert!(!csv_has_blank_record(std::io::Cursor::new(
            b"a,b\n1,2\n3,4\n"
        )));
        assert!(!csv_has_blank_record(std::io::Cursor::new(
            b"a,b\n\"one\n\ntwo\",3\n"
        )));
        assert!(!csv_has_blank_record(std::io::Cursor::new(
            b"a,b\n\"\"\",3\n"
        )));
    }

    #[test]
    fn header_only_scan_distinguishes_headers_from_data() {
        assert!(!csv_has_data_after_header(std::io::Cursor::new(b"a,b\n")));
        assert!(!csv_has_data_after_header(std::io::Cursor::new(
            b"a,b\r\n\r\n"
        )));
        assert!(!csv_has_data_after_header(std::io::Cursor::new(
            b"\"a\nb\",c\n"
        )));
        assert!(csv_has_data_after_header(std::io::Cursor::new(
            b"a,b\n1,2\n"
        )));
        assert!(csv_has_data_after_header(std::io::Cursor::new(
            b"a,b\n\r\n1,2\n"
        )));
    }

    #[test]
    fn header_only_warning_skips_empty_files() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let empty = directory.path().join("empty.csv");
        std::fs::write(&empty, b"").expect("write empty file");
        assert_eq!(csv_header_only_warning(&empty), None);

        let header = directory.path().join("header.csv");
        std::fs::write(&header, b"a,b\n").expect("write header-only file");
        assert!(csv_header_only_warning(&header)
            .is_some_and(|warning| warning.contains("has no data rows")));

        let data = directory.path().join("data.csv");
        std::fs::write(&data, b"a,b\n1,2\n").expect("write data file");
        assert_eq!(csv_header_only_warning(&data), None);

        let crlf_bom = directory.path().join("crlf_bom.csv");
        std::fs::write(&crlf_bom, b"\xEF\xBB\xBFa,b\r\n").expect("write BOM CRLF header");
        assert!(csv_header_only_warning(&crlf_bom)
            .is_some_and(|warning| warning.contains("has no data rows")));
    }

    #[test]
    fn header_only_scan_keeps_quote_state_across_chunks() {
        let mut quoted_header = Vec::new();
        quoted_header.extend(std::iter::repeat_n(b'x', 8190));
        quoted_header.extend_from_slice(b"\"\n\n\"\n");
        assert!(!csv_has_data_after_header(std::io::Cursor::new(
            quoted_header
        )));

        let mut data_after_chunk = Vec::new();
        data_after_chunk.extend(std::iter::repeat_n(b'x', 8191));
        data_after_chunk.extend_from_slice(b"\n1\n");
        assert!(csv_has_data_after_header(std::io::Cursor::new(
            data_after_chunk
        )));
    }

    #[test]
    fn blank_record_scan_keeps_quote_state_across_chunks() {
        let mut quoted = Vec::new();
        quoted.extend_from_slice(b"a,b\n");
        quoted.extend(std::iter::repeat_n(b'x', 8187));
        quoted.extend_from_slice(b"\"\n\n\"\n");
        assert!(!csv_has_blank_record(std::io::Cursor::new(quoted)));

        let mut blank_after_chunk = Vec::new();
        blank_after_chunk.extend(std::iter::repeat_n(b'x', 8191));
        blank_after_chunk.extend_from_slice(b"\n\n");
        assert!(csv_has_blank_record(std::io::Cursor::new(
            blank_after_chunk
        )));
    }

    #[test]
    fn whitespace_variant_headers_are_reported() {
        let headers: Vec<String> = ["id", " id ", "name"]
            .into_iter()
            .map(str::to_string)
            .collect();
        assert_eq!(
            whitespace_variant_csv_headers(&headers),
            vec![("id".to_string(), " id ".to_string())]
        );
    }

    #[test]
    fn an_unclosed_quote_is_located_by_its_opening_line() {
        let scan = |text: &str| {
            unclosed_csv_quote_line(std::io::Cursor::new(text), b'"')
                .ok()
                .flatten()
        };
        assert_eq!(scan("name,amount\na,1\nb,\"unterminated\n"), Some(3));
        // Closed, escaped, and multi-line quoted fields are fine.
        assert_eq!(scan("a,\"x, \"\"y\"\"\"\nb,\"two\nlines\"\n"), None);
        assert_eq!(
            unclosed_csv_quote_text(3, b'"'),
            "line 3 opens a quoted field (\") that is never closed; close it, or write a literal \" inside a quoted field as \"\""
        );
    }

    #[test]
    fn a_single_column_header_holding_another_separator_is_flagged() {
        let one = |header: &str| vec![header.to_string()];
        assert_eq!(other_csv_delimiter(&one("name;amount"), b','), Some(';'));
        assert_eq!(other_csv_delimiter(&one("name\tamount"), b','), Some('\t'));
        // The configured delimiter itself, several columns, or a plain name are fine.
        assert_eq!(other_csv_delimiter(&one("name;amount"), b';'), None);
        assert_eq!(
            other_csv_delimiter(&["a;b".to_string(), "c".to_string()], b','),
            None
        );
        assert_eq!(other_csv_delimiter(&one("name"), b','), None);
    }

    #[test]
    fn a_header_that_looks_renamed_is_not_a_duplicate() {
        let headers: Vec<String> = ["id", "id_duplicated_0"]
            .into_iter()
            .map(str::to_string)
            .collect();
        assert!(duplicated_raw_csv_headers(&headers).is_empty());
    }
}
