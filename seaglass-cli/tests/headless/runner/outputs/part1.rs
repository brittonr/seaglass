const CONFIG_EXIT_CODE: i32 = 3;
const FIXED_EXECUTION_TIMESTAMP: &str = "2026-05-05T00:00:00Z";

fn uppercase_node() -> NodeConfig {
    NodeConfig::single("upper", TransformConfig::simple("UpperCase", "name"))
}

fn pipeline_with_format(
    dir: &std::path::Path,
    format: &str,
) -> (std::path::PathBuf, std::path::PathBuf, std::path::PathBuf) {
    let input = create_csv(dir, "input.csv", &basic_uppercase_input_csv());
    let ext = format;
    let output = dir.join(format!("output.{ext}"));
    let config = PipelineConfig {
        input_path: input.clone(),
        output_path: output.clone(),
        input_format: "csv".to_string(),
        output_format: format.to_string(),
        delimiter: Some(",".to_string()),
        nodes: vec![uppercase_node()],
    };
    let pipeline = create_pipeline(dir, &config);
    (pipeline, input, output)
}

#[test]
fn runner_csv_output() {
    let dir = temp_dir();
    let (pipeline, _input, output) = pipeline_with_format(dir.path(), "csv");

    let result = runner()
        .args([
            "-p",
            pipeline.utf8_or_abort("pipeline path should be UTF-8"),
        ])
        .output_or_abort("runner should start");

    assert_eq!(
        result.status.code(),
        Some(0),
        "exit code should be 0: stderr={}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(output.exists(), "output file should exist");
    let content = read_text(&output, "read csv output");
    assert_text_contains_fixture_output(&content);
}

#[test]
fn runner_parquet_output() {
    let dir = temp_dir();
    let (pipeline, _input, output) = pipeline_with_format(dir.path(), "parquet");

    let result = runner()
        .args([
            "-p",
            pipeline.utf8_or_abort("pipeline path should be UTF-8"),
        ])
        .output_or_abort("runner should start");

    assert_eq!(
        result.status.code(),
        Some(0),
        "exit code should be 0: stderr={}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(output.exists(), "parquet output file should exist");
    assert!(
        must_ok(std::fs::metadata(&output), "read parquet metadata").len() > 0,
        "parquet file should be non-empty"
    );
}

#[test]
fn runner_json_output() {
    let dir = temp_dir();
    let (pipeline, _input, output) = pipeline_with_format(dir.path(), "json");

    let result = runner()
        .args([
            "-p",
            pipeline.utf8_or_abort("pipeline path should be UTF-8"),
        ])
        .output_or_abort("runner should start");

    assert_eq!(
        result.status.code(),
        Some(0),
        "exit code should be 0: stderr={}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(output.exists(), "json output file should exist");
    let content = read_text(&output, "read json output");
    assert_text_contains_fixture_output(&content);
}

#[test]
fn runner_output_path_overrides_only_path_not_format() {
    let dir = temp_dir();
    let (pipeline, _input, _output) = pipeline_with_format(dir.path(), "csv");
    let override_output = dir.path().join("mismatched.json");

    let result = runner()
        .args([
            "-p",
            pipeline.utf8_or_abort("pipeline path should be UTF-8"),
            "-o",
            override_output.utf8_or_abort("override output path should be UTF-8"),
        ])
        .output_or_abort("runner should start");

    assert_eq!(
        result.status.code(),
        Some(0),
        "exit code should be 0: stderr={}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(
        override_output.exists(),
        "override output file should exist"
    );
    let content = read_text(&override_output, "read override output");
    assert_text_contains_fixture_output(&content);
}

#[test]
fn runner_unsupported_output_format_reports_config_failure_and_no_output() {
    let dir = temp_dir();
    let (pipeline, _input, output) = pipeline_with_format(dir.path(), "txt");
    let status_file = dir.path().join("unsupported-output-report.json");
    let receipt = dir.path().join("unsupported-output-receipt.json");

    let result = runner()
        .args([
            "-p",
            pipeline.utf8_or_abort("pipeline path should be UTF-8"),
            "--report-json",
            status_file.utf8_or_abort("status_file path should be UTF-8"),
            "--audit-receipt",
            receipt.utf8_or_abort("receipt path should be UTF-8"),
            "--execution-timestamp",
            FIXED_EXECUTION_TIMESTAMP,
        ])
        .output_or_abort("runner should start");

    assert_eq!(
        result.status.code(),
        Some(CONFIG_EXIT_CODE),
        "stderr={}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(
        !output.exists(),
        "unsupported output format should not create the requested output file"
    );
    assert!(
        !receipt.exists(),
        "pre-execution failure should not write an audit receipt"
    );
    let report_text = read_text(&status_file, "read unsupported output report");
    let report_json: serde_json::Value = must_ok(
        serde_json::from_str(&report_text),
        "unsupported output report should be valid JSON",
    );
    assert_error_report_json_schema(&report_json);
    assert_eq!(report_json["error"]["kind"], "pipeline");
    let message = must_some(
        report_json["error"]["message"].as_str(),
        "unsupported output error message should decode as string",
    );
    assert!(
        message.contains("output_format"),
        "unsupported output error should mention the invalid output format contract: {message}"
    );
}
