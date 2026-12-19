#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Stress and edge-case tests for streaming pipeline execution.
//!
//! T1.2: VmRSS memory measurement helper (Linux-only).
//! T4.3: Disk-pressure error handling (size-limited tempdir).

#![allow(unknown_lints)]
use seaglass_pipeline::executor::{self, ExecutionOptions, ExecutorError};
use seaglass_pipeline::streaming::StreamingConfig;
use seaglass_types::parsed::ParsedFileFormat;
use seaglass_types::pipeline::config::IoConfig;
use seaglass_types::pipeline::input_source::InputSource;
use seaglass_types::pipeline::{Node, Pipeline};
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use tempfile::TempDir;

// ── Constants ───────────────────────────────────────────────────────

const CSV_DELIMITER: &str = ",";
const SMALL_CHUNK_SIZE: u32 = 2;
const STRESS_CHUNK_SIZE: u32 = 16_384;
const STREAMING_THRESHOLD_MB: u64 = 0;
const STREAMING_MAX_CHUNK_MEMORY_MB: u64 = 50;
const PASSTHROUGH_NODE_ID: &str = "pass";
const ONE_MB: u64 = 1_048_576;
const ONE_MB_PLUS_ONE_KB: u64 = 1_049_600;
const TEN_MB: u64 = 10_485_760;
const SIXTY_FOUR_GB_KB: u64 = 67_108_864;

// ── Helpers ─────────────────────────────────────────────────────────

fn test_temp_dir() -> TempDir {
    let scratch_root = Path::new("target/tmp");
    fs::create_dir_all(scratch_root).expect("create streaming stress scratch directory");
    tempfile::Builder::new()
        .tempdir_in(scratch_root)
        .expect("create tempdir")
}

fn path_string(path: &Path) -> String {
    path.to_string_lossy().to_string()
}

fn relative_output_path(dir: &TempDir, file_name: &str) -> String {
    let path = dir.path().join(file_name);
    let current_dir = std::env::current_dir().expect("current directory should resolve");
    match path.strip_prefix(&current_dir) {
        Ok(relative_path) => path_string(relative_path),
        Err(_) => path_string(&path),
    }
}

fn passthrough_node(id: &str) -> Node {
    let mut node = Node::new((id).try_into().expect("valid fixture ID"), id);
    node.input_source = InputSource::File;
    node
}

fn streaming_exec_options(chunk_size: u32) -> ExecutionOptions {
    ExecutionOptions {
        skip_unchanged: false,
        verbose: false,
        enable_cache: false,
        cache: Default::default(),
        enable_streaming: true,
        streaming_config: Some(StreamingConfig {
            enabled: false,
            chunk_size,
            auto_streaming_threshold_mb: STREAMING_THRESHOLD_MB,
            show_progress: true,
            max_chunk_memory_mb: STREAMING_MAX_CHUNK_MEMORY_MB,
        }),
        track_memory: false,
        enable_type_inference: false,
        dry_run: false,
        enable_memory_budget: false,
        memory_budget_mb: None,
        max_output_rows: None,
        max_output_estimated_bytes: None,
        enable_parallel: false,
        parallel_config: None,
        fully_lazy_execution: true,
        allow_output_overwrite: false,
        input_load_policy: None,
        execution_timestamp: None,
        execution_facts: None,
        require_explicit_execution_timestamp: false,
        extension_policy: Default::default(),
        provider_host: None,
    }
}

fn write_csv_to_dir(dir: &TempDir, name: &str, content: &str) -> String {
    let path = dir.path().join(name);
    let mut file = File::create(&path).expect("create test CSV");
    file.write_all(content.as_bytes()).expect("write test CSV");
    path.to_string_lossy().to_string()
}

fn make_streaming_pipeline(input: &str, output: &str) -> Pipeline {
    let mut pipeline = Pipeline::new();
    pipeline.io = IoConfig {
        input: seaglass_kernel::pipeline::InputEndpoint::Files(vec![input.to_string()]),
        output: seaglass_kernel::pipeline::OutputEndpoint::File(output.to_string()),
        input_format: ParsedFileFormat::Csv,
        output_format: ParsedFileFormat::Csv,
        delimiter: CSV_DELIMITER.to_string(),
        excel_sheet_name: None,
        has_header: true,
        parquet_options: None,
        ..Default::default()
    };
    pipeline.pipeline = vec![passthrough_node(PASSTHROUGH_NODE_ID)];
    pipeline
}

// ── T1.2: VmRSS memory measurement (Linux-only) ────────────────────

/// Read current VmRSS from /proc/self/status in kilobytes.
/// Returns `None` on non-Linux or if the file cannot be parsed.
fn read_vm_rss_kb() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            let trimmed = rest.trim().trim_end_matches("kB").trim();
            return trimmed.parse::<u64>().ok();
        }
    }
    None
}

#[test]
fn vm_rss_helper_returns_reasonable_value() {
    let rss_kb = match read_vm_rss_kb() {
        Some(v) => v,
        None => {
            eprintln!("Skipping VmRSS test: not on Linux or /proc/self/status unavailable");
            return;
        }
    };
    // A running test process should use at least 1 MB of RSS
    assert!(
        rss_kb > 1024,
        "VmRSS should be > 1 MB for a running process, got {} kB",
        rss_kb
    );
    // And less than 64 GB (sanity upper bound)
    assert!(
        rss_kb < SIXTY_FOUR_GB_KB,
        "VmRSS looks unreasonably large: {} kB",
        rss_kb
    );
}

// ── T1.1: Synthetic data generator ──────────────────────────────────

/// Generate a CSV file of approximately `target_bytes` in the given directory.
/// Returns the path to the generated file.
fn generate_csv(dir: &TempDir, name: &str, target_bytes: u64) -> String {
    let path = dir.path().join(name);
    let mut file = File::create(&path).expect("create generated CSV");
    let header = "id,name,value,category\n";
    file.write_all(header.as_bytes()).expect("write CSV header");

    let mut written: u64 = header.len() as u64;
    let mut row_id: u64 = 0;
    while written < target_bytes {
        let row = format!(
            "{},row_{},{},cat_{}\n",
            row_id,
            row_id,
            row_id % 10_000,
            row_id % 5
        );
        file.write_all(row.as_bytes()).expect("write CSV row");
        written += row.len() as u64;
        row_id += 1;
    }
    path.to_string_lossy().to_string()
}

#[test]
fn synthetic_csv_generator_produces_correct_size() {
    let dir = test_temp_dir();
    let path = generate_csv(&dir, "test_1mb.csv", ONE_MB);
    let size_bytes = std::fs::metadata(&path).expect("stat generated file").len();
    assert!(
        size_bytes >= ONE_MB,
        "generated file should be >= 1 MB, got {} bytes",
        size_bytes
    );
    assert!(
        size_bytes < ONE_MB_PLUS_ONE_KB,
        "generated file should be close to 1 MB, got {} bytes",
        size_bytes
    );
}

// ── T3.1/T3.2: Memory comparison ────────────────────────────────────

/// Run a pipeline and return (result, peak_rss_kb before, peak_rss_kb after).
fn run_with_rss(
    pipeline: &mut Pipeline,
    chunk_size: u32,
) -> (
    Result<seaglass_pipeline::executor::ExecutionResult, ExecutorError>,
    Option<u64>,
    Option<u64>,
) {
    let rss_before = read_vm_rss_kb();
    let result =
        executor::execute_pipeline_with_options(pipeline, None, streaming_exec_options(chunk_size));
    let rss_after = read_vm_rss_kb();
    (result, rss_before, rss_after)
}

fn eager_exec_options() -> ExecutionOptions {
    ExecutionOptions {
        skip_unchanged: false,
        verbose: false,
        enable_cache: false,
        cache: Default::default(),
        enable_streaming: false,
        streaming_config: None,
        track_memory: false,
        enable_type_inference: false,
        dry_run: false,
        enable_memory_budget: false,
        memory_budget_mb: None,
        max_output_rows: None,
        max_output_estimated_bytes: None,
        enable_parallel: false,
        parallel_config: None,
        fully_lazy_execution: true,
        allow_output_overwrite: false,
        input_load_policy: None,
        execution_timestamp: None,
        execution_facts: None,
        require_explicit_execution_timestamp: false,
        extension_policy: Default::default(),
        provider_host: None,
    }
}

#[test]
fn streaming_vs_eager_rss_at_10mb() {
    let dir = test_temp_dir();
    let input = generate_csv(&dir, "input_10mb.csv", TEN_MB);

    // Streaming path
    let streaming_output = relative_output_path(&dir, "out_streaming.csv");
    let mut streaming_pipeline = make_streaming_pipeline(&input, &streaming_output);
    let (stream_result, stream_rss_before, stream_rss_after) =
        run_with_rss(&mut streaming_pipeline, STRESS_CHUNK_SIZE);
    assert!(
        stream_result.is_ok(),
        "streaming 10 MB should succeed: {:?}",
        stream_result.err()
    );

    // Eager path
    let eager_output = relative_output_path(&dir, "out_eager.csv");
    let mut eager_pipeline = make_streaming_pipeline(&input, &eager_output);
    let rss_before_eager = read_vm_rss_kb();
    let eager_result =
        executor::execute_pipeline_with_options(&mut eager_pipeline, None, eager_exec_options());
    let rss_after_eager = read_vm_rss_kb();
    assert!(
        eager_result.is_ok(),
        "eager 10 MB should succeed: {:?}",
        eager_result.err()
    );

    // Report (informational, not assertion-gated)
    if let (Some(sb), Some(sa), Some(eb), Some(ea)) = (
        stream_rss_before,
        stream_rss_after,
        rss_before_eager,
        rss_after_eager,
    ) {
        let stream_delta = sa.saturating_sub(sb);
        let eager_delta = ea.saturating_sub(eb);
        eprintln!("--- Memory profile (10 MB input) ---");
        eprintln!(
            "Streaming: before={} kB, after={} kB, delta={} kB",
            sb, sa, stream_delta
        );
        eprintln!(
            "Eager:     before={} kB, after={} kB, delta={} kB",
            eb, ea, eager_delta
        );
    }
}

// ── T4.3: Disk-pressure error handling ──────────────────────────────

#[cfg(target_os = "linux")]
#[test]
fn streaming_to_readonly_dir_fails_gracefully() {
    use std::os::unix::fs::PermissionsExt;

    let dir = test_temp_dir();
    let input = write_csv_to_dir(&dir, "input.csv", "name,value\nalice,100\nbob,200\n");

    let readonly_dir = dir.path().join("readonly");
    std::fs::create_dir(&readonly_dir).expect("create readonly dir");
    std::fs::set_permissions(&readonly_dir, std::fs::Permissions::from_mode(0o444))
        .expect("set readonly permissions");

    let output = relative_output_path(&dir, "readonly/output.csv");
    let mut pipeline = make_streaming_pipeline(&input, &output);

    let result = executor::execute_pipeline_with_options(
        &mut pipeline,
        None,
        streaming_exec_options(SMALL_CHUNK_SIZE),
    );

    // Restore permissions so TempDir cleanup works even after the expected write failure.
    if let Err(error) =
        std::fs::set_permissions(&readonly_dir, std::fs::Permissions::from_mode(0o755))
    {
        eprintln!("failed to restore readonly test directory permissions: {error}");
    }

    assert!(
        result.is_err(),
        "writing to readonly dir should return error, not panic"
    );
}

// ── T3.3: Memory budget enforcement ─────────────���──────────────────

#[test]
fn streaming_with_memory_budget_completes_without_panic() {
    let dir = test_temp_dir();
    let input = generate_csv(&dir, "input_1mb.csv", ONE_MB);
    let output = relative_output_path(&dir, "out_budget.csv");

    let mut pipeline = make_streaming_pipeline(&input, &output);
    let mut opts = streaming_exec_options(STRESS_CHUNK_SIZE);
    opts.enable_memory_budget = true;
    opts.memory_budget_mb = Some(256);

    let result = executor::execute_pipeline_with_options(&mut pipeline, None, opts);
    assert!(
        result.is_ok(),
        "streaming with memory budget should succeed for 1 MB input: {:?}",
        result.err()
    );
}
