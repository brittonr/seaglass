#[test]
fn runner_output_write_failure_preserves_success_receipt_metadata() {
    let dir = temp_dir();
    let input = create_csv(dir.path(), "input.csv", &basic_uppercase_input_csv());
    let output = dir
        .path()
        .join("missing-output-dir")
        .join("absolute-output.csv");
    let status_file = dir.path().join("output-failure-status_file.json");
    let receipt = dir.path().join("output-failure-receipt.json");
    let config = PipelineConfig::csv_single(
        &input,
        &output,
        NodeConfig::single("upper", TransformConfig::simple("UpperCase", "name")),
    );
    let pipeline = create_pipeline(dir.path(), &config);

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

    assert_ne!(result.status.code(), Some(SUCCESS_EXIT_CODE));
    assert!(
        receipt.exists(),
        "output failure should write a failure receipt"
    );
    let status_doc: serde_json::Value = must_ok(
        serde_json::from_str(&read_text(&status_file, "read output failure status_file")),
        "output failure status_file should be valid JSON",
    );
    let receipt_doc: serde_json::Value = must_ok(
        serde_json::from_str(&read_text(&receipt, "read output failure receipt")),
        "output failure receipt should be valid JSON",
    );
    assert_eq!(status_doc["status"], "error");
    assert_eq!(status_doc["error"]["kind"], "execution");
    assert_eq!(status_doc["receipt"]["available"], true);
    assert_eq!(status_doc["receipt"]["kind"], "failure");
    assert_eq!(
        status_doc["receipt"]["id"],
        receipt_doc["pipeline_digest"]["hex"]
    );
    assert_eq!(
        status_doc["receipt"]["failed_phase"],
        receipt_doc["failed_phase"]
    );
}

#[test]
fn runner_status_file_records_receipt_write_error() {
    let dir = temp_dir();
    let input = create_csv(dir.path(), "input.csv", &basic_uppercase_input_csv());
    let output = dir.path().join("output.csv");
    let status_file = dir.path().join("receipt-error-status_file.json");
    let bad_receipt = dir.path().join("missing-dir").join("receipt.json");
    let config = PipelineConfig::csv_single(
        &input,
        &output,
        NodeConfig::single("upper", TransformConfig::simple("UpperCase", "name")),
    );
    let pipeline = create_pipeline(dir.path(), &config);

    let result = runner()
        .args([
            "-p",
            pipeline.utf8_or_abort("pipeline path should be UTF-8"),
            "--report-json",
            status_file.utf8_or_abort("status_file path should be UTF-8"),
            "--audit-receipt",
            bad_receipt.utf8_or_abort("receipt path should be UTF-8"),
            "--execution-timestamp",
            FIXED_EXECUTION_TIMESTAMP,
        ])
        .output_or_abort("runner should start");

    assert_eq!(result.status.code(), Some(GENERAL_ERROR_EXIT_CODE));
    let status_doc: serde_json::Value = must_ok(
        serde_json::from_str(&read_text(
            &status_file,
            "read receipt write error status_file",
        )),
        "receipt write error status_file should be valid JSON",
    );
    assert_eq!(status_doc["status"], "success");
    assert_eq!(status_doc["receipt"]["available"], true);
    assert_eq!(status_doc["receipt"]["kind"], "success");
    assert!(
        status_doc["receipt"]["write_error"]
            .as_str()
            .is_some_and(|error| !error.is_empty()),
        "status_file should include receipt write error"
    );
}
