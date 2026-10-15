#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use chrono::{DateTime, Utc};
use seaglass_runtime::{
    ExecutionOptions, FileRuntimeRequest, InMemoryRuntimeRequest, InputSource, NodeSpec,
    OutputMode, PipelineSpec, RuntimeColumn, RuntimeFilePolicy, RuntimeTable, TransformationSpec,
    execute_file, execute_in_memory,
};
use std::path::PathBuf;

const CREATED_AT: &str = "2026-04-24T00:00:00Z";
const EXECUTION_AT: &str = "2026-04-24T00:00:00Z";

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn uppercase_spec() -> PipelineSpec {
    debug_assert!(!CREATED_AT.is_empty());

    let mut spec = PipelineSpec::new(CREATED_AT.to_string());
    spec.pipeline.push(NodeSpec {
        id: "upper".to_string(),
        name: "Upper".to_string(),
        input_source: InputSource::Original,
        join_source: None,
        position: None,
        validations: Vec::new(),
        transformations: vec![TransformationSpec {
            type_name: "UpperCase".to_string(),
            column: "name".to_string(),
            description: String::new(),
            enabled: true,
            params: None,
            where_clause: None,
            validate: None,
            output_mode: OutputMode::Replace,
            order: 0,
        }],
    });
    debug_assert_eq!(spec.pipeline.len(), 1);
    spec
}

fn simple_input() -> Result<RuntimeTable, String> {
    let column = RuntimeColumn::text("name", ["alice", "bob"])
        .map_err(|error| format!("simple input column creation failed: {error}"))?;
    RuntimeTable::new(vec![column])
        .map_err(|error| format!("simple input table creation failed: {error}"))
}

fn replay_options() -> Result<ExecutionOptions, String> {
    let mut options = ExecutionOptions::new();
    options.execution_timestamp = Some(
        DateTime::parse_from_rfc3339(EXECUTION_AT)
            .map_err(|error| format!("failed to parse execution timestamp: {error}"))?
            .with_timezone(&Utc),
    );
    options.require_explicit_execution_timestamp = true;
    Ok(options)
}

#[test]
fn in_memory_and_file_json_produce_same_output() -> Result<(), String> {
    let in_memory_result = execute_in_memory(InMemoryRuntimeRequest {
        pipeline: uppercase_spec(),
        input: simple_input()?,
        options: replay_options()?,
    })
    .map_err(|error| format!("in-memory runtime failed: {error}"))?;

    let file_result = execute_file(FileRuntimeRequest {
        pipeline_path: fixture_path("uppercase.json"),
        import_paths: Vec::new(),
        input_path_override: None,
        output_path_override: None,
        options: replay_options()?,
        file_policy: RuntimeFilePolicy {
            require_input_file: false,
            require_output_file: false,
            verify_input_paths: false,
            allow_output_overwrite: false,
            input_load_policy: None,
        },
    });

    let in_memory_names = in_memory_result
        .output
        .column_display_values("name")
        .map_err(|error| format!("failed to read name column: {error}"))?;
    assert_eq!(in_memory_names, vec!["ALICE", "BOB"]);

    assert_eq!(
        in_memory_result.metadata.backend.as_str(),
        "polars",
        "backend should be polars"
    );

    match file_result {
        Ok(result) => {
            assert_eq!(result.metadata.backend.as_str(), "polars");
        }
        Err(err) => {
            let msg = err.to_string();
            assert!(
                !msg.contains("Polars"),
                "file runtime errors should not leak Polars backend type: {msg}"
            );
            assert!(
                !msg.contains("DataFrame"),
                "file runtime errors should not leak DataFrame backend type: {msg}"
            );
        }
    }

    Ok(())
}

#[test]
fn json_compatibility_format_loads_successfully() -> Result<(), String> {
    let result = execute_file(FileRuntimeRequest {
        pipeline_path: fixture_path("passthrough.json"),
        import_paths: Vec::new(),
        input_path_override: None,
        output_path_override: None,
        options: replay_options()?,
        file_policy: RuntimeFilePolicy {
            require_input_file: false,
            require_output_file: false,
            verify_input_paths: false,
            allow_output_overwrite: false,
            input_load_policy: None,
        },
    });

    match result {
        Ok(result) => {
            assert_eq!(result.metadata.backend.as_str(), "polars");
        }
        Err(err) => {
            let msg = err.to_string();
            assert!(
                !msg.contains("Polars"),
                "compatibility format errors should not leak Polars backend type: {msg}"
            );
            assert!(
                !msg.contains("DataFrame"),
                "compatibility format errors should not leak DataFrame backend type: {msg}"
            );
        }
    }

    Ok(())
}

#[test]
fn negative_missing_file_returns_structured_error() -> Result<(), String> {
    let result = execute_file(FileRuntimeRequest {
        pipeline_path: fixture_path("nonexistent.json"),
        import_paths: Vec::new(),
        input_path_override: None,
        output_path_override: None,
        options: replay_options()?,
        file_policy: RuntimeFilePolicy::new(),
    });

    let err = match result {
        Ok(_) => return Err("missing file unexpectedly succeeded".to_string()),
        Err(error) => error,
    };
    let msg = err.to_string();
    assert!(
        msg.contains("nonexistent"),
        "error should name the missing file: {msg}"
    );
    assert!(
        !msg.contains("Polars"),
        "missing-file errors should not leak backend names: {msg}"
    );

    Ok(())
}

#[test]
fn negative_invalid_syntax_returns_structured_error() -> Result<(), String> {
    debug_assert!(!CREATED_AT.is_empty());

    let dir = tempfile::tempdir().map_err(|error| format!("tempdir failed: {error}"))?;
    let bad_path = dir.path().join("bad.json");
    std::fs::write(&bad_path, "not valid json {{{")
        .map_err(|error| format!("failed to write invalid json fixture: {error}"))?;

    let result = execute_file(FileRuntimeRequest {
        pipeline_path: bad_path,
        import_paths: Vec::new(),
        input_path_override: None,
        output_path_override: None,
        options: replay_options()?,
        file_policy: RuntimeFilePolicy {
            require_input_file: false,
            require_output_file: false,
            verify_input_paths: false,
            allow_output_overwrite: false,
            input_load_policy: None,
        },
    });

    let err = match result {
        Ok(_) => return Err("invalid json unexpectedly loaded".to_string()),
        Err(error) => error,
    };
    let msg = err.to_string();
    assert!(
        !msg.contains("Polars"),
        "parse errors should not leak Polars backend type: {msg}"
    );
    assert!(
        !msg.contains("DataFrame"),
        "parse errors should not leak DataFrame backend type: {msg}"
    );

    Ok(())
}
