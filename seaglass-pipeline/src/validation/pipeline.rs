//! Pipeline-level validation functions.

use super::error::PipelineValidationError;
use super::node::{validate_nodes, validate_transformations};
use crate::schema::{IoConfig, Node, Pipeline};
use regex::Regex;

// AIDEV-NOTE: Pipeline validation ensures DAG properties and prevents runtime errors
/// Validates the entire pipeline specification
pub fn validate_pipeline(pipeline: &Pipeline) -> Result<(), PipelineValidationError> {
    // Validate version
    validate_version(&pipeline.version.to_string())?;

    // Validate IO configuration
    validate_io_config(&pipeline.io)?;

    // Validate node uniqueness and references
    validate_nodes(&pipeline.pipeline)?;

    // Validate transformations
    validate_transformations(&pipeline.pipeline)?;

    // Check for cycles in the pipeline graph
    check_for_cycles(&pipeline.pipeline)?;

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
    // Validate formats
    let valid_formats = [
        "csv", "excel", "xlsx", "xls", "parquet", "json", "arrow", "xml",
    ];
    if !valid_formats.contains(&io.input_format.as_str()) {
        return Err(PipelineValidationError::InvalidFilePath(format!(
            "Invalid input format: {}",
            io.input_format
        )));
    }
    if !valid_formats.contains(&io.output_format.as_str()) {
        return Err(PipelineValidationError::InvalidFilePath(format!(
            "Invalid output format: {}",
            io.output_format
        )));
    }

    Ok(())
}

/// Checks for cycles in the pipeline graph.
///
/// Delegates to `PipelineDag::has_cycles()` for the actual check.
pub fn check_for_cycles(nodes: &[Node]) -> Result<(), PipelineValidationError> {
    if nodes.is_empty() {
        return Ok(());
    }

    let dag = crate::dag::PipelineDag::from_nodes(nodes);
    if dag.has_cycles() {
        return Err(PipelineValidationError::CyclicDependency);
    }

    Ok(())
}
