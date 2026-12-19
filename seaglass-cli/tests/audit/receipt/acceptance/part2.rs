#[test]
fn headless_output_policy_failure_does_not_report_success_receipt() {
    let fixture = success_fixture();
    write_text(
        &fixture.output,
        "preexisting output must not be overwritten\n",
        "seed preexisting output",
    );
    let receipt_name = "output-policy-receipt.json";
    let summary_name = "output-policy-summary.json";
    let result = runner()
        .current_dir(fixture.dir_path())
        .args([
            "-p",
            PIPELINE_FILE,
            "--output",
            OUTPUT_FILE,
            "--audit-receipt",
            receipt_name,
            "--execution-timestamp",
            FIXED_EXECUTION_TIMESTAMP,
            "--report-json",
            summary_name,
        ])
        .output_or_abort("run headless output policy failure");
    assert_failure(&result, "headless output policy failure");

    let summary = read_json(
        &fixture.dir_path().join(summary_name),
        "read output policy failure summary",
    );
    let receipt = read_json(
        &fixture.dir_path().join(receipt_name),
        "read output policy failure receipt",
    );
    assert_eq!(summary["status"], "error");
    assert_eq!(summary["error"]["kind"], "execution");
    assert_eq!(summary["output_path"], serde_json::Value::Null);
    assert_eq!(summary["receipt"]["available"], true);
    assert_eq!(summary["receipt"]["kind"], "failure");
    assert_eq!(summary["receipt"]["path"], receipt_name);
    assert_eq!(summary["receipt"]["id"], receipt["pipeline_digest"]["hex"]);
    assert_eq!(summary["receipt"]["failed_phase"], receipt["failed_phase"]);
}

#[test]
fn native_sink_policy_failures_retain_reasons_without_private_paths() {
    for mut command in [cli(), runner()] {
        let fixture = success_fixture();
        let private_name = "confidential-output.csv";
        let private_dir = must_ok(
            fixture.dir_path().canonicalize(),
            "resolve private directory",
        );
        let output = private_dir.join(private_name);
        write_text(&output, "preserved\n", "seed denied absolute output");
        let receipt_name = "policy-failure.json";
        let result = command
            .current_dir(fixture.dir_path())
            .args([
                "-p",
                PIPELINE_FILE,
                "--output",
                must_some(output.to_str(), "absolute output path should be UTF-8"),
                "--overwrite",
                "--audit-receipt",
                receipt_name,
                "--execution-timestamp",
                FIXED_EXECUTION_TIMESTAMP,
            ])
            .output_or_abort("run denied absolute output");
        assert_eq!(result.status.code(), Some(4));

        let receipt_path = fixture.dir_path().join(receipt_name);
        let receipt = read_json(&receipt_path, "read output policy receipt");
        assert_eq!(receipt["failed_phase"], "sink_policy");
        assert_ne!(
            receipt["error"],
            seaglass_runtime::executor_compat::REDACTED_DIAGNOSTIC,
            "a private target must not hide the public policy denial"
        );
        assert_eq!(receipt["nodes"][0]["execution_state"], "idle");
        let receipt_text = read_text(&receipt_path, "read public receipt text");
        let stderr = String::from_utf8_lossy(&result.stderr);
        let stdout = String::from_utf8_lossy(&result.stdout);
        for text in [receipt_text.as_str(), stderr.as_ref(), stdout.as_ref()] {
            assert!(
                !text.contains(private_name),
                "private file name leaked: {text}"
            );
            assert!(
                !text.contains(must_some(private_dir.to_str(), "fixture path is UTF-8")),
                "private directory leaked: {text}"
            );
        }
        assert_eq!(read_text(&output, "read denied target"), "preserved\n");
    }
}

#[test]
fn cli_and_headless_cache_receipts_record_same_miss_then_hit_identity() {
    let cli_fixture = success_fixture();
    let headless_fixture = success_fixture();

    let cli_receipts = run_cache_replay_pair(&cli_fixture, CacheSurface::Cli);
    let headless_receipts = run_cache_replay_pair(&headless_fixture, CacheSurface::Headless);

    assert_cache_miss_then_hit(&cli_receipts.first, &cli_receipts.second);
    assert_cache_miss_then_hit(&headless_receipts.first, &headless_receipts.second);
    assert_eq!(
        cli_receipts.second["pipeline_digest"], headless_receipts.second["pipeline_digest"],
        "CLI and headless cache replay should preserve pipeline identity"
    );
    assert_eq!(
        cli_receipts.second["output_digest"], headless_receipts.second["output_digest"],
        "CLI and headless cache replay should preserve output identity"
    );
}

#[test]
fn cli_and_headless_failure_receipts_preserve_same_failure_identity() {
    let cli_fixture = failure_fixture();
    let headless_fixture = failure_fixture();

    let cli_receipt = run_cli_failure_receipt(&cli_fixture);
    let headless_receipt = run_headless_failure_receipt(&headless_fixture);

    assert_failure_receipt_identity(&cli_receipt);
    assert_failure_receipt_identity(&headless_receipt);
    assert_eq!(
        cli_receipt["failed_phase"], headless_receipt["failed_phase"],
        "CLI and headless should preserve the same failed phase"
    );
    assert_eq!(
        cli_receipt["pipeline_digest"], headless_receipt["pipeline_digest"],
        "CLI and headless failure receipts should preserve pipeline identity"
    );
}

#[test]
fn browser_projection_retains_cli_failure_receipt_identity() {
    let fixture = failure_fixture();
    let receipt_path = fixture.dir_path().join("failure-receipt.json");
    let result = cli()
        .current_dir(fixture.dir_path())
        .args([
            "-p",
            PIPELINE_FILE,
            "-i",
            INPUT_FILE,
            "-o",
            OUTPUT_FILE,
            "--audit-receipt",
            "failure-receipt.json",
            "--execution-timestamp",
            FIXED_EXECUTION_TIMESTAMP,
        ])
        .output_or_abort("run CLI failure receipt acceptance");
    assert!(
        !result.status.success(),
        "invalid pipeline should fail: {}",
        String::from_utf8_lossy(&result.stderr)
    );

    let receipt = read_json(&receipt_path, "read CLI failure receipt");
    let projection = must_some(
        seaglass_viewmodel::display::pipeline_run_logic::retain_browser_failure_receipt(
            seaglass_viewmodel::display::pipeline_run_logic::BrowserFailureReceiptInput {
                receipt_json: &receipt,
            },
        ),
        "browser projection should retain structured failure receipt",
    );
    let receipt_id = must_some(
        receipt["pipeline_digest"]["hex"].as_str(),
        "failure receipt digest should be a string",
    );
    assert_eq!(projection.receipt_id, receipt_id);
    assert_eq!(projection.failed_phase, receipt["failed_phase"]);
    assert!(
        seaglass_viewmodel::display::pipeline_run_logic::failure_receipt_action_label(&projection)
            .contains(receipt_id)
    );
    assert!(
        seaglass_viewmodel::display::pipeline_run_logic::failure_receipt_export_json(&projection)
            .contains(receipt_id)
    );
}

fn success_fixture() -> ReceiptFixture {
    let dir = temp_dir();
    create_csv(dir.path(), INPUT_FILE, &basic_uppercase_input_csv());
    let config = PipelineConfig::csv_single(
        std::path::Path::new(INPUT_FILE),
        std::path::Path::new(OUTPUT_FILE),
        NodeConfig::single("upper", TransformConfig::simple("UpperCase", "name")),
    );
    let pipeline = create_pipeline(dir.path(), &config);
    ReceiptFixture {
        output: dir.path().join(OUTPUT_FILE),
        dir,
        pipeline,
    }
}

fn failure_fixture() -> ReceiptFixture {
    let dir = temp_dir();
    create_csv(dir.path(), INPUT_FILE, "name,age\nAlice,30\n");
    let config = PipelineConfig::csv_single(
        std::path::Path::new(INPUT_FILE),
        std::path::Path::new(OUTPUT_FILE),
        NodeConfig::single("bad", TransformConfig::simple("UpperCase", "missing_name")),
    );
    let pipeline = create_pipeline(dir.path(), &config);
    ReceiptFixture {
        output: dir.path().join(OUTPUT_FILE),
        dir,
        pipeline,
    }
}

fn validation_failure_fixture() -> ReceiptFixture {
    let fixture = success_fixture();
    let invalid_pipeline = read_text(&fixture.pipeline, "read validation failure pipeline")
        .replace(INPUT_FILE, "missing-input.csv");
    write_text(
        &fixture.pipeline,
        &invalid_pipeline,
        "write validation failure pipeline",
    );
    fixture
}

fn run_cli_success_receipt(input: CliReceiptRun<'_>) -> std::process::Output {
    debug_assert!(input.fixture.pipeline.exists());
    cli()
        .current_dir(input.fixture.dir_path())
        .args([
            "-p",
            PIPELINE_FILE,
            "-i",
            INPUT_FILE,
            "-o",
            OUTPUT_FILE,
            "--audit-receipt",
            input.receipt_name,
            "--execution-timestamp",
            FIXED_EXECUTION_TIMESTAMP,
            "--no-lazy",
        ])
        .output_or_abort(&format!("run {} CLI receipt command", input.run_label))
}

fn run_headless_success_receipt(input: HeadlessReceiptRun<'_>) -> std::process::Output {
    debug_assert!(input.fixture.pipeline.exists());
    runner()
        .current_dir(input.fixture.dir_path())
        .args([
            "-p",
            PIPELINE_FILE,
            "--output",
            OUTPUT_FILE,
            "--audit-receipt",
            input.receipt_name,
            "--execution-timestamp",
            FIXED_EXECUTION_TIMESTAMP,
            "--no-lazy",
        ])
        .output_or_abort(&format!("run {} headless receipt command", input.run_label))
}
