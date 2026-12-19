const INPUT_FILE_NAME: &str = "input.csv";
const OUTPUT_FILE_NAME: &str = "output.csv";
const EMBEDDED_OUTPUT_FILE_NAME: &str = "embedded-output.csv";
const EMBEDDED_OUTPUT_ROOT: &str = ".seaglass-test-tmp/seaglass-cli-embedded-runtime";
const CONFIGURED_INPUT_FILE_NAME: &str = "configured-missing.csv";
const CONFIGURED_OUTPUT_FILE_NAME: &str = "configured-output.csv";
const OVERRIDE_OUTPUT_FILE_NAME: &str = "override-output.csv";
const NODE_ID: &str = "node_1";
const NAME_COLUMN: &str = "name";
const UPPERCASE_TRANSFORM: &str = "UpperCase";
const HEADER_LINE_COUNT: usize = 1;
const VALIDATION_NAME: &str = "name_present";
const VALIDATION_EXPRESSION: &str = "name IS NOT NULL AND name != ''";
const VALIDATION_ERROR: &str = "Name is required";
const EMBEDDED_RUNTIME_TIMESTAMP: &str = "2026-05-05T00:00:00Z";

fn embedded_runtime_options() -> seaglass_runtime::ExecutionOptions {
    let mut options = seaglass_runtime::ExecutionOptions::new();
    let timestamp = must_ok(
        chrono::DateTime::parse_from_rfc3339(EMBEDDED_RUNTIME_TIMESTAMP),
        "parse embedded runtime timestamp",
    )
    .with_timezone(&chrono::Utc);
    options.execution_timestamp = Some(timestamp);
    options
}

fn output_names(result: &seaglass_runtime::RuntimeExecutionResult) -> Vec<String> {
    must_ok(
        result.output.column_display_values(NAME_COLUMN),
        "read runtime output name column",
    )
}

fn project_relative_path(path: &std::path::Path) -> std::path::PathBuf {
    path.strip_prefix(project_root())
        .map(std::path::Path::to_path_buf)
        .unwrap_or_else(|_| path.to_path_buf())
}

fn current_dir() -> std::path::PathBuf {
    must_ok(std::env::current_dir(), "read runtime parity current dir")
}

fn current_dir_relative_path(path: &std::path::Path) -> std::path::PathBuf {
    path.strip_prefix(current_dir())
        .map(std::path::Path::to_path_buf)
        .unwrap_or_else(|_| path.to_path_buf())
}

fn embedded_temp_dir() -> tempfile::TempDir {
    let root = current_dir().join(EMBEDDED_OUTPUT_ROOT);
    must_ok(
        std::fs::create_dir_all(&root),
        "create embedded runtime output root",
    );
    must_ok(
        tempfile::Builder::new().prefix("case-").tempdir_in(root),
        "create embedded runtime output directory",
    )
}

fn csv_names(content: &str) -> Vec<String> {
    content
        .lines()
        .skip(HEADER_LINE_COUNT)
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

fn parity_node() -> NodeConfig {
    NodeConfig::single(
        NODE_ID,
        TransformConfig::simple(UPPERCASE_TRANSFORM, NAME_COLUMN),
    )
}

fn parity_validation_node() -> NodeConfig {
    parity_node().with_validations(vec![ValidationBlock::warn(
        VALIDATION_NAME,
        VALIDATION_EXPRESSION,
        VALIDATION_ERROR,
    )])
}

fn parity_pipeline(
    dir: &std::path::Path,
) -> (std::path::PathBuf, std::path::PathBuf, std::path::PathBuf) {
    let input = create_csv(dir, INPUT_FILE_NAME, &basic_uppercase_input_csv());
    let output = dir.join(OUTPUT_FILE_NAME);
    let config = PipelineConfig::csv_single(&input, &output, parity_node());
    let pipeline = create_pipeline(dir, &config);
    (pipeline, input, output)
}

#[test]
fn cli_runtime_parity_matches_embedded_runtime() {
    let dir = temp_dir();
    let (pipeline, input, output) = parity_pipeline(dir.path());
    let embedded_dir = embedded_temp_dir();
    let embedded_output = embedded_dir.path().join(EMBEDDED_OUTPUT_FILE_NAME);
    let embedded_output_arg = current_dir_relative_path(&embedded_output);
    let cli_output_arg = project_relative_path(&output);

    let runtime_result = must_ok(
        seaglass_runtime::execute_file(seaglass_runtime::FileRuntimeRequest {
            rejected_output_override: None,
            on_failure_override: None,
            pipeline_path: pipeline.clone(),
            import_paths: Vec::new(),
            input_path_override: Some(input.clone()),
            output_path_override: Some(embedded_output_arg),
            options: embedded_runtime_options(),
            file_policy: seaglass_runtime::RuntimeFilePolicy::new(),
        }),
        "execute embedded runtime for parity fixture",
    );
    let runtime_names = output_names(&runtime_result);
    assert!(
        embedded_output.exists(),
        "embedded runtime should publish its configured output"
    );

    let cli_output = cli()
        .args([
            "-p",
            pipeline.utf8_or_abort("pipeline path should be UTF-8"),
            "-i",
            input.utf8_or_abort("input path should be UTF-8"),
            "-o",
            cli_output_arg.utf8_or_abort("output path should be UTF-8"),
        ])
        .output_or_abort("run CLI parity fixture");

    let stdout = String::from_utf8_lossy(&cli_output.stdout);
    let stderr = String::from_utf8_lossy(&cli_output.stderr);
    assert!(
        cli_output.status.success(),
        "CLI parity fixture should succeed\nstdout={stdout}\nstderr={stderr}"
    );

    let cli_names = csv_names(&read_text(&output, "read CLI output fixture"));
    assert_eq!(runtime_names, basic_uppercase_expected_output_texts());
    assert_eq!(cli_names, runtime_names);
}

#[test]
fn cli_runtime_parity_applies_file_overrides() {
    let dir = temp_dir();
    let configured_input = dir.path().join(CONFIGURED_INPUT_FILE_NAME);
    let configured_output = dir.path().join(CONFIGURED_OUTPUT_FILE_NAME);
    let input = create_csv(dir.path(), INPUT_FILE_NAME, &basic_uppercase_input_csv());
    let output = dir.path().join(OVERRIDE_OUTPUT_FILE_NAME);
    let embedded_dir = embedded_temp_dir();
    let embedded_output = embedded_dir.path().join(EMBEDDED_OUTPUT_FILE_NAME);
    let embedded_output_arg = current_dir_relative_path(&embedded_output);
    let cli_output_arg = project_relative_path(&output);
    let config = PipelineConfig::csv_single(&configured_input, &configured_output, parity_node());
    let pipeline = create_pipeline(dir.path(), &config);

    let runtime_result = must_ok(
        seaglass_runtime::execute_file(seaglass_runtime::FileRuntimeRequest {
            rejected_output_override: None,
            on_failure_override: None,
            pipeline_path: pipeline.clone(),
            import_paths: Vec::new(),
            input_path_override: Some(input.clone()),
            output_path_override: Some(embedded_output_arg),
            options: embedded_runtime_options(),
            file_policy: seaglass_runtime::RuntimeFilePolicy::new(),
        }),
        "execute embedded runtime override parity fixture",
    );
    let runtime_names = output_names(&runtime_result);
    assert!(
        embedded_output.exists(),
        "embedded runtime should publish its override output"
    );
    assert!(
        !output.exists(),
        "embedded runtime should not write the separate CLI output fixture"
    );

    let cli_output = cli()
        .args([
            "-p",
            pipeline.utf8_or_abort("pipeline path should be UTF-8"),
            "-i",
            input.utf8_or_abort("input path should be UTF-8"),
            "-o",
            cli_output_arg.utf8_or_abort("output path should be UTF-8"),
        ])
        .output_or_abort("run CLI override parity fixture");

    let stdout = String::from_utf8_lossy(&cli_output.stdout);
    let stderr = String::from_utf8_lossy(&cli_output.stderr);
    assert!(
        cli_output.status.success(),
        "CLI override parity fixture should succeed\nstdout={stdout}\nstderr={stderr}"
    );

    let cli_names = csv_names(&read_text(&output, "read CLI override output fixture"));
    assert_eq!(runtime_names, basic_uppercase_expected_output_texts());
    assert_eq!(cli_names, runtime_names);
    assert!(
        !configured_output.exists(),
        "configured output should not be written when override is supplied"
    );
}

#[test]
fn cli_runtime_parity_matches_embedded_runtime_with_validation() {
    let dir = temp_dir();
    let input = create_csv(dir.path(), INPUT_FILE_NAME, &basic_uppercase_input_csv());
    let output = dir.path().join(OUTPUT_FILE_NAME);
    let embedded_dir = embedded_temp_dir();
    let embedded_output = embedded_dir.path().join(EMBEDDED_OUTPUT_FILE_NAME);
    let embedded_output_arg = current_dir_relative_path(&embedded_output);
    let cli_output_arg = project_relative_path(&output);
    let config = PipelineConfig::csv_single(&input, &output, parity_validation_node());
    let pipeline = create_pipeline(dir.path(), &config);

    let runtime_result = must_ok(
        seaglass_runtime::execute_file(seaglass_runtime::FileRuntimeRequest {
            rejected_output_override: None,
            on_failure_override: None,
            pipeline_path: pipeline.clone(),
            import_paths: Vec::new(),
            input_path_override: Some(input.clone()),
            output_path_override: Some(embedded_output_arg),
            options: embedded_runtime_options(),
            file_policy: seaglass_runtime::RuntimeFilePolicy::new(),
        }),
        "execute embedded runtime validation parity fixture",
    );
    let runtime_names = output_names(&runtime_result);
    assert!(
        embedded_output.exists(),
        "embedded runtime should publish its validation output"
    );

    let cli_output = cli()
        .args([
            "-p",
            pipeline.utf8_or_abort("pipeline path should be UTF-8"),
            "-i",
            input.utf8_or_abort("input path should be UTF-8"),
            "-o",
            cli_output_arg.utf8_or_abort("output path should be UTF-8"),
        ])
        .output_or_abort("run CLI validation parity fixture");

    let stdout = String::from_utf8_lossy(&cli_output.stdout);
    let stderr = String::from_utf8_lossy(&cli_output.stderr);
    assert!(
        cli_output.status.success(),
        "CLI validation parity fixture should succeed\nstdout={stdout}\nstderr={stderr}"
    );

    let cli_names = csv_names(&read_text(&output, "read CLI validation output fixture"));
    assert_eq!(runtime_names, basic_uppercase_expected_output_texts());
    assert_eq!(cli_names, runtime_names);
}

#[test]
fn cli_runtime_parity_surfaces_missing_input_failure() {
    let dir = temp_dir();
    let missing_input = dir.path().join(INPUT_FILE_NAME);
    let output = dir.path().join(OUTPUT_FILE_NAME);
    let cli_output_arg = project_relative_path(&output);
    let config = PipelineConfig::csv_single(&missing_input, &output, parity_node());
    let pipeline = create_pipeline(dir.path(), &config);

    let cli_output = cli()
        .args([
            "-p",
            pipeline.utf8_or_abort("pipeline path should be UTF-8"),
            "-o",
            cli_output_arg.utf8_or_abort("output path should be UTF-8"),
        ])
        .output_or_abort("run CLI missing-input parity fixture");

    let stderr = String::from_utf8_lossy(&cli_output.stderr);
    assert!(
        !cli_output.status.success(),
        "CLI missing-input fixture should fail"
    );
    let has_lowercase_input = stderr.contains("input");
    let has_uppercase_input = stderr.contains("Input");
    if !has_lowercase_input {
        assert!(
            has_uppercase_input,
            "missing-input error should mention input: {stderr}"
        );
    }
}
