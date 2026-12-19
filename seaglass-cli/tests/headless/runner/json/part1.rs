const SUCCESS_EXIT_CODE: i32 = 0;
const MISSING_FILE_EXIT_CODE: i32 = 2;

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
fn report_json_counts_cache_hits_and_misses() {
    let dir = temp_dir();
    let (pipeline, _output) = success_pipeline(dir.path());
    let json_file = dir.path().join("report.json");
    let cache_dir = dir.path().join("cache");

    let mut counts = Vec::new();
    for _ in 0..2 {
        let result = runner()
            .args([
                "-p",
                pipeline.utf8_or_abort("pipeline path should be UTF-8"),
                "--overwrite",
                "--enable-cache",
                "--cache-dir",
                cache_dir.utf8_or_abort("cache directory should be UTF-8"),
                "--report-json",
                json_file.utf8_or_abort("JSON report path should be UTF-8"),
            ])
            .output_or_abort("runner should start");
        assert_eq!(result.status.code(), Some(SUCCESS_EXIT_CODE));
        let json: serde_json::Value = must_ok(
            serde_json::from_str(&read_text(&json_file, "read cache report")),
            "cache report should be valid JSON",
        );
        counts.push((
            must_some(json["cache_hits"].as_u64(), "cache_hits should decode"),
            must_some(json["cache_misses"].as_u64(), "cache_misses should decode"),
        ));
    }

    assert_eq!(counts[0], (0, 1), "the first run misses the empty cache");
    assert_eq!(counts[1], (1, 0), "the second run hits the cache");
}

#[test]
fn verbose_prints_the_plan_decisions_to_stderr() {
    // `seaglass-run` installs no tracing subscriber, so `--verbose` printed nothing.
    let dir = temp_dir();
    let (pipeline, _output) = success_pipeline(dir.path());

    let quiet = runner()
        .args([
            "-p",
            pipeline.utf8_or_abort("pipeline path should be UTF-8"),
            "--overwrite",
        ])
        .output_or_abort("runner should start");
    assert_eq!(quiet.status.code(), Some(SUCCESS_EXIT_CODE));
    assert!(
        !String::from_utf8_lossy(&quiet.stderr).contains("Plan:"),
        "a plain run stays quiet"
    );

    let verbose = runner()
        .args([
            "-p",
            pipeline.utf8_or_abort("pipeline path should be UTF-8"),
            "--verbose",
            "--overwrite",
        ])
        .output_or_abort("runner should start");
    let stderr = String::from_utf8_lossy(&verbose.stderr);
    assert_eq!(verbose.status.code(), Some(SUCCESS_EXIT_CODE), "{stderr}");
    assert!(
        stderr.contains("Plan: scheduler=") && stderr.contains("sink="),
        "{stderr}"
    );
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
        Some(MISSING_FILE_EXIT_CODE),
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
fn report_json_stdout_stays_json_with_verbose_plan_lines() {
    // `--verbose` prints plan decisions to stderr; with `--report-json -` the status document is
    // the whole of stdout, so a plan line sent to stdout would corrupt it.
    let dir = temp_dir();
    let (pipeline, _output) = success_pipeline(dir.path());

    let result = runner()
        .args([
            "-p",
            pipeline.utf8_or_abort("pipeline path should be UTF-8"),
            "--report-json",
            "-",
            "--verbose",
        ])
        .output_or_abort("runner should start");

    assert_eq!(
        result.status.code(),
        Some(SUCCESS_EXIT_CODE),
        "stderr={}",
        String::from_utf8_lossy(&result.stderr)
    );
    let stdout = stdout_text_or_abort(&result.stdout, "report JSON stdout should be non-empty");
    let json: serde_json::Value = must_ok(
        serde_json::from_str(&stdout),
        "stdout must stay valid JSON when --verbose is set",
    );
    assert_success_report_json_schema(&json);
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(stderr.contains("Plan: scheduler="), "{stderr}");
    assert!(
        !stdout.contains("Plan:"),
        "plan lines belong on stderr: {stdout}"
    );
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
        Some(MISSING_FILE_EXIT_CODE),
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

#[test]
fn streaming_receipt_and_report_agree_on_the_sequential_plan() {
    // `docs/operator-audit-receipts.md`: the receipt's plan and the status document describe the
    // same run. The runner rejects `--enable-parallel`, so a streamed runner request must record
    // the sequential source-bounded plan rather than the CLI's in-memory one.
    let dir = temp_dir();
    let (pipeline, _output) = success_pipeline(dir.path());
    let receipt = dir.path().join("streamed-receipt.json");
    let report = dir.path().join("streamed-report.json");

    let result = runner()
        .args([
            "-p",
            pipeline.utf8_or_abort("pipeline path should be UTF-8"),
            "--enable-streaming",
            "--audit-receipt",
            receipt.utf8_or_abort("receipt path should be UTF-8"),
            "--execution-timestamp",
            FIXED_STREAM_EXECUTION_TIMESTAMP,
            "--report-json",
            report.utf8_or_abort("report path should be UTF-8"),
        ])
        .output_or_abort("runner should stream with a receipt");

    assert_eq!(
        result.status.code(),
        Some(SUCCESS_EXIT_CODE),
        "stderr={}",
        String::from_utf8_lossy(&result.stderr)
    );
    let receipt_json: serde_json::Value = must_ok(
        serde_json::from_str(&read_text(&receipt, "read the streaming receipt")),
        "the streaming receipt should be valid JSON",
    );
    assert_eq!(receipt_json["plan"]["scheduler"], "sequential");
    assert_eq!(receipt_json["plan"]["streaming_mode"], "source_bounded");
    assert_eq!(receipt_json["nodes"][0]["execution_state"], "completed");

    let report_json: serde_json::Value = must_ok(
        serde_json::from_str(&read_text(&report, "read the streaming report")),
        "the streaming report should be valid JSON",
    );
    assert_eq!(report_json["status"], "success");
    assert!(report_json["error"].is_null(), "{report_json}");
    assert_eq!(report_json["receipt"]["available"], true);
}

const FIXED_STREAM_EXECUTION_TIMESTAMP: &str = "2026-05-05T00:00:00Z";
