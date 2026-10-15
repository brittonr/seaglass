#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_kernel::pipeline::{
    InputSource, NodeSpec, OutputMode, PipelineSpec, TransformationSpec,
};
use seaglass_pipeline::executor::ExecutionOptions;
use seaglass_pipeline::runtime::{
    execute_file, execute_in_memory, FileRuntimeRequest, InMemoryRuntimeRequest, RuntimeColumn,
    RuntimeError, RuntimeExecutionResult, RuntimeFilePolicy, RuntimeTable,
};
use std::path::{Path, PathBuf};
use tempfile::TempDir;

#[path = "support/runtime_fixture.rs"]
mod runtime_fixture;

const CREATED_AT: &str = "2026-04-24T00:00:00Z";
const NAME_COLUMN: &str = "name";
const NODE_ID: &str = "node_1";
const NODE_NAME: &str = "Uppercase Name";
const TRANSFORM_DESCRIPTION: &str = "Uppercase names";
const UPPERCASE_TRANSFORM: &str = "UpperCase";
const TRANSFORM_ORDER: u32 = 0;
const EXPECTED_NAMES: &[&str] = &["ALICE", "BOB"];
const INPUT_CSV: &str = "name\nalice\nbob\n";
const PIPELINE_FILE_NAME: &str = "pipeline.ncl";
const INPUT_FILE_NAME: &str = "input.csv";
const OUTPUT_FILE_NAME: &str = "output.csv";
const MISSING_INPUT_FILE_NAME: &str = "missing.csv";
const MISSING_OUTPUT_FILE_NAME: &str = "missing-output.csv";
const SCRATCH_ROOT: &str = "target/tmp";
const TEMP_DIR_PREFIX: &str = "embedded-runtime-";

fn must_ok<T, E: std::fmt::Display>(result: Result<T, E>, context: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => {
            assert!(false, "{context}: {error}");
            std::process::abort();
        }
    }
}

fn temp_dir() -> TempDir {
    let scratch_root = Path::new(SCRATCH_ROOT);
    must_ok(
        std::fs::create_dir_all(scratch_root),
        "create runtime test scratch directory",
    );
    must_ok(
        tempfile::Builder::new()
            .prefix(TEMP_DIR_PREFIX)
            .tempdir_in(scratch_root),
        "create temporary directory",
    )
}

fn write_text(path: &Path, content: &str) {
    must_ok(std::fs::write(path, content), "write runtime test fixture");
}

fn relative_to_current_dir(path: &Path) -> PathBuf {
    let current_dir = must_ok(std::env::current_dir(), "resolve current directory");
    must_ok(
        path.strip_prefix(current_dir),
        "runtime output should be inside the current directory",
    )
    .to_path_buf()
}

fn fixed_execution_timestamp() -> chrono::DateTime<chrono::Utc> {
    chrono::DateTime::parse_from_rfc3339(CREATED_AT)
        .map(|timestamp| timestamp.with_timezone(&chrono::Utc))
        .expect("runtime fixture timestamp should be valid RFC3339")
}

fn runtime_options() -> ExecutionOptions {
    let mut options = ExecutionOptions::new();
    options.fully_lazy_execution = false;
    options.execution_timestamp = Some(fixed_execution_timestamp());
    options
}

fn uppercase_transform() -> TransformationSpec {
    TransformationSpec {
        type_name: UPPERCASE_TRANSFORM.to_string(),
        column: NAME_COLUMN.to_string(),
        description: TRANSFORM_DESCRIPTION.to_string(),
        enabled: true,
        params: None,
        where_clause: None,
        validate: None,
        output_mode: OutputMode::Replace,
        order: TRANSFORM_ORDER,
    }
}

fn uppercase_spec() -> PipelineSpec {
    let mut spec = PipelineSpec::new(CREATED_AT.to_string());
    spec.pipeline.push(NodeSpec {
        id: NODE_ID.to_string(),
        name: NODE_NAME.to_string(),
        input_source: InputSource::Original,
        join_source: None,
        position: None,
        validations: Vec::new(),
        transformations: vec![uppercase_transform()],
    });
    spec
}

fn sample_table() -> RuntimeTable {
    let column = must_ok(
        RuntimeColumn::text(NAME_COLUMN, ["alice", "bob"]),
        "build runtime fixture column",
    );
    must_ok(
        RuntimeTable::new(vec![column]),
        "build in-memory runtime fixture",
    )
}

fn output_names(result: &RuntimeExecutionResult) -> Vec<String> {
    must_ok(
        result.output.column_display_values(NAME_COLUMN),
        "read output name column",
    )
}

fn expected_names() -> Vec<String> {
    EXPECTED_NAMES
        .iter()
        .map(|name| (*name).to_string())
        .collect()
}

fn assert_expected_names(result: &RuntimeExecutionResult) {
    assert_eq!(output_names(result), expected_names());
    assert_eq!(
        result.metadata.nodes_executed,
        result.pipeline.pipeline.len()
    );
}

fn write_no_input_fixture(dir: &Path) -> PathBuf {
    debug_assert!(dir.is_dir(), "fixture directory must exist");
    debug_assert!(
        !PIPELINE_FILE_NAME.is_empty(),
        "pipeline file name cannot be empty"
    );

    let pipeline_path = dir.join(PIPELINE_FILE_NAME);
    let output_path = dir.join(OUTPUT_FILE_NAME);

    write_text(
        &pipeline_path,
        &format!(
            r#"{{
  io = {{
    has_header = true,
    input_files = [],
    input_format = "csv",
    output_file = "{}",
    output_format = "csv"
  }},
  metadata = {{
    author = "test",
    created_at = "{}",
    description = "runtime missing input test"
  }},
  pipeline = [],
  version = "0.1.0"
}}
"#,
            output_path.display(),
            CREATED_AT,
        ),
    );

    pipeline_path
}

fn write_override_fixture(dir: &Path) -> (PathBuf, PathBuf, PathBuf) {
    debug_assert!(dir.is_dir(), "fixture directory must exist");
    debug_assert!(
        !INPUT_FILE_NAME.is_empty(),
        "input file name cannot be empty"
    );

    let pipeline_path = dir.join(PIPELINE_FILE_NAME);
    let input_path = dir.join(INPUT_FILE_NAME);
    let output_path = dir.join(OUTPUT_FILE_NAME);
    let missing_input = dir.join(MISSING_INPUT_FILE_NAME);
    let missing_output = dir.join(MISSING_OUTPUT_FILE_NAME);

    write_text(&input_path, INPUT_CSV);
    write_text(
        &pipeline_path,
        &format!(
            r#"{{
  io = {{
    has_header = true,
    input_files = ["{}"],
    input_format = "csv",
    output_file = "{}",
    output_format = "csv"
  }},
  metadata = {{
    author = "test",
    created_at = "{}",
    description = "runtime test"
  }},
  pipeline = [
    {{
      id = "{}",
      input_source = "Original",
      name = "{}",
      transformations = [
        {{
          column = "{}",
          description = "{}",
          enabled = true,
          index = {},
          params = {{}},
          type = "{}"
        }}
      ],
      validations = []
    }}
  ],
  version = "0.1.0"
}}
"#,
            missing_input.display(),
            missing_output.display(),
            CREATED_AT,
            NODE_ID,
            NODE_NAME,
            NAME_COLUMN,
            TRANSFORM_DESCRIPTION,
            TRANSFORM_ORDER,
            UPPERCASE_TRANSFORM,
        ),
    );

    (pipeline_path, input_path, output_path)
}

#[test]
fn embedded_runtime_in_memory_executes_pipeline_spec() {
    let result = must_ok(
        execute_in_memory(InMemoryRuntimeRequest {
            pipeline: uppercase_spec(),
            input: sample_table(),
            options: runtime_options(),
        }),
        "in-memory runtime execution should pass",
    );

    assert_expected_names(&result);
}

#[test]
fn embedded_runtime_in_memory_rejects_invalid_spec() {
    let mut spec = uppercase_spec();
    spec.pipeline.push(NodeSpec {
        id: NODE_ID.to_string(),
        name: "duplicate".to_string(),
        input_source: InputSource::Original,
        join_source: None,
        position: None,
        validations: Vec::new(),
        transformations: Vec::new(),
    });

    let result = execute_in_memory(InMemoryRuntimeRequest {
        pipeline: spec,
        input: sample_table(),
        options: runtime_options(),
    });

    assert!(result.is_err(), "duplicate node ids should be rejected");
}

#[test]
fn embedded_runtime_file_applies_overrides_and_executes() {
    let dir = temp_dir();
    let (pipeline_path, input_path, output_path) = write_override_fixture(dir.path());

    let output_override = relative_to_current_dir(&output_path);
    let result = must_ok(
        execute_file(FileRuntimeRequest {
            pipeline_path,
            import_paths: Vec::new(),
            input_path_override: Some(input_path.clone()),
            output_path_override: Some(output_override.clone()),
            options: runtime_options(),
            file_policy: RuntimeFilePolicy::new(),
        }),
        "file-driven runtime execution should pass",
    );

    assert_expected_names(&result);
    let input_path_text = input_path.display().to_string();
    let output_path_text = output_override.display().to_string();
    assert_eq!(result.pipeline.io.input_files, vec![input_path_text]);
    assert_eq!(
        result.pipeline.io.output_file.as_deref(),
        Some(output_path_text.as_str())
    );
}

#[test]
fn runtime_contract_templates_execute_generated_uppercase_inputs() {
    for format in ["ncl", "json"] {
        let fixture = runtime_fixture::UppercaseFixture::new(format);
        let result = must_ok(
            execute_file(FileRuntimeRequest {
                pipeline_path: fixture.pipeline_path.clone(),
                import_paths: Vec::new(),
                input_path_override: None,
                output_path_override: None,
                options: runtime_options(),
                file_policy: RuntimeFilePolicy::new(),
            }),
            "generated runtime contract fixture should execute",
        );
        let expected = fixture.expected_names();
        assert_eq!(
            result.output.row_count(),
            u32::try_from(fixture.input_names.len())
                .expect("generated fixture row count fits u32"),
        );
        assert_eq!(output_names(&result), expected);
        assert_eq!(result.metadata.nodes_executed, 1);
        let csv = must_ok(
            std::fs::read_to_string(&fixture.output_path),
            "runtime output CSV should be written",
        );
        let mut rows = csv.lines();
        assert_eq!(rows.next(), Some(NAME_COLUMN));
        assert_eq!(rows.collect::<Vec<_>>(), expected);
        assert!(expected.iter().all(|name| !name.bytes().any(|byte| byte.is_ascii_lowercase())));
    }
}

#[test]
fn embedded_runtime_file_reports_structured_missing_input_error() -> Result<(), String> {
    let dir = temp_dir();
    let pipeline_path = write_no_input_fixture(dir.path());

    let result = execute_file(FileRuntimeRequest {
        pipeline_path,
        import_paths: Vec::new(),
        input_path_override: None,
        output_path_override: None,
        options: runtime_options(),
        file_policy: RuntimeFilePolicy::new(),
    });

    match result {
        Err(RuntimeError::PipelineValidationWithReceipt { receipt, .. }) => {
            assert!(!receipt.failed_phase.is_empty());
            assert_eq!(receipt.failed_phase, "validation");
            Ok(())
        }
        Err(other) => Err(format!(
            "expected PipelineValidationWithReceipt, got {other:?}"
        )),
        Ok(_) => Err("missing input should fail".to_string()),
    }
}

#[test]
fn embedded_runtime_file_rejects_missing_input_without_override() -> Result<(), String> {
    let dir = temp_dir();
    let (pipeline_path, _input_path, output_path) = write_override_fixture(dir.path());

    let result = execute_file(FileRuntimeRequest {
        pipeline_path,
        import_paths: Vec::new(),
        input_path_override: None,
        output_path_override: Some(output_path),
        options: runtime_options(),
        file_policy: RuntimeFilePolicy::new(),
    });

    let reason = match result {
        Err(RuntimeError::PipelineValidation { reason })
        | Err(RuntimeError::PipelineValidationWithReceipt { reason, .. }) => reason,
        Err(other) => return Err(format!("expected PipelineValidation, got {other:?}")),
        Ok(_) => return Err("missing configured input should fail".to_string()),
    };
    let reason_lowercase = reason.to_ascii_lowercase();
    debug_assert!(!reason_lowercase.is_empty(), "error reason cannot be empty");
    assert!(
        reason_lowercase.contains("input"),
        "missing configured input error should mention input: {reason}"
    );
    Ok(())
}
