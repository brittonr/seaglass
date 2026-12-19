fn run_cache_replay_pair(fixture: &ReceiptFixture, surface: CacheSurface) -> CacheReplayReceipts {
    let first = run_cache_receipt(
        CacheReceiptRun {
            fixture,
            receipt_name: "cache-receipt-1.json",
            run_label: "first",
        },
        &surface,
    );
    assert!(
        first.status.success(),
        "first cache command should exit successfully"
    );
    assert!(
        fixture.output.exists(),
        "first cache run should write output"
    );
    assert_success(&first, "first cache receipt run");
    remove_output(&fixture.output);

    let second = run_cache_receipt(
        CacheReceiptRun {
            fixture,
            receipt_name: "cache-receipt-2.json",
            run_label: "second",
        },
        &surface,
    );
    assert!(
        second.status.success(),
        "second cache command should exit successfully"
    );
    assert!(
        fixture.output.exists(),
        "second cache run should write output"
    );
    assert_success(&second, "second cache receipt run");

    CacheReplayReceipts {
        first: read_json(
            &fixture.dir_path().join("cache-receipt-1.json"),
            "read first cache receipt",
        ),
        second: read_json(
            &fixture.dir_path().join("cache-receipt-2.json"),
            "read second cache receipt",
        ),
    }
}

fn run_cache_receipt(input: CacheReceiptRun<'_>, surface: &CacheSurface) -> std::process::Output {
    match surface {
        CacheSurface::Cli => run_cli_cache_receipt(input),
        CacheSurface::Headless => run_headless_cache_receipt(input),
    }
}

fn run_cli_cache_receipt(input: CacheReceiptRun<'_>) -> std::process::Output {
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
            "--enable-cache",
            "--cache-dir",
            "cache-store",
            "--audit-receipt",
            input.receipt_name,
            "--execution-timestamp",
            FIXED_EXECUTION_TIMESTAMP,
        ])
        .output_or_abort(&format!("run {} CLI cache receipt", input.run_label))
}

fn run_headless_cache_receipt(input: CacheReceiptRun<'_>) -> std::process::Output {
    debug_assert!(input.fixture.pipeline.exists());
    runner()
        .current_dir(input.fixture.dir_path())
        .args([
            "-p",
            PIPELINE_FILE,
            "--output",
            OUTPUT_FILE,
            "--enable-cache",
            "--cache-dir",
            "cache-store",
            "--audit-receipt",
            input.receipt_name,
            "--execution-timestamp",
            FIXED_EXECUTION_TIMESTAMP,
        ])
        .output_or_abort(&format!("run {} headless cache receipt", input.run_label))
}

fn run_cli_failure_receipt(fixture: &ReceiptFixture) -> serde_json::Value {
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
            "cli-failure-receipt.json",
            "--execution-timestamp",
            FIXED_EXECUTION_TIMESTAMP,
        ])
        .output_or_abort("run CLI failure receipt parity");
    let receipt_path = fixture.dir_path().join("cli-failure-receipt.json");
    assert_failure(&result, "CLI failure receipt parity");
    assert!(
        !result.status.success(),
        "CLI failure command should exit unsuccessfully"
    );
    assert!(
        receipt_path.exists(),
        "CLI failure receipt should be written"
    );
    read_json(&receipt_path, "read CLI failure receipt")
}

fn run_headless_failure_receipt(fixture: &ReceiptFixture) -> serde_json::Value {
    let input = HeadlessReceiptRun {
        fixture,
        receipt_name: "headless-failure-receipt.json",
        summary_name: Some("headless-failure-summary.json"),
        run_label: "failure",
    };
    let result = run_headless_failure_command(&input);
    assert_failure(&result, "headless failure receipt parity");
    let receipt = read_json(
        &fixture.dir_path().join(input.receipt_name),
        "read headless failure receipt",
    );
    assert_headless_failure_summary(&input, &receipt);
    receipt
}

fn run_headless_failure_command(input: &HeadlessReceiptRun<'_>) -> std::process::Output {
    runner()
        .current_dir(input.fixture.dir_path())
        .args(headless_failure_args(input))
        .output_or_abort(&format!("run {} headless receipt", input.run_label))
}

fn headless_failure_args(input: &HeadlessReceiptRun<'_>) -> Vec<String> {
    let mut args = vec![
        "-p".to_owned(),
        PIPELINE_FILE.to_owned(),
        "--output".to_owned(),
        OUTPUT_FILE.to_owned(),
        "--audit-receipt".to_owned(),
        input.receipt_name.to_owned(),
        "--execution-timestamp".to_owned(),
        FIXED_EXECUTION_TIMESTAMP.to_owned(),
    ];
    if let Some(summary_name) = input.summary_name {
        args.push("--report-json".to_owned());
        args.push(summary_name.to_owned());
    }
    args
}

fn assert_headless_failure_summary(input: &HeadlessReceiptRun<'_>, receipt: &serde_json::Value) {
    let summary_name = must_some(input.summary_name, "summary name should be present");
    let summary_json = read_json(
        &input.fixture.dir_path().join(summary_name),
        "read headless failure summary",
    );
    assert_eq!(summary_json["receipt"]["available"], true);
    assert_eq!(summary_json["receipt"]["kind"], "failure");
    assert_eq!(
        summary_json["receipt"]["id"],
        receipt["pipeline_digest"]["hex"]
    );
    assert_eq!(
        summary_json["receipt"]["failed_phase"],
        receipt["failed_phase"]
    );
}

fn assert_cache_miss_then_hit(first: &serde_json::Value, second: &serde_json::Value) {
    assert_eq!(first["cache_hits"], 0);
    assert_eq!(first["cache_misses"], 1);
    assert_eq!(second["cache_hits"], 1);
    assert_eq!(second["cache_misses"], 0);
    assert_eq!(first["options"]["enable_cache"], true);
    assert_eq!(second["options"]["enable_cache"], true);
    assert_eq!(first["pipeline_digest"], second["pipeline_digest"]);
    assert_eq!(first["output_digest"], second["output_digest"]);
}

fn assert_failure_receipt_identity(receipt: &serde_json::Value) {
    assert_eq!(receipt["schema_version"], 3);
    assert!(receipt["pipeline_digest"]["hex"].is_string());
    assert!(receipt["failed_phase"].is_string());
    assert!(receipt["error"].is_string());
}

fn assert_success(result: &std::process::Output, context: &str) {
    assert!(
        result.status.success(),
        "{context}: stderr={} stdout={}",
        String::from_utf8_lossy(&result.stderr),
        String::from_utf8_lossy(&result.stdout)
    );
}

fn assert_failure(result: &std::process::Output, context: &str) {
    assert!(
        !result.status.success(),
        "{context}: stderr={} stdout={}",
        String::from_utf8_lossy(&result.stderr),
        String::from_utf8_lossy(&result.stdout)
    );
}

fn remove_output(path: &std::path::Path) {
    must_ok(std::fs::remove_file(path), "remove replay output file");
}

fn read_json(path: &std::path::Path, context: &str) -> serde_json::Value {
    let content = read_text(path, context);
    parse_json(JsonParseInput {
        content: &content,
        context,
    })
}

fn parse_json(input: JsonParseInput<'_>) -> serde_json::Value {
    must_ok(serde_json::from_str(input.content), input.context)
}
