//! Pipeline-level validation functions.

use super::error::PipelineValidationError;
use super::node::{validate_nodes_with_extra_sources, validate_transformations};
use crate::schema::{IoConfig, Node, Pipeline};
use crate::InputSource;
use regex::Regex;

/// Validates the entire pipeline specification
pub fn validate_pipeline(pipeline: &Pipeline) -> Result<(), PipelineValidationError> {
    // Validate version
    validate_version(&pipeline.version.to_string())?;

    // Validate IO configuration
    validate_io_config(&pipeline.io)?;

    // A category toggle switched off cannot be mapped to node rules; the executor refuses it
    // too, so the load must as well.
    if let Some(field) = pipeline.validation.unsupported_category_toggle() {
        return Err(PipelineValidationError::UnsupportedValidationPolicy {
            field: field.to_string(),
            reason: "category-specific validation toggles are not mapped to node rules".to_string(),
        });
    }

    // The rejected-rows sink opens a file too, so refuse a path the run would refuse.
    if let Some(rejected) = pipeline.validation.rejected_output.as_deref() {
        validate_rejected_output_path(rejected)?;
    }

    // Validate node uniqueness and references (named source_endpoints are valid source aliases)
    let extra_sources: Vec<String> = pipeline.io.source_endpoints().keys().cloned().collect();
    validate_nodes_with_extra_sources(&pipeline.pipeline, &extra_sources)?;

    // Validate transformations
    validate_transformations(&pipeline.pipeline)?;

    // Check for cycles in the pipeline graph
    check_for_cycles(&pipeline.pipeline)?;

    Ok(())
}

/// Refuse a rejected-rows path the publication step would refuse later.
fn validate_rejected_output_path(path: &str) -> Result<(), PipelineValidationError> {
    if path.trim().is_empty() {
        return Err(PipelineValidationError::InvalidFilePath(
            "validation.rejected_output must not be blank".to_string(),
        ));
    }
    // Same authority the sink uses, so validate and run agree on relative paths.
    crate::executor::output_path_policy::RelativeOutputPath::try_from(path).map_err(|error| {
        PipelineValidationError::InvalidFilePath(format!("validation.rejected_output: {error}"))
    })?;
    let extension = std::path::Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase);
    if !matches!(
        extension.as_deref(),
        Some("csv" | "json" | "parquet" | "arrow" | "ipc" | "feather" | "xlsx" | "xls")
    ) {
        return Err(PipelineValidationError::InvalidFilePath(
            "validation.rejected_output needs a .csv, .json, .parquet, .arrow, .ipc, .feather, .xlsx, or .xls extension".to_string(),
        ));
    }
    Ok(())
}

/// Validates the pipeline version
pub fn validate_version(version: &str) -> Result<(), PipelineValidationError> {
    // Simple semantic version check
    let semver_regex = Regex::new(r"^\d+\.\d+(\.\d+)?$").map_err(|error| {
        PipelineValidationError::InvalidPattern(format!(
            "failed to initialize semantic version regex: {error}"
        ))
    })?;
    if !semver_regex.is_match(version) {
        return Err(PipelineValidationError::InvalidVersion(version.to_string()));
    }
    Ok(())
}

/// Validates IO configuration (pure structural validation — no filesystem access).
/// Filesystem existence checks are performed separately in `verify_input_files_exist()`.
pub fn validate_io_config(io: &IoConfig) -> Result<(), PipelineValidationError> {
    // Arrow IPC is native-only: the readers and writers refuse it in the web build.
    let valid_formats = [
        "csv", "excel", "xlsx", "xls", "parquet", "json", "xml", "arrow",
    ];
    let unsupported_reason = |_format: &str| "";
    if !valid_formats.contains(&io.input_format.as_str()) {
        return Err(PipelineValidationError::InvalidFilePath(format!(
            "Invalid input format: {}{}",
            io.input_format,
            unsupported_reason(io.input_format.as_str())
        )));
    }
    if !valid_formats.contains(&io.output_format.as_str()) {
        return Err(PipelineValidationError::InvalidFilePath(format!(
            "Invalid output format: {}{}",
            io.output_format,
            unsupported_reason(io.output_format.as_str())
        )));
    }
    if (!io.input_files().is_empty() && io.input_format.as_str() == "csv")
        || (io.output_file().is_some() && io.output_format.as_str() == "csv")
    {
        if let Err(error) = crate::executor::data_loading::pipeline_csv_delimiter(&io.delimiter) {
            // The delimiter parser's message already reads `Invalid delimiter: '...'`; the
            // variant names the field, so a delimiter typo is not reported as a file path.
            let reason = match error {
                crate::executor::ExecutorError::UnsupportedFormat(reason) => reason,
                other => other.to_string(),
            };
            let reason = reason
                .strip_prefix("CSV delimiter: ")
                .unwrap_or(reason.as_str())
                .to_string();
            return Err(PipelineValidationError::InvalidDelimiter(reason));
        }
    }
    // JSON/XML row and column selectors are a static pair: half of one, or one named beside a
    // different input format, failed only when the run read the file (exit 4).
    crate::executor::data_loading::validate_structured_selectors(
        io.input_format.as_str(),
        io.json_row_pointer.is_some(),
        io.json_column_paths.is_some(),
        io.xml_row_path.is_some(),
        io.xml_column_paths.is_some(),
    )
    .map_err(|error| {
        let reason = match error {
            crate::executor::ExecutorError::Configuration(reason) => reason,
            other => other.to_string(),
        };
        PipelineValidationError::InvalidStructuredSelector(reason)
    })?;
    // Selector syntax is static too, so a relative XML row path or a bare JSON column path
    // fails `validate` (exit 3) instead of the run's first read (exit 4).
    crate::executor::data_loading::validate_selector_syntax(io).map_err(|error| {
        let reason = match error {
            crate::executor::ExecutorError::Configuration(reason) => reason,
            other => other.to_string(),
        };
        PipelineValidationError::InvalidStructuredSelector(reason)
    })?;
    if matches!(io.output_format.as_str(), "excel" | "xlsx" | "xls") {
        if let Some(name) = io
            .excel_sheet_name
            .as_deref()
            .filter(|name| !name.is_empty())
        {
            seaglass_data_io::sink::validate_worksheet_name(name)
                .map_err(PipelineValidationError::InvalidSheetName)?;
        }
    }
    // The same field selects an input worksheet, so an impossible worksheet name would
    // reach the reader as a missing-sheet failure (exit 4). A syntactically valid name that
    // the workbook does not contain remains an execution-time failure.
    if matches!(io.input_format.as_str(), "excel" | "xlsx" | "xls") {
        if let Some(name) = io
            .excel_sheet_name
            .as_deref()
            .filter(|name| !name.is_empty())
        {
            seaglass_data_io::sink::validate_worksheet_name(name)
                .map_err(PipelineValidationError::InvalidSheetName)?;
        }
    }
    // Every Excel spelling (`excel`, `xlsx`, `xls`) selects the same sink, which writes
    // `.xls` as BIFF8 and `.xlsx` as OOXML. Any other extension (`xlsm`, none) otherwise
    // reached the sink as an execution error.
    if let Some(output_file) = io.output_file().filter(|path| !path.trim().is_empty()) {
        let extension = std::path::Path::new(output_file)
            .extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_ascii_lowercase);
        let requested = io.output_format.as_str().trim().to_ascii_lowercase();
        if matches!(requested.as_str(), "excel" | "xlsx" | "xls")
            && !matches!(extension.as_deref(), Some("xls" | "xlsx"))
        {
            return Err(PipelineValidationError::InvalidFilePath(
                "Excel xlsx sink requires a .xlsx output path".to_string(),
            ));
        }
    }
    // A JSON or XML document is plain text, so the CSV reader would accept it as one
    // column; refuse the mismatch while the pipeline loads, before any path is opened.
    // The selector rules run first so a selector/format contradiction reports the
    // selector it names.
    if io.input_format.as_str() == "csv" {
        for input_file in io.input_files() {
            let remedy = match std::path::Path::new(input_file)
                .extension()
                .and_then(std::ffi::OsStr::to_str)
                .map(str::to_ascii_lowercase)
                .as_deref()
            {
                Some("json" | "jsonl" | "ndjson") => Some(
                    "a JSON document; set input_format = \"json\" (rename the file if it \
                     really holds CSV rows)",
                ),
                Some("xml") => Some(
                    "XML; set input_format = \"xml\" and configure xml_row_path and \
                     xml_column_paths (rename the file if it really holds CSV rows)",
                ),
                _ => None,
            };
            if let Some(remedy) = remedy {
                return Err(PipelineValidationError::InvalidFilePath(format!(
                    "CSV input '{input_file}' is {remedy}"
                )));
            }
        }
    }

    Ok(())
}

/// Checks for cycles in the pipeline graph.
///
/// Delegates to `PipelineDag::has_cycles()` for the actual check, after refusing a node that
/// reads itself: the graph keeps that self edge, and the admitted execution plan drops it, so
/// the cycle check alone missed it.
pub fn check_for_cycles(nodes: &[Node]) -> Result<(), PipelineValidationError> {
    if nodes.is_empty() {
        return Ok(());
    }

    if nodes.iter().any(node_reads_itself) {
        return Err(PipelineValidationError::CyclicDependency);
    }

    let dag = crate::dag::PipelineDag::from_nodes(nodes);
    if dag.has_cycles() {
        return Err(PipelineValidationError::CyclicDependency);
    }

    Ok(())
}

fn node_reads_itself(node: &Node) -> bool {
    let reads_self = |source: Option<&str>| source == Some(node.id.as_str());
    reads_self(node.input_source.get_node_id())
        || (node.has_enabled_join()
            && reads_self(node.join_source.as_ref().and_then(InputSource::get_node_id)))
}
