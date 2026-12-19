// Integration tests for CLI flags and options.
//
// Each test verifies a specific CLI flag changes behavior or produces expected output.

const STREAMING_CHUNK_SIZE: &str = "2";
const MEMORY_BUDGET_MB: &str = "64";
const TIGHT_MEMORY_BUDGET_MB: &str = "1";
const BUDGET_FAILURE_ROW_COUNT: usize = 200_000;
const MEMORY_BUDGET_FAILURE_EXIT_CODE: i32 = 4;
const REPLAY_TIMESTAMP: &str = "2026-05-05T00:00:00Z";

const PIPELINE_FILE: &str = "pipeline.ncl";
const INPUT_FILE: &str = "in.csv";
const OUTPUT_FILE: &str = "output/out.csv";

struct BasicFixture {
    dir: tempfile::TempDir,
    csv: std::path::PathBuf,
    out: std::path::PathBuf,
    ncl: std::path::PathBuf,
}

impl BasicFixture {
    fn dir_path(&self) -> &std::path::Path {
        self.dir.path()
    }
}

/// Reusable operator-style fixture: pipeline and CLI args use relative paths.
fn setup_basic() -> BasicFixture {
    let dir = temp_dir();
    let csv = create_csv(
        dir.path(),
        INPUT_FILE,
        "name,age\nAlice,30\nBob,25\nCharlie,40\nDiana,35\nEve,28\n",
    );
    let output_dir = dir.path().join("output");
    must_ok(std::fs::create_dir(&output_dir), "create output directory");
    let out = dir.path().join(OUTPUT_FILE);
    debug_assert!(csv.exists(), "input fixture should exist after creation");
    debug_assert!(output_dir.exists(), "output directory should exist");
    let relative_input = std::path::Path::new(INPUT_FILE);
    let relative_output = std::path::Path::new(OUTPUT_FILE);
    let config = PipelineConfig::csv_single(
        relative_input,
        relative_output,
        NodeConfig::single("n1", TransformConfig::simple("UpperCase", "name")),
    );
    let ncl = create_pipeline(dir.path(), &config);
    BasicFixture { dir, csv, out, ncl }
}

// ---------------------------------------------------------------------------
// Streaming
// ---------------------------------------------------------------------------

#[test]
fn flag_enable_streaming() {
    let fixture = setup_basic();
    let result = cli()
        .args([
            "-p",
            PIPELINE_FILE,
            "-i",
            INPUT_FILE,
            "--enable-streaming",
            "--dry-run",
        ])
        .current_dir(fixture.dir_path())
        .output_or_abort("run cli command");
    assert!(
        result.status.success(),
        "streaming should succeed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let stdout = String::from_utf8_lossy(&result.stdout);
    assert!(
        stdout.contains("DRY RUN PREFLIGHT"),
        "dry-run should report preflight mode: {stdout}"
    );
    assert!(
        !fixture.out.exists(),
        "dry-run streaming must not write through pipeline output path"
    );
    drop(fixture.dir);
}

#[test]
fn flag_streaming_chunk_size() {
    let fixture = setup_basic();
    let result = cli()
        .args([
            "-p",
            PIPELINE_FILE,
            "-i",
            INPUT_FILE,
            "--enable-streaming",
            "--dry-run",
            "--streaming-chunk-size",
            STREAMING_CHUNK_SIZE,
        ])
        .current_dir(fixture.dir_path())
        .output_or_abort("run cli command");
    assert!(
        result.status.success(),
        "streaming with chunk size should succeed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let stdout = String::from_utf8_lossy(&result.stdout);
    assert!(
        stdout.contains("DRY RUN PREFLIGHT"),
        "chunked dry-run should report preflight mode: {stdout}"
    );
    assert!(
        !fixture.out.exists(),
        "chunked dry-run streaming must not write through pipeline output path"
    );
    drop(fixture.dir);
}

// ---------------------------------------------------------------------------
// Cache
// ---------------------------------------------------------------------------

#[test]
fn flag_enable_cache() {
    let fixture = setup_basic();
    debug_assert!(
        fixture.ncl.exists(),
        "pipeline fixture should exist before cache run"
    );
    let result = cli()
        .args([
            "-p",
            PIPELINE_FILE,
            "-i",
            INPUT_FILE,
            "-o",
            OUTPUT_FILE,
            "--enable-cache",
        ])
        .current_dir(fixture.dir_path())
        .output_or_abort("run cli command");
    assert!(
        result.status.success(),
        "cache should succeed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    drop(fixture.dir);
}

#[test]
fn flag_cache_dir_custom() {
    let fixture = setup_basic();
    debug_assert!(
        fixture.ncl.exists(),
        "pipeline fixture should exist before cache run"
    );
    let cache_dir = "my_cache";
    let result = cli()
        .args([
            "-p",
            PIPELINE_FILE,
            "-i",
            INPUT_FILE,
            "-o",
            OUTPUT_FILE,
            "--enable-cache",
            "--cache-dir",
            cache_dir,
        ])
        .current_dir(fixture.dir_path())
        .output_or_abort("run cli command");
    assert!(
        result.status.success(),
        "custom cache dir should succeed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    drop(fixture.dir);
}

#[test]
fn flag_cache_second_run_records_receipt_miss_then_hit() {
    let fixture = setup_basic();
    let receipt_1 = fixture.dir_path().join("receipt-1.json");
    let receipt_2 = fixture.dir_path().join("receipt-2.json");

    let r1 = run_cache_receipt_replay(CacheReceiptRun {
        dir: fixture.dir_path(),
        receipt_name: "receipt-1.json",
        run_label: "first",
    });
    assert!(
        r1.status.success(),
        "first run: {}",
        String::from_utf8_lossy(&r1.stderr)
    );
    must_ok(
        std::fs::remove_file(&fixture.out),
        "remove first output before cache replay",
    );

    let r2 = run_cache_receipt_replay(CacheReceiptRun {
        dir: fixture.dir_path(),
        receipt_name: "receipt-2.json",
        run_label: "second",
    });
    assert!(
        r2.status.success(),
        "second run (cache hit): {}",
        String::from_utf8_lossy(&r2.stderr)
    );

    let receipt_1_json = read_receipt_json(&receipt_1, "first");
    let receipt_2_json = read_receipt_json(&receipt_2, "second");
    assert_cache_miss_then_hit(&receipt_1_json, &receipt_2_json);

    let content = read_text(&fixture.out, "read output CSV");
    assert!(content.contains("ALICE"));
    drop(fixture.dir);
}

struct CacheReceiptRun<'a> {
    dir: &'a std::path::Path,
    receipt_name: &'a str,
    run_label: &'a str,
}
