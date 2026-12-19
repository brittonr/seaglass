//! Async-optimized data loading and saving logic for the pipeline executor.
//!
//! This module provides non-blocking I/O operations for reading from and writing to
//! various file formats, with proper async patterns and timeout handling.

use crate::schema::IoConfig;
use polars::prelude::*;
use seaglass_data_io::file_formats::{
    ensure_tabular_path_supported, FileFormat, TabularFileBoundary, TabularFileDirection,
    TabularFilePlatform,
};
use seaglass_platform_core::download::payload::{CsvFormulaPolicy, Exported};

#[cfg(not(target_arch = "wasm32"))]
use std::sync::Arc;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Duration;
use tracing::info;

#[cfg(not(target_arch = "wasm32"))]
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
#[cfg(not(target_arch = "wasm32"))]
use tokio::task::JoinHandle;
#[cfg(not(target_arch = "wasm32"))]
use tokio::time::timeout;

#[cfg(not(target_arch = "wasm32"))]
use super::data_loading::admit_multi_input_file_set;
use super::data_loading::{append_matching_input_frame, validate_input_path, FileLoadPolicy};
use super::output_path_policy::RelativeOutputPath;
use super::ExecutorError;

/// Timeout duration for file operations (30 seconds)
#[cfg(not(target_arch = "wasm32"))]
const FILE_OPERATION_TIMEOUT: Duration = Duration::from_secs(30);

/// Default concurrent blocking parser jobs allowed for async path-based loading.
#[cfg(not(target_arch = "wasm32"))]
pub const DEFAULT_BLOCKING_DATA_LOAD_PERMITS: u64 = 4;
#[cfg(not(target_arch = "wasm32"))]
const DEFAULT_BLOCKING_DATA_LOAD_PERMITS_USIZE: usize = 4;

/// Default time a load may wait for a blocking-I/O budget permit before failing closed.
#[cfg(not(target_arch = "wasm32"))]
pub const DEFAULT_BLOCKING_DATA_LOAD_PERMIT_TIMEOUT: Duration = Duration::from_secs(30);

/// Explicit request facts for blocking parser budget admission.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockingDataLoadBudgetRequest {
    pub max_concurrent: u64,
    pub permit_timeout: Duration,
}

/// Pure blocking parser budget admission decision.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockingDataLoadBudgetDecision {
    Acquire {
        permit_count: usize,
        permit_timeout: Duration,
    },
    RejectNoPermits,
    RejectZeroTimeout,
    RejectPermitOverflow,
}

#[cfg(not(target_arch = "wasm32"))]
pub fn decide_blocking_data_load_budget(
    request: BlockingDataLoadBudgetRequest,
) -> BlockingDataLoadBudgetDecision {
    if request.max_concurrent == 0 {
        return BlockingDataLoadBudgetDecision::RejectNoPermits;
    }
    if request.permit_timeout.is_zero() {
        return BlockingDataLoadBudgetDecision::RejectZeroTimeout;
    }
    let Ok(permit_count) = usize::try_from(request.max_concurrent) else {
        return BlockingDataLoadBudgetDecision::RejectPermitOverflow;
    };
    BlockingDataLoadBudgetDecision::Acquire {
        permit_count,
        permit_timeout: request.permit_timeout,
    }
}

/// Budget for native async data-loading calls that must run blocking parsers.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone)]
pub struct BlockingDataLoadBudget {
    permits: Arc<Semaphore>,
    permit_timeout: Duration,
}

#[cfg(not(target_arch = "wasm32"))]
impl BlockingDataLoadBudget {
    pub fn new(max_concurrent: u64, permit_timeout: Duration) -> Result<Self, ExecutorError> {
        match decide_blocking_data_load_budget(BlockingDataLoadBudgetRequest {
            max_concurrent,
            permit_timeout,
        }) {
            BlockingDataLoadBudgetDecision::Acquire {
                permit_count,
                permit_timeout,
            } => Ok(Self {
                permits: Arc::new(Semaphore::new(permit_count)),
                permit_timeout,
            }),
            BlockingDataLoadBudgetDecision::RejectNoPermits => Err(ExecutorError::Configuration(
                "Blocking data-loading budget must allow at least one concurrent job".to_string(),
            )),
            BlockingDataLoadBudgetDecision::RejectZeroTimeout => Err(ExecutorError::Configuration(
                "Blocking data-loading permit timeout must be positive".to_string(),
            )),
            BlockingDataLoadBudgetDecision::RejectPermitOverflow => {
                Err(ExecutorError::Configuration(
                    "Blocking data-loading budget exceeds platform semaphore capacity".to_string(),
                ))
            }
        }
    }

    pub fn default_native() -> Self {
        Self {
            permits: Arc::new(Semaphore::new(DEFAULT_BLOCKING_DATA_LOAD_PERMITS_USIZE)),
            permit_timeout: DEFAULT_BLOCKING_DATA_LOAD_PERMIT_TIMEOUT,
        }
    }

    async fn acquire(&self, operation: &str) -> Result<OwnedSemaphorePermit, ExecutorError> {
        timeout(self.permit_timeout, self.permits.clone().acquire_owned())
            .await
            .map_err(|_| {
                ExecutorError::IoError(format!(
                    "Blocking data-loading budget exhausted before spawning {operation}"
                ))
            })?
            .map_err(|_| {
                ExecutorError::IoError(format!(
                    "Blocking data-loading budget closed before spawning {operation}"
                ))
            })
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Default for BlockingDataLoadBudget {
    fn default() -> Self {
        Self::default_native()
    }
}

/// Supported data formats
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataFormat {
    Csv,
    Parquet,
    Json,
    Excel,
    Xml,
    /// Arrow IPC; native only.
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

    pub fn tabular_file_format(&self) -> Option<FileFormat> {
        match self {
            DataFormat::Csv => Some(FileFormat::Csv),
            DataFormat::Parquet => Some(FileFormat::Parquet),
            DataFormat::Excel => Some(FileFormat::Excel),
            DataFormat::Json => Some(FileFormat::Json),
            DataFormat::Xml => Some(FileFormat::Xml),
            DataFormat::Arrow => None,
        }
    }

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

fn ensure_tabular_boundary_supported(
    format: &DataFormat,
    direction: TabularFileDirection,
) -> Result<(), ExecutorError> {
    if let Some(boundary) = format.tabular_file_boundary(direction, current_tabular_platform()) {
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

impl DataLoadConfig {
    /// Functional core: create from IoConfig.
    pub fn from_io_config(io_config: &IoConfig) -> Result<Self, ExecutorError> {
        let format = DataFormat::from_config_string(io_config.input_format.as_str())?;
        super::data_loading::validate_structured_selectors(
            format.as_str(),
            io_config.json_row_pointer.is_some(),
            io_config.json_column_paths.is_some(),
            io_config.xml_row_path.is_some(),
            io_config.xml_column_paths.is_some(),
        )?;
        super::data_loading::validate_selector_syntax(io_config)?;
        let csv_delimiter = if matches!(format, DataFormat::Csv) {
            super::data_loading::pipeline_csv_delimiter(&io_config.delimiter)?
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

/// Adapter selected by deterministic async file-load planning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AsyncFileLoadAdapter {
    Csv,
    Parquet,
    Json,
    Excel,
    Xml,
    Arrow,
}

impl AsyncFileLoadAdapter {
    fn from_format(format: DataFormat) -> Self {
        match format {
            DataFormat::Csv => Self::Csv,
            DataFormat::Parquet => Self::Parquet,
            DataFormat::Json => Self::Json,
            DataFormat::Excel => Self::Excel,
            DataFormat::Xml => Self::Xml,
            DataFormat::Arrow => Self::Arrow,
        }
    }
}

/// Deterministic facts consumed by the native async path-loading shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsyncFileLoadFacts {
    pub requested_path: String,
    pub format: DataFormat,
    pub has_header: bool,
    pub csv_delimiter: u8,
    pub excel_sheet_name: Option<String>,
    pub json_row_pointer: Option<String>,
    pub json_column_paths: Option<std::collections::BTreeMap<String, String>>,
    pub xml_row_path: Option<String>,
    pub xml_column_paths: Option<std::collections::BTreeMap<String, String>>,
    pub adapter: AsyncFileLoadAdapter,
}

/// Functional core: plan native async path loading before IO or Polars effects.
pub fn plan_async_file_load(
    path: &str,
    config: &DataLoadConfig,
) -> Result<AsyncFileLoadFacts, ExecutorError> {
    validate_async_input_source(path)?;
    ensure_tabular_path_supported(path)
        .map_err(|error| ExecutorError::UnsupportedFormat(error.to_string()))?;
    ensure_tabular_boundary_supported(&config.format, TabularFileDirection::Source)?;
    super::data_loading::validate_structured_selectors(
        config.format.as_str(),
        config.json_row_pointer.is_some(),
        config.json_column_paths.is_some(),
        config.xml_row_path.is_some(),
        config.xml_column_paths.is_some(),
    )?;

    Ok(AsyncFileLoadFacts {
        requested_path: path.to_string(),
        format: config.format,
        has_header: config.has_header,
        csv_delimiter: config.csv_delimiter,
        excel_sheet_name: config.excel_sheet_name.clone(),
        json_row_pointer: config.json_row_pointer.clone(),
        json_column_paths: config.json_column_paths.clone(),
        xml_row_path: config.xml_row_path.clone(),
        xml_column_paths: config.xml_column_paths.clone(),
        adapter: AsyncFileLoadAdapter::from_format(config.format),
    })
}

fn validate_async_input_source(path: &str) -> Result<(), ExecutorError> {
    if path.trim().is_empty() {
        return Err(ExecutorError::Configuration(
            "Async load planning rejected input source: input path must not be empty".to_string(),
        ));
    }

    Ok(())
}

/// Imperative shell: load data asynchronously from file path.
#[cfg(not(target_arch = "wasm32"))]
pub async fn load_data_from_path_async(
    path: &str,
    config: &DataLoadConfig,
) -> Result<DataFrame, ExecutorError> {
    let policy = FileLoadPolicy::for_input_files(&[path.to_string()]);
    load_data_from_path_async_with_policy(path, config, &policy).await
}

/// Imperative shell: load data asynchronously with explicit path approval and size policy.
#[cfg(not(target_arch = "wasm32"))]
pub async fn load_data_from_path_async_with_policy(
    path: &str,
    config: &DataLoadConfig,
    policy: &FileLoadPolicy,
) -> Result<DataFrame, ExecutorError> {
    let budget = BlockingDataLoadBudget::default();
    load_data_from_path_async_with_policy_and_budget(path, config, policy, &budget).await
}

/// Imperative shell: load data with explicit path approval, size policy, and blocking-I/O budget.
#[cfg(not(target_arch = "wasm32"))]
pub async fn load_data_from_path_async_with_policy_and_budget(
    path: &str,
    config: &DataLoadConfig,
    policy: &FileLoadPolicy,
    budget: &BlockingDataLoadBudget,
) -> Result<DataFrame, ExecutorError> {
    let facts = plan_async_file_load(path, config)?;
    load_planned_data_from_path_async(facts, policy, budget).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn load_planned_data_from_path_async(
    facts: AsyncFileLoadFacts,
    policy: &FileLoadPolicy,
    budget: &BlockingDataLoadBudget,
) -> Result<DataFrame, ExecutorError> {
    let requested_path = facts.requested_path.clone();
    timeout(FILE_OPERATION_TIMEOUT, async {
        match facts.adapter {
            AsyncFileLoadAdapter::Csv => {
                load_csv_async(
                    &facts.requested_path,
                    facts.has_header,
                    policy,
                    budget,
                    facts.csv_delimiter,
                )
                .await
            }
            AsyncFileLoadAdapter::Parquet => {
                load_parquet_async(&facts.requested_path, policy, budget).await
            }
            AsyncFileLoadAdapter::Json => {
                load_json_async(
                    &facts.requested_path,
                    policy,
                    budget,
                    facts.json_row_pointer.as_deref(),
                    facts.json_column_paths.as_ref(),
                )
                .await
            }
            AsyncFileLoadAdapter::Excel => {
                load_excel_async(
                    &facts.requested_path,
                    facts.excel_sheet_name.as_deref(),
                    policy,
                    budget,
                )
                .await
            }
            AsyncFileLoadAdapter::Arrow => {
                load_arrow_async(&facts.requested_path, policy, budget).await
            }
            AsyncFileLoadAdapter::Xml => {
                load_xml_async(
                    &facts.requested_path,
                    policy,
                    budget,
                    facts.xml_row_path.as_deref(),
                    facts.xml_column_paths.as_ref(),
                )
                .await
            }
        }
    })
    .await
    .map_err(|_| async_file_load_timeout_error(&requested_path))?
}

/// Native Arrow IPC read on the blocking pool.
#[cfg(not(target_arch = "wasm32"))]
async fn load_arrow_async(
    path: &str,
    policy: &FileLoadPolicy,
    budget: &BlockingDataLoadBudget,
) -> Result<DataFrame, ExecutorError> {
    let approved_path = validate_input_path(path, policy)?;
    spawn_blocking_with_budget(budget, "Arrow IPC load", move || {
        let file = std::fs::File::open(&approved_path)
            .map_err(|e| ExecutorError::IoError(format!("Failed to open Arrow IPC file: {e}")))?;
        IpcReader::new(file)
            .finish()
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to parse Arrow IPC: {e}")))
    })
    .await
}

/// Native Arrow IPC write on the blocking pool.
#[cfg(not(target_arch = "wasm32"))]
async fn save_arrow_async(df: &DataFrame, path: RelativeOutputPath) -> Result<(), ExecutorError> {
    use tokio::task;

    let mut dataframe = df.clone();
    task::spawn_blocking(move || -> Result<(), ExecutorError> {
        let file = crate::executor::output_path_policy::open_default_output_file(&path, false)
            .map_err(|e| ExecutorError::IoError(format!("Failed to create Arrow IPC file: {e}")))?;
        IpcWriter::new(file)
            .finish(&mut dataframe)
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to write Arrow IPC: {e}")))?;
        Ok(())
    })
    .await
    .map_err(|e| ExecutorError::IoError(format!("Task join error: {e}")))?
}

#[cfg(target_arch = "wasm32")]
async fn load_arrow_async(
    _path: &str,
    _policy: &FileLoadPolicy,
    _budget: &BlockingDataLoadBudget,
) -> Result<DataFrame, ExecutorError> {
    Err(ExecutorError::UnsupportedFormat(
        "Arrow IPC files are not read in the web build; use parquet or csv".to_string(),
    ))
}

#[cfg(target_arch = "wasm32")]
async fn save_arrow_async(_df: &DataFrame, _path: RelativeOutputPath) -> Result<(), ExecutorError> {
    Err(ExecutorError::UnsupportedFormat(
        "Arrow IPC files are not written in the web build; use parquet or csv".to_string(),
    ))
}

#[cfg(not(target_arch = "wasm32"))]
fn async_file_load_timeout_error(requested_path: &str) -> ExecutorError {
    ExecutorError::IoError(format!(
        "Timeout waiting for async file-load adapter result: {requested_path}; already-spawned blocking parser work may continue until completion and remains counted against the blocking data-loading budget"
    ))
}

/// Functional core: WASM stub — file loading from paths not supported.
#[cfg(target_arch = "wasm32")]
pub async fn load_data_from_path_async(
    path: &str,
    _config: &DataLoadConfig,
) -> Result<DataFrame, ExecutorError> {
    ensure_tabular_path_supported(path)
        .map_err(|error| ExecutorError::UnsupportedFormat(error.to_string()))?;
    // In WASM, file paths don't work the same way
    Err(ExecutorError::UnsupportedFormat(
        "File loading from paths not supported in WASM".to_string(),
    ))
}

/// Imperative shell: load input data from pipeline configuration asynchronously.
pub async fn load_input_data_async(
    pipeline: &crate::schema::Pipeline,
) -> Result<DataFrame, ExecutorError> {
    let policy = FileLoadPolicy::for_input_files(pipeline.io.input_files());
    load_input_data_async_with_policy(pipeline, &policy).await
}

pub async fn load_input_data_async_with_policy(
    pipeline: &crate::schema::Pipeline,
    policy: &FileLoadPolicy,
) -> Result<DataFrame, ExecutorError> {
    validate_io_config(&pipeline.io)?;
    let config = DataLoadConfig::from_io_config(&pipeline.io)?;
    let mut input_files = pipeline.io.input_files().iter();
    let first_input = input_files
        .next()
        .ok_or_else(|| ExecutorError::Configuration("No input files specified".to_string()))?;
    info!("Loading data from: {}", first_input);

    if pipeline.io.input_files().len() == 1 {
        return load_data_from_path_async_with_policy(first_input, &config, policy).await;
    }

    #[cfg(not(target_arch = "wasm32"))]
    admit_multi_input_file_set(pipeline.io.input_files(), policy)?;
    let mut combined = load_data_from_path_async_with_policy(first_input, &config, policy).await?;
    for input_file in input_files {
        info!("Loading data from: {}", input_file);
        let next = load_data_from_path_async_with_policy(input_file, &config, policy).await?;
        append_matching_input_frame(&mut combined, next, input_file)?;
    }
    Ok(combined)
}

/// Imperative shell: async I/O function separated from business logic.
pub async fn load_data_from_file_async(
    file_path: &str,
    config: &DataLoadConfig,
) -> Result<DataFrame, ExecutorError> {
    let policy = FileLoadPolicy::for_input_files(&[file_path.to_string()]);
    load_data_from_file_async_with_policy(file_path, config, &policy).await
}

pub async fn load_data_from_file_async_with_policy(
    file_path: &str,
    config: &DataLoadConfig,
    policy: &FileLoadPolicy,
) -> Result<DataFrame, ExecutorError> {
    load_data_from_path_async_with_policy(file_path, config, policy).await
}

#[cfg(not(target_arch = "wasm32"))]
async fn spawn_blocking_with_budget<T, F>(
    budget: &BlockingDataLoadBudget,
    operation: &'static str,
    job: F,
) -> Result<T, ExecutorError>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, ExecutorError> + Send + 'static,
{
    let permit = budget.acquire(operation).await?;
    let handle: JoinHandle<Result<T, ExecutorError>> = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        job()
    });

    handle
        .await
        .map_err(|e| ExecutorError::IoError(format!("Task join error: {e}")))?
}

/// Imperative shell: load CSV data asynchronously with non-blocking I/O.
#[cfg(not(target_arch = "wasm32"))]
async fn load_csv_async(
    path: &str,
    has_header: bool,
    policy: &FileLoadPolicy,
    budget: &BlockingDataLoadBudget,
    delimiter: u8,
) -> Result<DataFrame, ExecutorError> {
    let approved_path = validate_input_path(path, policy)?;
    let approved_label = super::data_loading::input_file_label(&approved_path);

    spawn_blocking_with_budget(budget, "CSV load", move || {
        let mut file = std::fs::File::open(&approved_path)
            .map_err(|e| ExecutorError::IoError(format!("Failed to open CSV file: {e}")))?;
        super::data_loading::ensure_supported_csv_file(&mut file, &approved_label)?;
        let options = super::data_loading::csv_read_options_with_delimiter(has_header, delimiter);
        super::data_loading::read_csv_with_sampled_types(options, file)
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to parse CSV: {e}")))
    })
    .await
}

/// Imperative shell: load Parquet data asynchronously.
#[cfg(not(target_arch = "wasm32"))]
async fn load_parquet_async(
    path: &str,
    policy: &FileLoadPolicy,
    budget: &BlockingDataLoadBudget,
) -> Result<DataFrame, ExecutorError> {
    let approved_path = validate_input_path(path, policy)?;

    spawn_blocking_with_budget(budget, "Parquet load", move || {
        let file = std::fs::File::open(&approved_path)
            .map_err(|e| ExecutorError::IoError(format!("Failed to open Parquet file: {e}")))?;
        ParquetReader::new(file)
            .finish()
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to parse Parquet: {e}")))
    })
    .await
}

/// Imperative shell: load JSON data asynchronously.
#[cfg(not(target_arch = "wasm32"))]
async fn load_json_async(
    path: &str,
    policy: &FileLoadPolicy,
    budget: &BlockingDataLoadBudget,
    row_pointer: Option<&str>,
    column_paths: Option<&std::collections::BTreeMap<String, String>>,
) -> Result<DataFrame, ExecutorError> {
    let approved_path = validate_input_path(path, policy)?;
    let policy = policy.clone();
    let row_pointer = row_pointer.map(str::to_owned);
    let column_paths = column_paths.cloned();

    spawn_blocking_with_budget(budget, "JSON load", move || {
        let file = std::fs::File::open(&approved_path)
            .map_err(|e| ExecutorError::IoError(format!("Failed to open JSON file: {e}")))?;
        super::data_loading::load_json_from_file_with_mapping(
            file,
            &approved_path,
            &policy,
            row_pointer.as_deref(),
            column_paths.as_ref(),
        )
    })
    .await
}
#[cfg(not(target_arch = "wasm32"))]
async fn load_xml_async(
    path: &str,
    policy: &FileLoadPolicy,
    budget: &BlockingDataLoadBudget,
    row_path: Option<&str>,
    column_paths: Option<&std::collections::BTreeMap<String, String>>,
) -> Result<DataFrame, ExecutorError> {
    let approved_path = validate_input_path(path, policy)?;
    let policy = policy.clone();
    let row_path = row_path.map(str::to_owned);
    let column_paths = column_paths.cloned();
    spawn_blocking_with_budget(budget, "XML load", move || {
        super::data_loading::load_generated_xml_data(
            &approved_path,
            &policy,
            row_path.as_deref(),
            column_paths.as_ref(),
        )
    })
    .await
}

/// Imperative shell: load Excel data asynchronously.
#[cfg(not(target_arch = "wasm32"))]
async fn load_excel_async(
    file_path: &str,
    sheet_name: Option<&str>,
    policy: &FileLoadPolicy,
    budget: &BlockingDataLoadBudget,
) -> Result<DataFrame, ExecutorError> {
    let approved_path = validate_input_path(file_path, policy)?;
    super::data_loading::ensure_native_excel_source_path_is_supported(&approved_path)?;
    let sheet_name = sheet_name.map(String::from);

    // Excel reading is CPU-intensive, offload to blocking thread
    spawn_blocking_with_budget(budget, "Excel load", move || {
        use seaglass_data_io::excel::read_excel_to_dataframe;
        read_excel_to_dataframe(
            approved_path.to_string_lossy().as_ref(),
            sheet_name.as_deref(),
        )
        .map_err(|e| ExecutorError::DataLoading(format!("Failed to read Excel: {e}")))
    })
    .await
}

/// Functional core: validate pipeline IO configuration.
pub fn validate_io_config(io_config: &IoConfig) -> Result<(), ExecutorError> {
    if io_config.input_files().is_empty() {
        return Err(ExecutorError::Configuration(
            "No input files specified".to_string(),
        ));
    }

    // Validate format and every configured input path before executor I/O.
    DataLoadConfig::from_io_config(io_config)?;
    for input_file in io_config.input_files() {
        ensure_tabular_path_supported(input_file)
            .map_err(|error| ExecutorError::UnsupportedFormat(error.to_string()))?;
    }

    Ok(())
}

/// Imperative shell: save DataFrame to file asynchronously with timeout.
#[cfg(not(target_arch = "wasm32"))]
pub async fn save_output_async(
    df: &DataFrame,
    output_file: &str,
    format: Option<&str>,
) -> Result<Exported<()>, ExecutorError> {
    debug_assert!(
        !output_file.trim().is_empty(),
        "output file must not be empty"
    );
    debug_assert_eq!(
        df.width(),
        df.get_column_names().len(),
        "DataFrame width must match columns"
    );

    ensure_tabular_path_supported(output_file)
        .map_err(|error| ExecutorError::UnsupportedFormat(error.to_string()))?;
    let format = resolve_output_format(output_file, format)?;
    ensure_tabular_boundary_supported(&format, TabularFileDirection::Sink)?;
    let output_path = RelativeOutputPath::try_from(output_file)?;

    info!(
        "Saving output to: {} (format: {:?})",
        output_path.display(),
        format
    );

    crate::executor::output_path_policy::validate_default_output_path(&output_path, false)?;

    // Apply timeout to save operation
    timeout(FILE_OPERATION_TIMEOUT, async {
        match format {
            DataFormat::Csv => save_csv_async(df, output_path.clone()).await,
            DataFormat::Parquet => save_parquet_async(df, output_path.clone()).await,
            DataFormat::Json => save_json_async(df, output_path.clone()).await,
            DataFormat::Excel => save_excel_async(df, output_path).await,
            DataFormat::Xml => save_xml_async(df, output_path).await,
            DataFormat::Arrow => save_arrow_async(df, output_path).await,
        }
    })
    .await
    .map_err(|_| ExecutorError::IoError(format!("Timeout saving file: {output_file}")))??;
    Ok(match format {
        DataFormat::Csv => Exported::csv((), CsvFormulaPolicy::Escape),
        _ => Exported::other(()),
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn resolve_output_format(
    output_file: &str,
    format: Option<&str>,
) -> Result<DataFormat, ExecutorError> {
    match format {
        Some(format) => DataFormat::from_config_string(format),
        None => DataFormat::from_extension(output_file).ok_or_else(|| {
            ExecutorError::UnsupportedFormat("Cannot determine output format".to_string())
        }),
    }
}

/// Imperative shell: save DataFrame as CSV asynchronously.
#[cfg(not(target_arch = "wasm32"))]
async fn save_csv_async(df: &DataFrame, path: RelativeOutputPath) -> Result<(), ExecutorError> {
    use tokio::task;

    let dataframe = df.clone();
    task::spawn_blocking(move || {
        let mut write_df = seaglass_dataframe_model::csv_formula::apply_csv_formula_policy(
            &dataframe,
            seaglass_platform_core::download::payload::CsvFormulaPolicy::Escape,
        )
        .map_err(|error| {
            ExecutorError::DataLoading(format!("Failed to apply CSV formula policy: {error}"))
        })?;
        let file = crate::executor::output_path_policy::open_default_output_file(&path, false)
            .map_err(|e| ExecutorError::IoError(format!("Failed to create CSV file: {e}")))?;

        CsvWriter::new(file)
            .include_header(true)
            .finish(&mut write_df)
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to write CSV: {e}")))
    })
    .await
    .map_err(|e| ExecutorError::IoError(format!("Task join error: {e}")))?
}

/// Imperative shell: save DataFrame as Parquet asynchronously.
#[cfg(not(target_arch = "wasm32"))]
async fn save_parquet_async(df: &DataFrame, path: RelativeOutputPath) -> Result<(), ExecutorError> {
    use tokio::task;

    let dataframe = df.clone();
    task::spawn_blocking(move || -> Result<(), ExecutorError> {
        let file = crate::executor::output_path_policy::open_default_output_file(&path, false)
            .map_err(|e| ExecutorError::IoError(format!("Failed to create Parquet file: {e}")))?;

        ParquetWriter::new(file)
            .with_compression(ParquetCompression::Snappy)
            .finish(&mut dataframe.clone())
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to write Parquet: {e}")))?;

        Ok(())
    })
    .await
    .map_err(|e| ExecutorError::IoError(format!("Task join error: {e}")))?
}

/// Imperative shell: save DataFrame as JSON asynchronously.
#[cfg(not(target_arch = "wasm32"))]
async fn save_json_async(df: &DataFrame, path: RelativeOutputPath) -> Result<(), ExecutorError> {
    use tokio::task;

    let dataframe = df.clone();
    task::spawn_blocking(move || {
        let file = crate::executor::output_path_policy::open_default_output_file(&path, false)
            .map_err(|e| ExecutorError::IoError(format!("Failed to create JSON file: {e}")))?;

        JsonWriter::new(file)
            .finish(&mut dataframe.clone())
            .map_err(|e| ExecutorError::DataLoading(format!("Failed to write JSON: {e}")))
    })
    .await
    .map_err(|e| ExecutorError::IoError(format!("Task join error: {e}")))?
}

/// Imperative shell: save native XLSX or BIFF8 XLS asynchronously.
#[cfg(not(target_arch = "wasm32"))]
async fn save_excel_async(df: &DataFrame, path: RelativeOutputPath) -> Result<(), ExecutorError> {
    use crate::executor::data_format::{write_dataframe_to_file, DataFrameWriteTarget};
    use tokio::task;

    let mut dataframe = df.clone();
    let exported = task::spawn_blocking(move || {
        write_dataframe_to_file(&mut dataframe, DataFrameWriteTarget::new(&path, "excel"))
    })
    .await
    .map_err(|e| ExecutorError::IoError(format!("Task join error: {e}")))??;
    debug_assert_eq!(exported.csv_formula_policy, None);
    let () = exported.content;
    Ok(())
}
#[cfg(not(target_arch = "wasm32"))]
async fn save_xml_async(df: &DataFrame, path: RelativeOutputPath) -> Result<(), ExecutorError> {
    use crate::executor::data_format::{write_dataframe_to_file, DataFrameWriteTarget};
    let mut dataframe = df.clone();
    let exported = tokio::task::spawn_blocking(move || {
        write_dataframe_to_file(&mut dataframe, DataFrameWriteTarget::new(&path, "xml"))
    })
    .await
    .map_err(|error| ExecutorError::IoError(format!("Task join error: {error}")))??;
    debug_assert_eq!(exported.csv_formula_policy, None);
    let () = exported.content;
    Ok(())
}

/// Functional core: WASM stub — file saving not supported.
#[cfg(target_arch = "wasm32")]
pub async fn save_output_async(
    _df: &DataFrame,
    output_file: &str,
    _format: Option<&str>,
) -> Result<Exported<()>, ExecutorError> {
    ensure_tabular_path_supported(output_file)
        .map_err(|error| ExecutorError::UnsupportedFormat(error.to_string()))?;
    Err(ExecutorError::UnsupportedFormat(
        "File saving not supported in WASM".to_string(),
    ))
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;

    #[test]
    fn async_preserves_source_plan_rejects_before_io_or_blocking_work() {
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
        let error = plan_async_file_load("missing-source.pr", &config)
            .expect_err("Preserves async source must fail during pure planning");

        assert!(matches!(
            error,
            ExecutorError::UnsupportedFormat(ref message)
                if message == seaglass_data_io::file_formats::PRESERVES_TABULAR_DATA_IO_UNSUPPORTED_REASON
        ));
    }

    #[test]
    fn explicit_invalid_output_format_errors_without_extension_fallback() {
        let error = resolve_output_format("output.csv", Some("bogus"))
            .expect_err("invalid explicit format should fail closed");

        assert!(
            matches!(error, ExecutorError::UnsupportedFormat(ref format) if format == "bogus"),
            "expected explicit unsupported format, got: {error}"
        );
    }

    #[test]
    fn absent_output_format_still_uses_extension_fallback() -> Result<(), String> {
        let format = resolve_output_format("output.csv", None)
            .map_err(|error| format!("extension fallback should parse: {error}"))?;

        assert!(matches!(format, DataFormat::Csv));
        Ok(())
    }

    const TEST_CSV_PATH: &str = "fixtures/input.csv";
    const TEST_EXCEL_SHEET: &str = "Sheet1";
    const TEST_CSV_CONTENT: &str = "name\nAda\nGrace\n";
    const TEST_MALFORMED_JSON_CONTENT: &str = r#"{"name":"Ada""#;
    const EXPECTED_CSV_ROW_COUNT: usize = 2;
    const TEST_NAME_COLUMN: &str = "name";

    fn csv_load_config() -> DataLoadConfig {
        DataLoadConfig {
            format: DataFormat::Csv,
            has_header: true,
            csv_delimiter: b',',
            excel_sheet_name: None,
            json_row_pointer: None,
            json_column_paths: None,
            xml_row_path: None,
            xml_column_paths: None,
        }
    }

    fn json_load_config() -> DataLoadConfig {
        DataLoadConfig {
            format: DataFormat::Json,
            has_header: true,
            csv_delimiter: b',',
            excel_sheet_name: None,
            json_row_pointer: None,
            json_column_paths: None,
            xml_row_path: None,
            xml_column_paths: None,
        }
    }

    #[test]
    fn async_file_load_plan_records_csv_facts() -> Result<(), ExecutorError> {
        let facts = plan_async_file_load(TEST_CSV_PATH, &csv_load_config())?;

        assert_eq!(facts.requested_path, TEST_CSV_PATH);
        assert_eq!(facts.format, DataFormat::Csv);
        assert!(facts.has_header);
        assert_eq!(facts.excel_sheet_name, None);
        assert_eq!(facts.adapter, AsyncFileLoadAdapter::Csv);
        Ok(())
    }

    #[test]
    fn async_file_load_plan_preserves_excel_sheet_fact() -> Result<(), ExecutorError> {
        let config = DataLoadConfig {
            format: DataFormat::Excel,
            has_header: true,
            csv_delimiter: b',',
            excel_sheet_name: Some(TEST_EXCEL_SHEET.to_string()),
            json_row_pointer: None,
            json_column_paths: None,
            xml_row_path: None,
            xml_column_paths: None,
        };
        let facts = plan_async_file_load(TEST_CSV_PATH, &config)?;

        assert_eq!(facts.adapter, AsyncFileLoadAdapter::Excel);
        assert_eq!(facts.excel_sheet_name.as_deref(), Some(TEST_EXCEL_SHEET));
        Ok(())
    }

    #[test]
    fn async_file_load_plan_rejects_empty_input_source() {
        let error = plan_async_file_load(" ", &csv_load_config())
            .expect_err("blank async input source should fail during planning");
        let message = error.to_string();

        assert!(
            message.contains("Async load planning rejected input source"),
            "unexpected error: {message}"
        );
    }

    #[test]
    fn async_file_load_config_accepts_the_arrow_format() {
        let io_config = IoConfig {
            input_format: seaglass_kernel::pipeline::ParsedFileFormat::Arrow,
            ..IoConfig::default()
        };
        let config =
            DataLoadConfig::from_io_config(&io_config).expect("arrow is an accepted file format");

        assert!(matches!(config.format, DataFormat::Arrow));
    }

    #[tokio::test]
    async fn async_csv_load_uses_planned_facts_and_adapter() -> Result<(), ExecutorError> {
        let input = test_async_input_file("planned-csv", ".csv", TEST_CSV_CONTENT);
        let input_path = input.path().to_string_lossy().to_string();
        let policy = FileLoadPolicy::for_input_files(std::slice::from_ref(&input_path));
        let budget = BlockingDataLoadBudget::default_native();

        let dataframe = load_data_from_path_async_with_policy_and_budget(
            &input_path,
            &csv_load_config(),
            &policy,
            &budget,
        )
        .await?;

        assert_eq!(dataframe.height(), EXPECTED_CSV_ROW_COUNT);
        assert!(dataframe
            .column(TEST_NAME_COLUMN)?
            .get(0)?
            .to_string()
            .contains("Ada"));
        Ok(())
    }

    #[tokio::test]
    async fn async_csv_load_refuses_utf16_input() {
        let input = test_async_input_file("utf16-csv", ".csv", "");
        let mut utf16 = vec![0xFF, 0xFE];
        for unit in "id,name\n1,Ada\n".encode_utf16() {
            utf16.extend(unit.to_le_bytes());
        }
        std::fs::write(input.path(), utf16).expect("write UTF-16 fixture");
        let input_path = input.path().to_string_lossy().to_string();
        let policy = FileLoadPolicy::for_input_files(std::slice::from_ref(&input_path));
        let budget = BlockingDataLoadBudget::default_native();

        let error = load_data_from_path_async_with_policy_and_budget(
            &input_path,
            &csv_load_config(),
            &policy,
            &budget,
        )
        .await
        .expect_err("a UTF-16 file is refused");

        assert!(error.to_string().contains("UTF-16"), "{error}");
    }

    #[tokio::test]
    async fn async_csv_load_widens_columns_after_the_type_sample() -> Result<(), ExecutorError> {
        let rows: Vec<String> = (0..150).map(|row| row.to_string()).collect();
        let csv = format!("reading\n{}\nn/a\n", rows.join("\n"));
        let input = test_async_input_file("late-text", ".csv", &csv);
        let input_path = input.path().to_string_lossy().to_string();
        let policy = FileLoadPolicy::for_input_files(std::slice::from_ref(&input_path));
        let budget = BlockingDataLoadBudget::default_native();

        let dataframe = load_data_from_path_async_with_policy_and_budget(
            &input_path,
            &csv_load_config(),
            &policy,
            &budget,
        )
        .await?;

        assert_eq!(dataframe.height(), 151);
        assert_eq!(
            dataframe.column("reading")?.dtype(),
            &polars::prelude::DataType::String
        );
        Ok(())
    }

    #[tokio::test]
    async fn async_csv_load_keeps_zero_padded_identifiers_as_text() -> Result<(), ExecutorError> {
        let input = test_async_input_file("zero-padded", ".csv", "zip\n01234\n90210\n");
        let input_path = input.path().to_string_lossy().to_string();
        let policy = FileLoadPolicy::for_input_files(std::slice::from_ref(&input_path));
        let budget = BlockingDataLoadBudget::default_native();

        let dataframe = load_data_from_path_async_with_policy_and_budget(
            &input_path,
            &csv_load_config(),
            &policy,
            &budget,
        )
        .await?;

        assert_eq!(
            dataframe.column("zip")?.dtype(),
            &polars::prelude::DataType::String
        );
        assert_eq!(dataframe.column("zip")?.str()?.get(0), Some("01234"));
        Ok(())
    }

    #[tokio::test]
    async fn async_multi_input_csv_files_concatenate_in_order() -> Result<(), ExecutorError> {
        let first = test_async_input_file("multi-first", ".csv", "name\nfirst\n");
        let second = test_async_input_file("multi-second", ".csv", "name\nsecond\n");
        let input_files = vec![
            first.path().to_string_lossy().to_string(),
            second.path().to_string_lossy().to_string(),
        ];
        let mut pipeline = crate::schema::Pipeline::new();
        pipeline.io.input = seaglass_kernel::pipeline::InputEndpoint::Files(input_files.clone());
        pipeline.io.input_format = seaglass_kernel::pipeline::ParsedFileFormat::Csv;
        pipeline.io.has_header = true;
        let policy = FileLoadPolicy::for_input_files(&input_files);

        let dataframe = load_input_data_async_with_policy(&pipeline, &policy).await?;

        assert_eq!(dataframe.height(), EXPECTED_CSV_ROW_COUNT);
        let names = dataframe.column(TEST_NAME_COLUMN)?.str()?;
        assert_eq!(names.get(0), Some("first"));
        assert_eq!(names.get(1), Some("second"));
        Ok(())
    }

    #[tokio::test]
    async fn async_missing_file_reports_file_metadata_failure() {
        let root = tempfile::tempdir().expect("async metadata tempdir should be created");
        let missing_path = root.path().join("missing.csv");
        let input_path = missing_path.to_string_lossy().to_string();
        let policy = FileLoadPolicy::new(
            vec![root.path().to_path_buf()],
            super::super::data_loading::DEFAULT_WHOLE_FILE_READ_LIMIT_BYTES,
        );
        let budget = BlockingDataLoadBudget::default_native();

        let error = load_data_from_path_async_with_policy_and_budget(
            &input_path,
            &csv_load_config(),
            &policy,
            &budget,
        )
        .await
        .expect_err("missing file should fail before parser materialization");
        let message = error.to_string();

        assert!(
            message.contains("Failed to canonicalize input path"),
            "unexpected error: {message}"
        );
    }

    #[tokio::test]
    async fn async_denied_path_reports_policy_failure() {
        let approved_root = tempfile::tempdir().expect("approved tempdir should be created");
        let outside_root = tempfile::tempdir().expect("outside tempdir should be created");
        let outside_file = outside_root.path().join("outside.csv");
        std::fs::write(&outside_file, TEST_CSV_CONTENT).expect("outside fixture should write");
        let input_path = outside_file.to_string_lossy().to_string();
        let policy = FileLoadPolicy::new(
            vec![approved_root.path().to_path_buf()],
            super::super::data_loading::DEFAULT_WHOLE_FILE_READ_LIMIT_BYTES,
        );
        let budget = BlockingDataLoadBudget::default_native();

        let error = load_data_from_path_async_with_policy_and_budget(
            &input_path,
            &csv_load_config(),
            &policy,
            &budget,
        )
        .await
        .expect_err("denied source should fail before parser materialization");

        assert!(
            matches!(error, ExecutorError::PathNotApproved { .. }),
            "unexpected error: {error}"
        );
    }

    #[tokio::test]
    async fn async_malformed_json_reports_materialization_failure() {
        let input = test_async_input_file("malformed-json", ".json", TEST_MALFORMED_JSON_CONTENT);
        let input_path = input.path().to_string_lossy().to_string();
        let policy = FileLoadPolicy::for_input_files(std::slice::from_ref(&input_path));
        let budget = BlockingDataLoadBudget::default_native();

        let error = load_data_from_path_async_with_policy_and_budget(
            &input_path,
            &json_load_config(),
            &policy,
            &budget,
        )
        .await
        .expect_err("malformed JSON should fail during materialization");
        let message = error.to_string();

        assert!(
            message.contains("Failed to read JSON"),
            "unexpected error: {message}"
        );
    }

    fn test_async_input_file(
        file_name: &str,
        suffix: &str,
        content: &str,
    ) -> tempfile::NamedTempFile {
        let scratch_root = std::path::Path::new("target/tmp");
        std::fs::create_dir_all(scratch_root)
            .expect("create async loading source scratch directory");
        let file = tempfile::Builder::new()
            .prefix(file_name)
            .suffix(suffix)
            .tempfile_in(scratch_root)
            .expect("create async loading temp file");
        std::fs::write(file.path(), content).expect("write async loading temp file");
        file
    }

    const ONE_MILLISECOND_TIMEOUT: Duration = Duration::from_millis(1);
    const ZERO_PERMITS: u64 = 0;
    const ZERO_TIMEOUT: Duration = Duration::ZERO;
    const ONE_PERMIT: u64 = 1;
    const TEN_MILLISECONDS_TIMEOUT: Duration = Duration::from_millis(10);
    const FIVE_MILLISECONDS_SETTLE: Duration = Duration::from_millis(5);
    const SLOW_TEST_LOAD_DURATION: Duration = Duration::from_millis(75);

    #[test]
    fn blocking_data_load_budget_core_accepts_valid_admission_request() {
        let decision = decide_blocking_data_load_budget(BlockingDataLoadBudgetRequest {
            max_concurrent: ONE_PERMIT,
            permit_timeout: TEN_MILLISECONDS_TIMEOUT,
        });

        assert_eq!(
            decision,
            BlockingDataLoadBudgetDecision::Acquire {
                permit_count: ONE_PERMIT as usize,
                permit_timeout: TEN_MILLISECONDS_TIMEOUT,
            }
        );
    }

    #[test]
    fn blocking_data_load_budget_core_rejects_invalid_request_facts() {
        let no_permits = decide_blocking_data_load_budget(BlockingDataLoadBudgetRequest {
            max_concurrent: ZERO_PERMITS,
            permit_timeout: TEN_MILLISECONDS_TIMEOUT,
        });
        let zero_timeout = decide_blocking_data_load_budget(BlockingDataLoadBudgetRequest {
            max_concurrent: ONE_PERMIT,
            permit_timeout: ZERO_TIMEOUT,
        });

        assert_eq!(no_permits, BlockingDataLoadBudgetDecision::RejectNoPermits);
        assert_eq!(
            zero_timeout,
            BlockingDataLoadBudgetDecision::RejectZeroTimeout
        );
    }

    #[test]
    fn async_file_load_timeout_error_records_continued_work_accounting() {
        let error = async_file_load_timeout_error("input.csv").to_string();

        assert!(
            error.contains("may continue until completion"),
            "timeout must not imply spawned parser cancellation: {error}"
        );
        assert!(
            error.contains("remains counted against the blocking data-loading budget"),
            "timeout must record continued-work accounting: {error}"
        );
        assert!(
            !error.contains("cancelled"),
            "timeout must not claim cancellation that is not guaranteed: {error}"
        );
    }

    #[test]
    fn blocking_data_load_budget_rejects_invalid_configuration() {
        let zero_permits = BlockingDataLoadBudget::new(ZERO_PERMITS, ONE_MILLISECOND_TIMEOUT)
            .expect_err("zero concurrent jobs should fail closed");
        assert!(matches!(zero_permits, ExecutorError::Configuration(_)));

        let invalid_budget = BlockingDataLoadBudget::new(ONE_PERMIT, ZERO_TIMEOUT)
            .expect_err("zero permit timeout should fail closed");
        assert!(matches!(invalid_budget, ExecutorError::Configuration(_)));
    }

    #[tokio::test]
    async fn blocking_data_load_budget_limits_spawned_blocking_jobs() {
        let budget = BlockingDataLoadBudget::new(ONE_PERMIT, TEN_MILLISECONDS_TIMEOUT)
            .expect("valid one-job budget");
        let spawned = Arc::new(AtomicUsize::new(0));

        let first_spawned = spawned.clone();
        let first_budget = budget.clone();
        let first = tokio::spawn(async move {
            spawn_blocking_with_budget(&first_budget, "slow test load", move || {
                first_spawned.fetch_add(1, Ordering::SeqCst);
                thread::sleep(SLOW_TEST_LOAD_DURATION);
                Ok::<_, ExecutorError>(())
            })
            .await
        });

        tokio::time::sleep(FIVE_MILLISECONDS_SETTLE).await;

        let second_spawned = spawned.clone();
        let second = spawn_blocking_with_budget(&budget, "queued test load", move || {
            second_spawned.fetch_add(1, Ordering::SeqCst);
            Ok::<_, ExecutorError>(())
        })
        .await
        .expect_err("second job should hit the permit timeout before spawning");

        assert!(
            second
                .to_string()
                .contains("Blocking data-loading budget exhausted"),
            "unexpected error: {second}"
        );
        assert_eq!(
            spawned.load(Ordering::SeqCst),
            1,
            "budget exhaustion must happen before spawning another blocking job"
        );

        first
            .await
            .expect("first task should join")
            .expect("first blocking job should pass");

        spawn_blocking_with_budget(&budget, "post-release test load", move || {
            spawned.fetch_add(1, Ordering::SeqCst);
            Ok::<_, ExecutorError>(())
        })
        .await
        .expect("permit should be released after blocking work completes");
    }
    #[tokio::test]
    async fn async_excel_sink_writes_real_biff8_and_rejects_nested_values() {
        use calamine::{Data, Reader, Xls};

        std::fs::create_dir_all("target/tmp").unwrap();
        let directory = tempfile::Builder::new().tempdir_in("target/tmp").unwrap();
        let relative_directory = directory
            .path()
            .strip_prefix(std::env::current_dir().unwrap())
            .expect("test directory should be beneath the working directory");
        let output = relative_directory.join("async.xls");
        let output = output.to_string_lossy().into_owned();
        let dataframe = df!("name" => ["Ada"], "score" => [3_i32]).unwrap();
        let exported = save_output_async(&dataframe, &output, Some("excel"))
            .await
            .unwrap();
        assert_eq!(exported.csv_formula_policy, None);
        let bytes = std::fs::read(&output).unwrap();
        assert!(bytes.starts_with(&seaglass_data_io::spreadsheet::XLS_COMPOUND_FILE_SIGNATURE));
        let mut reader = Xls::new(std::io::Cursor::new(bytes)).unwrap();
        let sheet = reader.worksheet_range("Data").unwrap();
        assert_eq!(sheet.get((1, 0)), Some(&Data::String("Ada".to_string())));

        let rejected = relative_directory
            .join("rejected.xls")
            .to_string_lossy()
            .into_owned();
        let nested = DataFrame::new(
            1,
            vec![Series::new("tags".into(), [Series::new("".into(), [1_i32])]).into()],
        )
        .unwrap();

        let error = save_output_async(&nested, &rejected, Some("xls"))
            .await
            .expect_err("nested cells should be rejected");
        assert!(matches!(error, ExecutorError::DataLoading(_)));
        assert!(!std::path::Path::new(&rejected).exists());
        assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 1);
    }

    #[tokio::test]
    async fn async_csv_export_escapes_decoded_formula_before_creating_output() {
        std::fs::create_dir_all("target/tmp").expect("test directory");
        let directory = tempfile::Builder::new()
            .tempdir_in("target/tmp")
            .expect("temporary output directory");
        let cwd = std::env::current_dir().expect("current directory");
        let relative_directory = directory
            .path()
            .strip_prefix(&cwd)
            .unwrap_or(directory.path());
        let output = relative_directory
            .join("result.csv")
            .to_string_lossy()
            .into_owned();
        let dataframe = df!(
            "text" => ["\r=HYPERLINK(\"https://example.invalid\",\"click\")", "benign"],
            "amount" => [-7_i32, 2_i32]
        )
        .expect("fixture");
        let exported = save_output_async(&dataframe, &output, Some("csv"))
            .await
            .expect("CSV export");
        assert_eq!(exported.csv_formula_policy, Some(CsvFormulaPolicy::Escape));
        let decoded = CsvReader::new(std::fs::File::open(&output).expect("published CSV file"))
            .finish()
            .expect("CSV should decode");
        let text = decoded
            .column("text")
            .expect("text")
            .str()
            .expect("strings");
        assert_eq!(
            text.get(0),
            Some("'\r=HYPERLINK(\"https://example.invalid\",\"click\")")
        );
        assert_eq!(text.get(1), Some("benign"));
        assert_eq!(
            decoded
                .column("amount")
                .expect("amount")
                .i64()
                .expect("integers")
                .get(0),
            Some(-7)
        );
    }
}
