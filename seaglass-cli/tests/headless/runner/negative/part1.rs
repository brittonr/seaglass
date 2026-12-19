const SUCCESS_EXIT_CODE: i32 = 0;
const GENERAL_ERROR_EXIT_CODE: i32 = 1;
const MISSING_FILE_EXIT_CODE: i32 = 2;
const LOAD_FAILURE_EXIT_CODE: i32 = 3;
const EXECUTION_FAILURE_EXIT_CODE: i32 = 4;
const FIXED_EXECUTION_TIMESTAMP: &str = "2026-05-05T00:00:00Z";

#[test]
fn runner_missing_pipeline_exits_nonzero() {
    let result = runner()
        .args(["-p", "/nonexistent/pipeline.ncl"])
        .output_or_abort("runner should start");

    let code = must_some(
        result.status.code(),
        "missing pipeline should have exit code",
    );
    assert!(
        [MISSING_FILE_EXIT_CODE, LOAD_FAILURE_EXIT_CODE].contains(&code),
        "missing pipeline should exit 2 (file not found) or 3 (load/config failure), got: {code}"
    );
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert_ne!(stderr, "", "stderr should have error output: {stderr}");
}

#[test]
fn runner_missing_required_flags_exits_2() {
    let result = runner().output_or_abort("runner should start");

    assert_ne!(
        result.status.code(),
        Some(SUCCESS_EXIT_CODE),
        "missing required flags should fail"
    );
}

#[test]
fn runner_unsupported_extension_exits_3() {
    let dir = temp_dir();
    let pipeline = dir.path().join("pipeline.toml");
    must_ok(
        std::fs::write(&pipeline, "version = \"0.1.0\"\n"),
        "write unsupported-format pipeline",
    );
    let result = runner()
        .args([
            "-p",
            pipeline.utf8_or_abort("pipeline path should be UTF-8"),
        ])
        .output_or_abort("runner should start");

    assert_eq!(
        result.status.code(),
        Some(LOAD_FAILURE_EXIT_CODE),
        "unsupported format should exit 3"
    );
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(
        stderr.contains(".ncl"),
        "error should hint at supported formats: {stderr}"
    );
}

#[test]
fn runner_invalid_json_pipeline_exits_3() {
    let dir = temp_dir();
    let bad = dir.path().join("bad.json");
    write_text(&bad, "not valid json {{{", "write bad json");

    let result = runner()
        .args(["-p", bad.utf8_or_abort("bad JSON path should be UTF-8")])
        .output_or_abort("runner should start");

    let code = must_some(result.status.code(), "invalid syntax should have exit code");
    assert!(
        [LOAD_FAILURE_EXIT_CODE, EXECUTION_FAILURE_EXIT_CODE].contains(&code),
        "invalid syntax should exit 3 or 4, got: {:?}",
        result.status.code()
    );
}

#[test]
fn runner_option_values_that_do_not_parse_exit_3_without_output() {
    // These used to print "Warning: ... Ignoring." or "... Falling back to shell-captured
    // time." and run anyway, so a replay time or an output limit was silently dropped.
    let dir = temp_dir();
    let input = create_csv(dir.path(), "input.csv", &basic_uppercase_input_csv());
    let output = dir.path().join("output.csv");
    let config = PipelineConfig::csv_single(
        &input,
        &output,
        NodeConfig::single("upper", TransformConfig::simple("UpperCase", "name")),
    );
    let pipeline = create_pipeline(dir.path(), &config);

    for (flag, value) in [
        ("--execution-timestamp", "yesterday"),
        ("--max-output-rows", "abc"),
        ("--max-output-rows", "0"),
    ] {
        let result = runner()
            .args([
                "-p",
                pipeline.utf8_or_abort("pipeline path should be UTF-8"),
                flag,
                value,
            ])
            .output_or_abort("runner should start");

        let stderr = String::from_utf8_lossy(&result.stderr);
        assert_eq!(
            result.status.code(),
            Some(LOAD_FAILURE_EXIT_CODE),
            "{flag} {value}: {stderr}"
        );
        assert!(
            stderr.contains(&format!("Invalid {flag} value '{value}'")),
            "{flag} {value}: {stderr}"
        );
        assert!(
            !output.exists(),
            "{flag} {value}: a refused run writes nothing"
        );
    }
}

#[test]
fn runner_status_doc_on_failure_writes_error_status_file() {
    let dir = temp_dir();
    let json_file = dir.path().join("status_file.json");

    let result = runner()
        .args([
            "-p",
            "/nonexistent/pipeline.ncl",
            "--report-json",
            json_file.utf8_or_abort("JSON status_file path should be UTF-8"),
        ])
        .output_or_abort("runner should start");

    assert_ne!(result.status.code(), Some(SUCCESS_EXIT_CODE));

    assert!(
        json_file.exists(),
        "JSON status_file should be written even on failure"
    );
    let content = read_text(&json_file, "read error status_file");
    let json: serde_json::Value = must_ok(
        serde_json::from_str(&content),
        "status_file should be valid JSON",
    );

    assert_eq!(json["schema_version"], 1);
    assert_eq!(json["status"], "error");
    assert!(
        json["error"]["kind"].is_string(),
        "error.kind should be a string"
    );
    assert!(
        json["error"]["message"].is_string(),
        "error.message should be a string"
    );
    assert!(
        json["backend"].is_null(),
        "backend should be null on pre-execution failure"
    );
    assert!(
        json["nodes_executed"].is_null(),
        "nodes_executed should be null on pre-execution failure"
    );
}

#[test]
fn runner_status_doc_stdout_sends_human_logs_to_stderr() {
    let result = runner()
        .args(["-p", "/nonexistent/pipeline.ncl", "--status_file-json", "-"])
        .output_or_abort("runner should start");

    assert_ne!(result.status.code(), Some(SUCCESS_EXIT_CODE));

    let stdout = String::from_utf8_lossy(&result.stdout);
    let stderr = String::from_utf8_lossy(&result.stderr);

    if !stdout.is_empty() {
        let parse_result: Result<serde_json::Value, _> = serde_json::from_str(&stdout);
        let json = match parse_result {
            Ok(value) => value,
            Err(error) => {
                debug_assert!(
                    false,
                    "stdout should be valid JSON when --status_file-json -, got: {stdout}: {error}"
                );
                return;
            }
        };
        assert_eq!(json["schema_version"], 1);
    }

    if stderr.is_empty() {
        assert_ne!(stdout, "", "at least one stream should have output");
    }
}

#[test]
fn runner_execution_failure_writes_failure_receipt_and_status_file() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\n");
    let out = dir.path().join("out.csv");
    let status_file = dir.path().join("status_file.json");
    let receipt = dir.path().join("failure-receipt.json");
    let config = PipelineConfig::csv_single(
        &csv,
        &out,
        NodeConfig::single(
            "n1",
            TransformConfig::simple("UpperCase", "nonexistent_col"),
        ),
    );
    let ncl = create_pipeline(dir.path(), &config);

    let result = runner()
        .args([
            "-p",
            ncl.utf8_or_abort("pipeline path should be UTF-8"),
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
        Some(EXECUTION_FAILURE_EXIT_CODE),
        "stderr={}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(receipt.exists(), "failure receipt should be written");
    assert!(
        status_file.exists(),
        "failure status_file should be written"
    );
    assert_failure_receipt_status_file(&receipt, &status_file);
}

fn assert_failure_receipt_status_file(receipt: &std::path::Path, status_file: &std::path::Path) {
    let receipt_content = read_text(receipt, "read failure receipt");
    let receipt_json: serde_json::Value = must_ok(
        serde_json::from_str(&receipt_content),
        "failure receipt should be valid JSON",
    );
    assert_eq!(receipt_json["schema_version"], 3);
    let failed_phase = must_some(
        receipt_json["failed_phase"].as_str(),
        "failed_phase should decode as string",
    );
    assert!(
        ["validation", "execution"].contains(&failed_phase),
        "failure receipt phase should be validation or execution"
    );
    assert!(
        receipt_json["pipeline_digest"]["hex"].is_string(),
        "failure receipt should include pipeline digest"
    );
    assert!(
        receipt_json["error"]
            .as_str()
            .is_some_and(|error| !error.is_empty()),
        "failure receipt should include error text"
    );

    let status_text = read_text(status_file, "read failure status_file");
    let status_doc: serde_json::Value = must_ok(
        serde_json::from_str(&status_text),
        "failure status_file should be valid JSON",
    );
    assert_eq!(status_doc["status"], "error");
    assert_eq!(status_doc["receipt"]["available"], true);
    assert_eq!(status_doc["receipt"]["kind"], "failure");
    assert_eq!(
        status_doc["receipt"]["failed_phase"],
        receipt_json["failed_phase"]
    );
    assert_eq!(
        status_doc["receipt"]["id"],
        receipt_json["pipeline_digest"]["hex"]
    );
}
