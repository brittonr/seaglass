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
/// Called after pure validation in `load_and_validate()`.
///
/// A URL is refused here instead of being skipped: file-driven runs read local paths, so a
/// skipped URL reached the executor, which tried to open it as a path, while the receipt's
/// redaction check failed first with `audit receipt contains non-redacted material: raw URL is
/// present`. Remote sources belong in the pipeline's `source_endpoint` provider.
pub fn verify_input_files_exist(pipeline: &Pipeline) -> Result<(), PipelineIoError> {
    for input_file in pipeline.io.input_files() {
        // An empty entry reached `Path::exists()` and failed with the bare
        // `Input file doesn't exist:` message, which names nothing.
        if input_file.is_empty() {
            return Err(PipelineIoError::ValidationError(
                "Input file path must not be empty".to_string(),
            ));
        }
        if input_file.starts_with("http://") || input_file.starts_with("https://") {
            return Err(PipelineIoError::ValidationError(format!(
                "Input file '{input_file}' is a URL; file inputs must be local paths (remote sources use the pipeline's source_endpoint provider)"
            )));
        }
        let path = Path::new(input_file);
        if !path.exists() {
            return Err(PipelineIoError::ValidationError(format!(
                "Input file doesn't exist: {input_file}"
            )));
        }
        // A directory named like the input would otherwise surface as an OS
        // read error (`No such device`), far from the actual mistake.
        if !path.is_file() {
            return Err(PipelineIoError::ValidationError(format!(
                "Input path is not a regular file: {input_file}"
            )));
        }
    }
    Ok(())
}

/// Imperative shell: load and validate a pipeline from a file.
///
/// Dispatches by extension, matching the execution boundary:
/// - `.ncl` → Nickel evaluation via `seaglass-nickel`
/// - `.json` / `.sg` (and other durable interchange formats) → shared
///   pipeline IO loader, then the same structural validation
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
    debug_assert_ne!(path.trim().len(), 0, "pipeline path cannot be empty");
    debug_assert!(import_paths.iter().all(|path| !path.as_os_str().is_empty()));
    let file_path = Path::new(path);

    let pipeline = match file_path.extension().and_then(|e| e.to_str()) {
        // The loader otherwise detects formats case-insensitively through `PipelineFormat`
        // (`.JSON`, `.SG`), so `.NCL` must not be the one spelling that fails.
        Some(extension) if extension.eq_ignore_ascii_case("ncl") => {
            load_nickel_pipeline_with_paths(file_path, import_paths)?
        }
        Some(extension) if extension.eq_ignore_ascii_case("toml") => {
            return Err(PipelineIoError::StructureError(
                "TOML pipelines are no longer supported. Use .ncl (Nickel) files.".to_string(),
            ));
        }
        Some(_)
            if seaglass_pipeline_io::interchange::PipelineFormat::from_extension(path)
                .is_some() =>
        {
            load_interchange_pipeline(file_path, import_paths)?
        }
        Some(ext) => {
            return Err(PipelineIoError::StructureError(format!(
                "Unsupported pipeline file extension '.{ext}'. Use .ncl (Nickel), .json, .sg, .pr, or .prb files."
            )));
        }
        None => {
            return Err(PipelineIoError::StructureError(
                "Pipeline file has no extension. Use .ncl (Nickel), .json, .sg, .pr, or .prb files."
                    .to_string(),
            ));
        }
    };

    verify_input_files_exist(&pipeline)?;
    debug!("Pipeline validation complete");
    Ok(pipeline)
}

/// Imperative shell: load a durable interchange pipeline (`.json`, `.sg`, ...).
///
/// Uses the same loader as execution so `validate` accepts every format the
/// runner accepts, then applies the shared structural validation.
fn load_interchange_pipeline(
    path: &Path,
    import_paths: &[std::path::PathBuf],
) -> Result<Pipeline, PipelineIoError> {
    let pipeline =
        seaglass_pipeline_io::service::load_pipeline_file(path, import_paths).map_err(|error| {
            PipelineIoError::StructureError(format!("Failed to load pipeline: {error}"))
        })?;

    validate_pipeline(&pipeline).map_err(|e| PipelineIoError::ValidationError(e.to_string()))?;
    Ok(pipeline)
}

/// Imperative shell: load a pipeline from a Nickel file with additional import paths.
fn load_nickel_pipeline_with_paths(
    path: &Path,
    import_paths: &[std::path::PathBuf],
) -> Result<Pipeline, PipelineIoError> {
    debug_assert_ne!(path.as_os_str().len(), 0, "Nickel path cannot be empty");
    debug_assert!(import_paths.iter().all(|path| !path.as_os_str().is_empty()));
    debug!(path = %path.display(), "Loading Nickel pipeline");

    let source =
        std::fs::read_to_string(path).map_err(|source| PipelineIoError::FileReadError {
            path: path.display().to_string(),
            source,
        })?;
    let source = source.strip_prefix('\u{feff}').unwrap_or(&source);
    let pipeline: Pipeline =
        seaglass_config_nickel::evaluate_pipeline_strict_source_at_path(source, path, import_paths)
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
    debug_assert_ne!(created_at.trim().len(), 0, "created_at cannot be empty");
    debug_assert!(created_at.len() <= MAX_CREATED_AT_BYTES);
    let mut pipeline = crate::schema::Pipeline::new();

    pipeline.version = seaglass_types::parsed::SemVer::with_patch(0, 1, 0);
    pipeline.metadata = crate::schema::Metadata {
        name: String::new(),
        version: String::new(),
        created_at,
        description: "Sample test pipeline".to_string(),
        author: "Seaglass Test".to_string(),
        tags: vec!["test".to_string(), "sample".to_string()],
    };

    pipeline.io = crate::schema::IoConfig {
        input: seaglass_kernel::pipeline::InputEndpoint::Files(vec!["sample.csv".to_string()]),
        output: seaglass_kernel::pipeline::OutputEndpoint::File("output.csv".to_string()),
        input_format: seaglass_kernel::pipeline::ParsedFileFormat::Csv,
        output_format: seaglass_kernel::pipeline::ParsedFileFormat::Csv,
        delimiter: ",".to_string(),
        excel_sheet_name: None,
        has_header: true,
        parquet_options: None,
        ..Default::default()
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
        rejected_output: None,
        on_failure: seaglass_types::pipeline::config::ValidationFailureMode::Keep,
    };

    pipeline
        .add_node(Some("Input Data".to_string()), Some("file".to_string()))
        .expect("valid test input selector");
    if let Some(node) = pipeline.get_node_mut(0) {
        node.position = Some(crate::schema::Position { x: 100.0, y: 100.0 });
        node.transformations = vec![test_transformation(TestTransformationInput {
            type_name: seaglass_types::parsed::TransformationType::UpperCase,
            column_name: "name",
            description: "Convert name to uppercase",
        })];
    }

    pipeline
        .add_node(
            Some("Transformed Data".to_string()),
            Some("node_1".to_string()),
        )
        .expect("valid test input selector");
    if let Some(node) = pipeline.get_node_mut(1) {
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
    debug_assert_ne!(input.column_name.trim().len(), 0);
    debug_assert_ne!(input.description.trim().len(), 0);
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

/// Evaluate a host-authorized Nickel descriptor file to canonical JSON bytes.
pub fn evaluate_nickel_descriptor_to_json_bytes(path: &std::path::Path) -> Result<Vec<u8>, String> {
    let value = seaglass_config_nickel::evaluate_to_json(path).map_err(|err| err.to_string())?;
    serde_json::to_vec(&value).map_err(|err| err.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pipeline_with_input(input: &str) -> Pipeline {
        let mut pipeline = Pipeline::new();
        pipeline.io.input =
            seaglass_kernel::pipeline::InputEndpoint::Files(vec![input.to_string()]);
        pipeline
    }

    #[test]
    fn a_case_variant_nickel_extension_loads_and_toml_still_refuses() {
        // `new --output p.NCL` writes Nickel (format detection is case-insensitive), but the
        // loader special-cased lowercase `ncl`, so its own output would not load.
        let directory = tempfile::tempdir().expect("tempdir");
        std::fs::write(directory.path().join("in.csv"), "n\n1\n").expect("write input");
        let input = directory.path().join("in.csv");
        std::fs::write(
            directory.path().join("p.NCL"),
            format!(
                r#"{{
                    version = "0.1.0",
                    io = {{ input_files = ["{}"], output_file = "out.csv" }},
                    pipeline = [],
                }}"#,
                input.display()
            ),
        )
        .expect("write pipeline");
        let loaded = load_and_validate(
            directory
                .path()
                .join("p.NCL")
                .to_str()
                .expect("path is UTF-8"),
        )
        .expect("a case-variant Nickel pipeline loads");
        assert_eq!(loaded.pipeline.len(), 0);

        std::fs::write(directory.path().join("p.TOML"), r#"version = "0.1.0""#)
            .expect("write toml");
        let error = load_and_validate(
            directory
                .path()
                .join("p.TOML")
                .to_str()
                .expect("path is UTF-8"),
        )
        .expect_err("TOML is still refused");
        assert!(error
            .to_string()
            .contains("TOML pipelines are no longer supported"));
    }

    #[test]
    fn an_unsupported_pipeline_extension_names_every_supported_format() {
        // The hint listed only `.ncl`, `.json`, and `.sg` after `.pr`/`.prb` became loadable.
        for path in ["pipeline.csv", "pipeline"] {
            let error = load_and_validate(path).expect_err("a non-pipeline path is refused");
            let message = error.to_string();
            for format in [".ncl", ".json", ".sg", ".pr", ".prb"] {
                assert!(message.contains(format), "{path}: {message}");
            }
        }
    }

    #[test]
    fn verify_input_files_rejects_a_directory() {
        let directory = tempfile::tempdir().expect("tempdir");
        let input = directory.path().join("input.csv");
        std::fs::create_dir(&input).expect("create directory input");

        let error = verify_input_files_exist(&pipeline_with_input(&input.display().to_string()))
            .expect_err("directory input must be rejected");
        let message = error.to_string();
        assert!(
            message.contains("Input path is not a regular file"),
            "unexpected error: {message}"
        );
    }

    #[test]
    fn verify_input_files_rejects_a_missing_file() {
        let directory = tempfile::tempdir().expect("tempdir");
        let input = directory.path().join("absent.csv");

        let error = verify_input_files_exist(&pipeline_with_input(&input.display().to_string()))
            .expect_err("missing input must be rejected");
        assert!(error.to_string().contains("Input file doesn't exist"));
    }

    #[test]
    fn verify_input_files_rejects_an_empty_entry() {
        let error = verify_input_files_exist(&pipeline_with_input(""))
            .expect_err("an empty input path must be rejected");
        assert!(
            error
                .to_string()
                .contains("Input file path must not be empty"),
            "{error}"
        );
    }

    #[test]
    fn verify_input_files_rejects_a_url_input() {
        // A skipped URL reached the executor and failed on the receipt redaction check with
        // "audit receipt contains non-redacted material: raw URL is present".
        for input in [
            "https://example.invalid/data.csv",
            "http://example.invalid/data.csv",
        ] {
            let error = verify_input_files_exist(&pipeline_with_input(input))
                .expect_err("a URL input must be refused");
            let message = error.to_string();
            assert!(
                message.contains("is a URL; file inputs must be local paths"),
                "unexpected error: {message}"
            );
        }
    }

    #[test]
    fn verify_input_files_accepts_a_regular_file() {
        let directory = tempfile::tempdir().expect("tempdir");
        let input = directory.path().join("input.csv");
        std::fs::write(&input, "a\n1\n").expect("write input");

        verify_input_files_exist(&pipeline_with_input(&input.display().to_string()))
            .expect("regular file input must pass");
    }
}
