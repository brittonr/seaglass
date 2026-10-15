//! Pipeline file loading and validation.
//!
//! All pipeline files use Nickel (.ncl) format.

use super::pipeline::validate_pipeline;
use crate::Pipeline;
use std::path::Path;
use thiserror::Error;
use tracing::debug;

const MAX_CREATED_AT_BYTES: usize = 128;

/// Errors that can occur during pipeline I/O and validation
#[derive(Error, Debug)]
pub enum PipelineIoError {
    #[error("Failed to read pipeline file '{path}': {source}")]
    FileReadError {
        path: String,
        #[source]
        source: std::io::Error,
    },

    #[error("Pipeline validation failed: {0}")]
    ValidationError(String),

    #[error("Invalid pipeline structure: {0}")]
    StructureError(String),
}

/// Imperative shell: verify that input files referenced in the pipeline exist on disk.
/// Skips URL-based inputs. Called after pure validation in `load_and_validate()`.
pub fn verify_input_files_exist(pipeline: &Pipeline) -> Result<(), PipelineIoError> {
    for input_file in &pipeline.io.input_files {
        if input_file.starts_with("http://") || input_file.starts_with("https://") {
            continue;
        }
        let path = Path::new(input_file);
        if !path.exists() {
            return Err(PipelineIoError::ValidationError(format!(
                "Input file doesn't exist: {input_file}"
            )));
        }
    }
    Ok(())
}

/// Imperative shell: load and validate a pipeline from a file.
///
/// Dispatches by extension:
/// - `.ncl` → Nickel evaluation via `seaglass-nickel`
/// - `.toml` → error (unsupported)
/// - Other → error
pub fn load_and_validate(path: &str) -> Result<Pipeline, PipelineIoError> {
    load_and_validate_with_paths(path, &[])
}

/// Load and validate a pipeline file, with additional Nickel import paths.
///
/// The import paths are searched when the Nickel file uses `import`.
/// Pass an empty slice for default behavior (file's parent directory only).
pub fn load_and_validate_with_paths(
    path: &str,
    import_paths: &[std::path::PathBuf],
) -> Result<Pipeline, PipelineIoError> {
    debug_assert!(!path.trim().is_empty(), "pipeline path cannot be empty");
    debug_assert!(import_paths.iter().all(|path| !path.as_os_str().is_empty()));
    let file_path = Path::new(path);

    let pipeline = match file_path.extension().and_then(|e| e.to_str()) {
        Some("ncl") => load_nickel_pipeline_with_paths(file_path, import_paths)?,
        Some("toml") => {
            return Err(PipelineIoError::StructureError(
                "TOML pipelines are no longer supported. Use .ncl (Nickel) files.".to_string(),
            ));
        }
        Some(ext) => {
            return Err(PipelineIoError::StructureError(format!(
                "Unsupported pipeline file extension '.{ext}'. Use .ncl (Nickel) files."
            )));
        }
        None => {
            return Err(PipelineIoError::StructureError(
                "Pipeline file has no extension. Use .ncl (Nickel) files.".to_string(),
            ));
        }
    };

    verify_input_files_exist(&pipeline)?;
    debug!("Pipeline validation complete");
    Ok(pipeline)
}

/// Imperative shell: load a pipeline from a Nickel file with additional import paths.
fn load_nickel_pipeline_with_paths(
    path: &Path,
    import_paths: &[std::path::PathBuf],
) -> Result<Pipeline, PipelineIoError> {
    debug_assert!(!path.as_os_str().is_empty(), "Nickel path cannot be empty");
    debug_assert!(import_paths.iter().all(|path| !path.as_os_str().is_empty()));
    debug!(path = %path.display(), "Loading Nickel pipeline");

    let pipeline: Pipeline = if import_paths.is_empty() {
        seaglass_config_nickel::evaluate_pipeline_file(path)
    } else {
        seaglass_config_nickel::evaluate_pipeline_file_with_paths(path, import_paths)
    }
    .map_err(|e| {
        PipelineIoError::StructureError(format!(
            "Failed to evaluate Nickel pipeline '{}': {e}",
            path.display()
        ))
    })?;

    validate_pipeline(&pipeline).map_err(|e| PipelineIoError::ValidationError(e.to_string()))?;

    debug!(
        nodes = pipeline.pipeline.len(),
        "Nickel pipeline loaded and validated"
    );
    Ok(pipeline)
}

/// Functional core: build a test pipeline schema with an explicit timestamp.
/// Pure — no I/O or clock access.
pub fn build_test_pipeline_schema(created_at: String) -> crate::schema::Pipeline {
    debug_assert!(!created_at.trim().is_empty(), "created_at cannot be empty");
    debug_assert!(created_at.len() <= MAX_CREATED_AT_BYTES);
    let mut pipeline = crate::schema::Pipeline::new();

    pipeline.version = seaglass_types::parsed::SemVer::with_patch(0, 1, 0);
    pipeline.metadata = crate::schema::Metadata {
        created_at,
        description: "Sample test pipeline".to_string(),
        author: "Seaglass Test".to_string(),
        tags: vec!["test".to_string(), "sample".to_string()],
    };

    pipeline.io = crate::schema::IoConfig {
        input_files: vec!["sample.csv".to_string()],
        output_file: Some("output.csv".to_string()),
        input_format: seaglass_types::parsed::ParsedFileFormat::Csv,
        output_format: seaglass_types::parsed::ParsedFileFormat::Csv,
        delimiter: ",".to_string(),
        excel_sheet_name: None,
        has_header: true,
    };

    pipeline.execution = crate::schema::ExecutionConfig {
        parallel: true,
        batch_size_rows: 10000,
        log_level: "info".to_string(),
        cache_enabled: true,
        memory_limit_mb: 1024,
        timeout_secs: 300,
        validate_input: true,
        validate_output: true,
        enable_type_inference: false,
    };

    pipeline.validation = crate::schema::ValidationConfig {
        enabled: true,
        stop_on_error: false,
        max_errors_count: 100,
        max_warnings_count: 1000,
        validate_types: true,
        validate_ranges: true,
        validate_formats: true,
        validate_business_rules: true,
        validate_references: true,
    };

    pipeline.add_node(Some("Input Data".to_string()), Some("file".to_string()));
    if let Some(node) = pipeline.get_node_mut(0) {
        node.id = "node_1".to_string();
        node.position = Some(crate::schema::Position { x: 100.0, y: 100.0 });
        node.transformations = vec![test_transformation(TestTransformationInput {
            type_name: seaglass_types::parsed::TransformationType::UpperCase,
            column_name: "name",
            description: "Convert name to uppercase",
        })];
    }

    pipeline.add_node(
        Some("Transformed Data".to_string()),
        Some("node_1".to_string()),
    );
    if let Some(node) = pipeline.get_node_mut(1) {
        node.id = "node_2".to_string();
        node.position = Some(crate::schema::Position { x: 300.0, y: 100.0 });
        node.transformations = vec![test_transformation(TestTransformationInput {
            type_name: seaglass_types::parsed::TransformationType::Trim,
            column_name: "address",
            description: "Trim whitespace from address",
        })];
    }

    pipeline
}

struct TestTransformationInput<'a> {
    type_name: seaglass_types::parsed::TransformationType,
    column_name: &'a str,
    description: &'a str,
}

fn test_transformation(input: TestTransformationInput<'_>) -> crate::schema::Transformation {
    debug_assert!(!input.column_name.trim().is_empty());
    debug_assert!(!input.description.trim().is_empty());
    crate::schema::Transformation {
        type_name: input.type_name,
        column: input.column_name.to_string(),
        description: input.description.to_string(),
        enabled: true,
        params: None,
        where_clause: None,
        validate: None,
        output_mode: crate::schema::OutputMode::Replace,
        index: 0,
    }
}

/// Functional core: generates a sample pipeline schema with an explicit timestamp.
/// Serializes to Nickel format.
pub fn test_pipeline_schema_at(created_at: String) -> Result<String, String> {
    let pipeline = build_test_pipeline_schema(created_at);
    crate::executor::pipeline_to_nickel(&pipeline)
        .map_err(|e| format!("Failed to serialize test pipeline to Nickel: {e}"))
}
