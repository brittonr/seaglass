fn run_cache_receipt_replay(input: CacheReceiptRun<'_>) -> std::process::Output {
    cli()
        .args([
            "-p",
            PIPELINE_FILE,
            "-i",
            INPUT_FILE,
            "-o",
            OUTPUT_FILE,
            "--enable-cache",
            "--cache-dir",
            "cache2",
            "--audit-receipt",
            input.receipt_name,
            "--execution-timestamp",
            REPLAY_TIMESTAMP,
        ])
        .current_dir(input.dir)
        .output_or_abort(&format!("run {} cached CLI command", input.run_label))
}

fn read_receipt_json(path: &std::path::Path, run_label: &str) -> serde_json::Value {
    must_ok(
        serde_json::from_str(&read_text(path, &format!("read {run_label} receipt"))),
        &format!("{run_label} receipt should be valid JSON"),
    )
}

fn assert_cache_miss_then_hit(
    receipt_1_json: &serde_json::Value,
    receipt_2_json: &serde_json::Value,
) {
    assert_eq!(receipt_1_json["cache_hits"], 0);
    assert_eq!(receipt_1_json["cache_misses"], 1);
    assert_eq!(receipt_2_json["cache_hits"], 1);
    assert_eq!(receipt_2_json["cache_misses"], 0);
    assert_eq!(receipt_1_json["options"]["enable_cache"], true);
    assert_eq!(receipt_2_json["options"]["has_cache_config"], true);
    assert_eq!(
        receipt_1_json["pipeline_digest"], receipt_2_json["pipeline_digest"],
        "cache replay should keep the same pipeline digest"
    );
    assert_eq!(
        receipt_1_json["output_digest"], receipt_2_json["output_digest"],
        "cache replay should keep the same output digest"
    );
}

// ---------------------------------------------------------------------------
// Memory
// ---------------------------------------------------------------------------

#[test]
fn flag_track_memory() {
    let fixture = setup_basic();
    debug_assert!(
        fixture.csv.exists(),
        "input fixture should exist before memory run"
    );
    let result = cli()
        .args([
            "-p",
            PIPELINE_FILE,
            "-i",
            INPUT_FILE,
            "-o",
            OUTPUT_FILE,
            "--track-memory",
        ])
        .current_dir(fixture.dir_path())
        .output_or_abort("run cli command");
    assert!(
        result.status.success(),
        "track-memory should succeed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    drop(fixture.dir);
}

#[test]
fn flag_memory_budget() {
    let fixture = setup_basic();
    debug_assert!(
        fixture.csv.exists(),
        "input fixture should exist before budget run"
    );
    let result = cli()
        .args([
            "-p",
            PIPELINE_FILE,
            "-i",
            INPUT_FILE,
            "-o",
            OUTPUT_FILE,
            "--enable-memory-budget",
            "--memory-budget-mb",
            MEMORY_BUDGET_MB,
        ])
        .current_dir(fixture.dir_path())
        .output_or_abort("run cli command");
    assert!(
        result.status.success(),
        "memory budget should succeed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    drop(fixture.dir);
}

#[test]
fn flag_memory_budget_failure_surfaces_structured_cli_error() {
    let fixture = setup_basic();
    let result = cli()
        .args([
            "-p",
            PIPELINE_FILE,
            "-i",
            INPUT_FILE,
            "-o",
            OUTPUT_FILE,
            "--enable-memory-budget",
            "--memory-budget-mb",
            INVALID_MEMORY_BUDGET_MB,
        ])
        .current_dir(fixture.dir_path())
        .output_or_abort("run cli command");

    assert_eq!(
        result.status.code(),
        Some(MEMORY_BUDGET_FAILURE_EXIT_CODE),
        "stderr: {}",
        String::from_utf8_lossy(&result.stderr)
    );

    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(
        stderr.contains("Memory budget exceeded:"),
        "expected structured memory budget error, got: {stderr}"
    );
    assert!(
        stderr.contains("Increase the memory budget with --memory-budget-mb"),
        "expected recovery suggestion, got: {stderr}"
    );
    drop(fixture.dir);
}

// ---------------------------------------------------------------------------
// Execution mode
// ---------------------------------------------------------------------------

#[test]
fn flag_enable_type_inference() {
    let fixture = setup_basic();
    debug_assert!(
        fixture.csv.exists(),
        "input fixture should exist before type inference run"
    );
    let result = cli()
        .args([
            "-p",
            PIPELINE_FILE,
            "-i",
            INPUT_FILE,
            "-o",
            OUTPUT_FILE,
            "--enable-type-inference",
        ])
        .current_dir(fixture.dir_path())
        .output_or_abort("run cli command");
    assert!(
        result.status.success(),
        "type inference should succeed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    drop(fixture.dir);
}

#[test]
fn flag_skip_unchanged() {
    let fixture = setup_basic();
    let args = [
        "-p",
        PIPELINE_FILE,
        "-i",
        INPUT_FILE,
        "-o",
        OUTPUT_FILE,
        "--skip-unchanged",
    ];
    let r1 = cli()
        .args(args)
        .current_dir(fixture.dir_path())
        .output_or_abort("run cli command");
    assert!(
        r1.status.success(),
        "first run: {}",
        String::from_utf8_lossy(&r1.stderr)
    );
    must_ok(
        std::fs::remove_file(&fixture.out),
        "remove first output before skip-unchanged replay",
    );
    let r2 = cli()
        .args(args)
        .current_dir(fixture.dir_path())
        .output_or_abort("run cli command");
    assert!(
        r2.status.success(),
        "second run (skip-unchanged): {}",
        String::from_utf8_lossy(&r2.stderr)
    );
    drop(fixture.dir);
}
