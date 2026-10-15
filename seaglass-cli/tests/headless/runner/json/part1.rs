const SUCCESS_EXIT_CODE: i32 = 0;
const CONFIG_EXIT_CODE: i32 = 3;

fn uppercase_node() -> NodeConfig {
    NodeConfig::single("upper", TransformConfig::simple("UpperCase", "name"))
}

fn success_pipeline(dir: &std::path::Path) -> (std::path::PathBuf, std::path::PathBuf) {
    let input = create_csv(dir, "input.csv", &basic_uppercase_input_csv());
    let output = dir.join("output.csv");
    let config = PipelineConfig::csv_single(&input, &output, uppercase_node());
    let pipeline = create_pipeline(dir, &config);
    (pipeline, output)
}

#[test]
fn report_json_success_schema() {
    let dir = temp_dir();
    let (pipeline, _output) = success_pipeline(dir.path());
    let json_file = dir.path().join("report.json");
    debug_assert!(
        pipeline.exists(),
        "pipeline fixture should exist before JSON report run"
    );

    let result = runner()
        .args([
            "-p",
            pipeline.utf8_or_abort("pipeline path should be UTF-8"),
            "--report-json",
            json_file.utf8_or_abort("JSON report path should be UTF-8"),
        ])
        .output_or_abort("runner should start");

    assert_eq!(
        result.status.code(),
        Some(SUCCESS_EXIT_CODE),
        "stderr={}",
        String::from_utf8_lossy(&result.stderr)
    );

    let content = read_text(&json_file, "read success report");
    let json: serde_json::Value = must_ok(
        serde_json::from_str(&content),
        "report should be valid JSON",
    );
    assert_success_report_json_schema(&json);
}

#[test]
fn report_json_error_schema() {
    let dir = temp_dir();
    let json_file = dir.path().join("report.json");

    let result = runner()
        .args([
            "-p",
            "/nonexistent/pipeline.ncl",
            "--report-json",
            json_file.utf8_or_abort("JSON report path should be UTF-8"),
        ])
        .output_or_abort("runner should start");

    assert_eq!(
        result.status.code(),
        Some(CONFIG_EXIT_CODE),
        "stderr={}",
        String::from_utf8_lossy(&result.stderr)
    );

    let content = read_text(&json_file, "read error report");
    let json: serde_json::Value = must_ok(
        serde_json::from_str(&content),
        "report should be valid JSON",
    );
    assert_error_report_json_schema(&json);
}

#[test]
fn report_json_stdout_mode_is_valid_json() {
    let dir = temp_dir();
    let (pipeline, _output) = success_pipeline(dir.path());

    let result = runner()
        .args([
            "-p",
            pipeline.utf8_or_abort("pipeline path should be UTF-8"),
            "--report-json",
            "-",
        ])
        .output_or_abort("runner should start");

    assert_eq!(
        result.status.code(),
        Some(SUCCESS_EXIT_CODE),
        "stderr={}",
        String::from_utf8_lossy(&result.stderr)
    );

    let stdout = stdout_text_or_abort(&result.stdout, "report JSON stdout should be non-empty");
    assert!(
        String::from_utf8_lossy(&result.stderr).trim().is_empty(),
        "stderr should stay empty when report JSON is written to stdout"
    );
    let json: serde_json::Value = must_ok(
        serde_json::from_str(&stdout),
        "stdout should be valid JSON",
    );
    assert_success_report_json_schema(&json);
}

#[test]
fn report_json_stdout_error_schema() {
    let result = runner()
        .args([
            "-p",
            "/nonexistent/pipeline.ncl",
            "--report-json",
            "-",
        ])
        .output_or_abort("runner should start");

    assert_eq!(
        result.status.code(),
        Some(CONFIG_EXIT_CODE),
        "stderr={}",
        String::from_utf8_lossy(&result.stderr)
    );

    let stdout = stdout_text_or_abort(
        &result.stdout,
        "error report JSON stdout should be non-empty",
    );
    assert!(
        String::from_utf8_lossy(&result.stderr).trim().is_empty(),
        "stderr should stay empty when report JSON is written to stdout"
    );
    let json: serde_json::Value = must_ok(
        serde_json::from_str(&stdout),
        "stdout should be valid JSON",
    );
    assert_error_report_json_schema(&json);
}
