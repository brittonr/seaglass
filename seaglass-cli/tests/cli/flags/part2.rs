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
// Guardrails vs replay
// ---------------------------------------------------------------------------

#[test]
fn the_output_row_limit_still_applies_to_replayed_output() {
    // A cache hit or a skipped node must not bypass `--max-output-rows`.
    let fixture = setup_basic();
    let dir = fixture.dir_path();
    let run = |extra: &[&str]| {
        cli()
            .current_dir(dir)
            .env_remove("RUST_LOG")
            .args(["-p", PIPELINE_FILE, "-i", INPUT_FILE, "-o", OUTPUT_FILE])
            .args(extra)
            .output_or_abort("run a cached pipeline with a row limit")
    };

    let filled = run(&["--enable-cache", "--cache-dir", "cache-limit", "--overwrite"]);
    assert!(filled.status.success(), "{}", String::from_utf8_lossy(&filled.stderr));

    for extra in [
        vec![
            "--enable-cache",
            "--cache-dir",
            "cache-limit",
            "--max-output-rows",
            "2",
            "--overwrite",
        ],
        vec!["--skip-unchanged", "--max-output-rows", "2", "--overwrite"],
    ] {
        let refused = run(&extra);
        let stderr = String::from_utf8_lossy(&refused.stderr);
        assert_eq!(refused.status.code(), Some(4), "{extra:?}: {stderr}");
        assert!(
            stderr.contains("Output row limit exceeded: output has 5 rows, limit 2 rows"),
            "{extra:?}: {stderr}"
        );
    }
}

// ---------------------------------------------------------------------------
// Cache corruption
// ---------------------------------------------------------------------------

#[test]
fn a_corrupt_cache_artifact_is_recomputed_but_a_corrupt_index_fails_closed() {
    // The provenance guide promises a corrupt artifact is a miss and is replaced, while a
    // metadata read failure propagates; neither was pinned at the CLI.
    let fixture = setup_basic();
    let dir = fixture.dir_path();
    let run = |args: &[&str]| {
        cli()
            .current_dir(dir)
            .env_remove("RUST_LOG")
            .args(args)
            .output_or_abort("run a cached pipeline")
    };
    let cached = ["-p", PIPELINE_FILE, "-i", INPUT_FILE, "-o", OUTPUT_FILE, "--enable-cache", "--cache-dir", "cache-corrupt", "--overwrite"];

    let first = run(&cached);
    assert!(first.status.success(), "{}", String::from_utf8_lossy(&first.stderr));

    let artifact = must_some(
        std::fs::read_dir(dir.join("cache-corrupt"))
            .expect("cache directory should exist")
            .filter_map(std::result::Result::ok)
            .map(|entry| entry.path())
            .find(|path| path.extension().and_then(|extension| extension.to_str()) == Some("parquet")),
        "the cache should hold one artifact",
    );
    must_ok(
        std::fs::write(&artifact, b"not a parquet file"),
        "corrupt the cache artifact",
    );
    let recomputed = run(&cached);
    assert!(
        recomputed.status.success(),
        "a corrupt artifact is a miss and is recomputed: {}",
        String::from_utf8_lossy(&recomputed.stderr)
    );

    must_ok(
        std::fs::write(dir.join("cache-corrupt").join("cache_metadata.json"), b"not json"),
        "corrupt the cache index",
    );
    let failed = run(&cached);
    let stderr = String::from_utf8_lossy(&failed.stderr);
    assert_eq!(failed.status.code(), Some(3), "{stderr}");
    assert!(
        stderr.contains("Failed to read cache metadata"),
        "the failure names the index: {stderr}"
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
    // A zero budget is rejected as invalid input before execution; force a real
    // exceedance with a tight nonzero budget over a larger input instead.
    let mut csv = String::from("name,age\n");
    for row in 0..BUDGET_FAILURE_ROW_COUNT {
        csv.push_str(&format!("name{row},{}\n", row % 90 + 10));
    }
    must_ok(std::fs::write(&fixture.csv, csv), "write budget failure fixture");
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
            TIGHT_MEMORY_BUDGET_MB,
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
fn skip_unchanged_warns_that_a_fresh_run_has_nothing_to_skip() {
    // The help says a fresh CLI run has no earlier session state; the run now says so too.
    let fixture = setup_basic();
    let result = cli()
        .args([
            "-p",
            PIPELINE_FILE,
            "-i",
            INPUT_FILE,
            "-o",
            OUTPUT_FILE,
            "--skip-unchanged",
        ])
        .current_dir(fixture.dir_path())
        .output_or_abort("run cli command");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    // The CLI's tracing writer emits warnings on stdout.
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(
        log.contains(
            "--skip-unchanged changes nothing in a fresh CLI run, which has no earlier session state to skip"
        ),
        "{log}"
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
