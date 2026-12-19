const CONFIG_EXIT_CODE: i32 = 3;
const FIXED_EXECUTION_TIMESTAMP: &str = "2026-05-05T00:00:00Z";

fn uppercase_node() -> NodeConfig {
    NodeConfig::single("upper", TransformConfig::simple("UpperCase", "name"))
}

fn pipeline_with_format(
    dir: &std::path::Path,
    format: &str,
) -> (std::path::PathBuf, std::path::PathBuf, std::path::PathBuf) {
    let input = create_csv(dir, "input.csv", &basic_uppercase_input_csv());
    let ext = format;
    let output = dir.join(format!("output.{ext}"));
    let config = PipelineConfig {
        input_path: input.clone(),
        output_path: output.clone(),
        input_format: "csv".to_string(),
        output_format: format.to_string(),
        delimiter: Some(",".to_string()),
        nodes: vec![uppercase_node()],
    };
    let pipeline = create_pipeline(dir, &config);
    (pipeline, input, output)
}

#[test]
fn runner_csv_output() {
    let dir = temp_dir();
    let (pipeline, _input, output) = pipeline_with_format(dir.path(), "csv");

    let result = runner()
        .args([
            "-p",
            pipeline.utf8_or_abort("pipeline path should be UTF-8"),
        ])
        .output_or_abort("runner should start");

    assert_eq!(
        result.status.code(),
        Some(0),
        "exit code should be 0: stderr={}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(output.exists(), "output file should exist");
    let content = read_text(&output, "read csv output");
    assert_text_contains_fixture_output(&content);
}

#[test]
fn runner_parquet_output() {
    let dir = temp_dir();
    let (pipeline, _input, output) = pipeline_with_format(dir.path(), "parquet");

    let result = runner()
        .args([
            "-p",
            pipeline.utf8_or_abort("pipeline path should be UTF-8"),
        ])
        .output_or_abort("runner should start");

    assert_eq!(
        result.status.code(),
        Some(0),
        "exit code should be 0: stderr={}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(output.exists(), "parquet output file should exist");
    assert!(
        must_ok(std::fs::metadata(&output), "read parquet metadata").len() > 0,
        "parquet file should be non-empty"
    );
}

#[test]
fn runner_json_output() {
    let dir = temp_dir();
    let (pipeline, _input, output) = pipeline_with_format(dir.path(), "json");

    let result = runner()
        .args([
            "-p",
            pipeline.utf8_or_abort("pipeline path should be UTF-8"),
        ])
        .output_or_abort("runner should start");

    assert_eq!(
        result.status.code(),
        Some(0),
        "exit code should be 0: stderr={}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(output.exists(), "json output file should exist");
    let content = read_text(&output, "read json output");
    assert_text_contains_fixture_output(&content);
}

#[test]
fn runner_output_path_overrides_only_path_not_format() {
    let dir = temp_dir();
    let (pipeline, _input, _output) = pipeline_with_format(dir.path(), "csv");
    let override_output = dir.path().join("mismatched.json");

    let result = runner()
        .args([
            "-p",
            pipeline.utf8_or_abort("pipeline path should be UTF-8"),
            "-o",
            override_output.utf8_or_abort("override output path should be UTF-8"),
        ])
        .output_or_abort("runner should start");

    assert_eq!(
        result.status.code(),
        Some(0),
        "exit code should be 0: stderr={}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(
        override_output.exists(),
        "override output file should exist"
    );
    let content = read_text(&override_output, "read override output");
    assert_text_contains_fixture_output(&content);
}

#[test]
fn runner_unsupported_output_format_reports_config_failure_and_no_output() {
    let dir = temp_dir();
    let (pipeline, _input, output) = pipeline_with_format(dir.path(), "txt");
    let status_file = dir.path().join("unsupported-output-report.json");
    let receipt = dir.path().join("unsupported-output-receipt.json");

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

    assert_eq!(
        result.status.code(),
        Some(CONFIG_EXIT_CODE),
        "stderr={}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(
        !output.exists(),
        "unsupported output format should not create the requested output file"
    );
    assert!(
        !receipt.exists(),
        "pre-execution failure should not write an audit receipt"
    );
    let report_text = read_text(&status_file, "read unsupported output report");
    let report_json: serde_json::Value = must_ok(
        serde_json::from_str(&report_text),
        "unsupported output report should be valid JSON",
    );
    assert_error_report_json_schema(&report_json);
    assert_eq!(report_json["error"]["kind"], "pipeline");
    let message = must_some(
        report_json["error"]["message"].as_str(),
        "unsupported output error message should decode as string",
    );
    assert!(
        message.contains("output_format"),
        "unsupported output error should mention the invalid output format contract: {message}"
    );
}

#[test]
fn runner_missing_input_writes_an_input_error_report() {
    // A scheduler reads `--report-json` instead of parsing the runner's stderr, so the
    // missing-input exit (2) must still leave a report naming the failure kind.
    let dir = temp_dir();
    let config = PipelineConfig::csv_single(
        &dir.path().join("missing.csv"),
        &dir.path().join("out.csv"),
        uppercase_node(),
    );
    let pipeline = create_pipeline(dir.path(), &config);
    let status_file = dir.path().join("missing-input-report.json");

    let result = runner()
        .args([
            "-p",
            pipeline.utf8_or_abort("pipeline path should be UTF-8"),
            "--report-json",
            status_file.utf8_or_abort("status_file path should be UTF-8"),
        ])
        .output_or_abort("runner should start");

    assert_eq!(result.status.code(), Some(2), "{}", String::from_utf8_lossy(&result.stderr));
    let report: serde_json::Value = must_ok(
        serde_json::from_str(&read_text(&status_file, "read missing input report")),
        "missing input report should be valid JSON",
    );
    assert_eq!(report["status"], "error");
    assert_eq!(report["error"]["kind"], "input");
    let message = must_some(
        report["error"]["message"].as_str(),
        "missing input message should decode as string",
    );
    assert!(message.contains("Input file not found"), "{message}");
}

#[test]
fn runner_verbose_names_a_streaming_fallback() {
    // `docs/operator-audit-receipts.md`: `--verbose` prints the plan decisions because the runner
    // installs no tracing subscriber. A barrier node makes `--enable-streaming` fall back to
    // chunked-output compatibility; the plan line alone showed the mode, not why.
    let dir = temp_dir();
    create_csv(dir.path(), "input.csv", "n\n1\n2\n3\n");
    write_text(
        &dir.path().join("sql.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["input.csv"], "output_file": "out.csv" },
            "pipeline": [{
                "id": "n0", "name": "N", "input_source": "original",
                "transformations": [{
                    "type": "SqlQuery", "column": "*", "description": "",
                    "enabled": true,
                    "params": { "query": "SELECT SUM(n) AS total FROM input" },
                    "order": 0,
                }],
            }],
        })
        .to_string(),
        "write a barrier streaming pipeline",
    );

    let result = runner()
        .current_dir(dir.path())
        .args(["-p", "sql.json", "--enable-streaming", "--verbose"])
        .output_or_abort("stream a barrier pipeline verbosely");

    let stderr = String::from_utf8_lossy(&result.stderr);
    assert_eq!(
        result.status.code(),
        Some(0),
        "stderr={stderr}"
    );
    assert!(
        stderr.contains("Plan: streaming fallback: source-bounded streaming does not yet support barrier transformations"),
        "the fallback must name its reason: {stderr}"
    );
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the barrier output"),
        "total\n6\n"
    );
}

fn provider_pipeline(dir: &std::path::Path, source: &str, sink: &str, provider: &str) -> std::path::PathBuf {
    let config = PipelineConfig {
        input_path: dir.join("not-used.csv"),
        output_path: dir.join("not-used.csv"),
        input_format: "parquet".to_string(),
        output_format: "parquet".to_string(),
        delimiter: None,
        nodes: vec![uppercase_node()],
    };
    let ncl = build_pipeline_ncl(&config);
    let source_endpoint = format!(
        "    source_endpoint = {{ provider = {provider:?}, endpoint = \"read_local_artifact\", params = {{ path = {source:?}, format = \"parquet\" }} }},"
    );
    let sink_endpoint = format!(
        "    sink_endpoint = {{ provider = \"seaglass-local-file\", endpoint = \"write_local_artifact\", params = {{ path = {sink:?}, format = \"parquet\" }} }},"
    );
    let ncl = ncl.lines()
        .filter(|line| !line.trim_start().starts_with("output_file = "))
        .map(|line| {
            if line.trim_start().starts_with("input_files = ") {
                "    input_files = [],".to_string()
            } else if line.trim_start().starts_with("output_format = ") {
                format!("{source_endpoint}\n{sink_endpoint}\n{line}")
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>().join("\n");
    let pipeline = dir.join("provider-pipeline.ncl");
    write_text(&pipeline, &ncl, "write provider pipeline");
    pipeline
}

#[test]
fn runner_explicit_local_provider_reads_and_publishes_parquet() {
    use polars::prelude::{df, ParquetCompression, ParquetReader, ParquetWriter, SerReader};

    let dir = temp_dir();
    let root = dir.path().join("provider-root");
    must_ok(std::fs::create_dir(&root), "create provider root");
    let mut input = must_ok(df!["name" => ["alice", "bob"]], "build Parquet source");
    let mut file = must_ok(std::fs::File::create(root.join("source.parquet")), "open Parquet source");
    must_ok(ParquetWriter::new(&mut file).with_compression(ParquetCompression::Snappy).finish(&mut input), "write Parquet source");
    drop(file);
    let pipeline = provider_pipeline(dir.path(), "source.parquet", "result.parquet", "seaglass-local-file");
    let result = runner()
        .args(["--pipeline", pipeline.utf8_or_abort("pipeline"), "--provider-root", root.utf8_or_abort("provider root")])
        .output_or_abort("run local provider pipeline");
    assert_eq!(result.status.code(), Some(0), "stderr={}", String::from_utf8_lossy(&result.stderr));
    let file = must_ok(std::fs::File::open(root.join("result.parquet")), "open provider sink");
    let frame = must_ok(ParquetReader::new(file).finish(), "read provider sink");
    assert_eq!(frame.height(), 2);
    assert_eq!(must_ok(frame.column("name"), "read name column").str().expect("string column").get(0), Some("ALICE"));
}

#[test]
fn runner_local_provider_denies_missing_grant_unknown_provider_and_outside_root() {
    let dir = temp_dir();
    let root = dir.path().join("provider-root");
    must_ok(std::fs::create_dir(&root), "create provider root");
    let outside = dir.path().join("outside.parquet");
    let no_grant = provider_pipeline(dir.path(), "source.parquet", "result.parquet", "seaglass-local-file");
    let result = runner().args(["--pipeline", no_grant.utf8_or_abort("pipeline")])
        .output_or_abort("run ungranted provider pipeline");
    assert!(!result.status.success(), "ungranted source must fail");
    assert!(!root.join("result.parquet").exists());

    let unknown = provider_pipeline(dir.path(), "source.parquet", "result.parquet", "another-provider");
    let result = runner().args(["--pipeline", unknown.utf8_or_abort("pipeline"), "--provider-root", root.utf8_or_abort("provider root")])
        .output_or_abort("run unknown provider pipeline");
    assert!(!result.status.success(), "unregistered provider must fail");
    assert!(!root.join("result.parquet").exists());

    let escaped = provider_pipeline(dir.path(), "source.parquet", "../outside.parquet", "seaglass-local-file");
    let result = runner().args(["--pipeline", escaped.utf8_or_abort("pipeline"), "--provider-root", root.utf8_or_abort("provider root")])
        .output_or_abort("run escaped provider sink");
    assert!(!result.status.success(), "sink outside approved root must fail");
    assert!(!outside.exists());
}

#[test]
fn runner_local_provider_sink_publishes_new_files_only() {
    // `--provider-root` admits a sink "under this existing directory (no overwrite)", and the
    // connector continues to refuse an existing artifact even with `--overwrite`.
    use polars::prelude::{df, ParquetCompression, ParquetWriter};

    let dir = temp_dir();
    let root = dir.path().join("provider-root");
    must_ok(std::fs::create_dir(&root), "create provider root");
    let mut input = must_ok(df!["name" => ["alice"]], "build Parquet source");
    let mut file = must_ok(
        std::fs::File::create(root.join("source.parquet")),
        "open Parquet source",
    );
    must_ok(
        ParquetWriter::new(&mut file)
            .with_compression(ParquetCompression::Snappy)
            .finish(&mut input),
        "write Parquet source",
    );
    drop(file);

    let pipeline = provider_pipeline(dir.path(), "source.parquet", "result.parquet", "seaglass-local-file");
    let first = runner()
        .args([
            "--pipeline",
            pipeline.utf8_or_abort("pipeline"),
            "--provider-root",
            root.utf8_or_abort("provider root"),
        ])
        .output_or_abort("publish through the provider sink");
    assert_eq!(
        first.status.code(),
        Some(0),
        "stderr={}",
        String::from_utf8_lossy(&first.stderr)
    );

    for extra in [None, Some("--overwrite")] {
        let mut command = runner();
        command.args([
            "--pipeline",
            pipeline.utf8_or_abort("pipeline"),
            "--provider-root",
            root.utf8_or_abort("provider root"),
        ]);
        if let Some(flag) = extra {
            command.arg(flag);
        }
        let result = command.output_or_abort("republish through the provider sink");
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(!result.status.success(), "{extra:?} must still refuse: {stderr}");
        assert!(
            stderr.contains("refuses an existing artifact; it publishes new files only"),
            "{extra:?}: {stderr}"
        );
    }
}

#[test]
fn runner_local_provider_rejects_source_escape_and_file_source_conflict() {
    let dir = temp_dir();
    let root = dir.path().join("provider-root");
    must_ok(std::fs::create_dir(&root), "create provider root");
    let escaped = provider_pipeline(dir.path(), "../outside.parquet", "result.parquet", "seaglass-local-file");
    let result = runner().args(["--pipeline", escaped.utf8_or_abort("pipeline"), "--provider-root", root.utf8_or_abort("provider root")])
        .output_or_abort("run escaped provider source");
    assert!(!result.status.success(), "source outside approved root must fail");
    assert!(!root.join("result.parquet").exists());

    let pipeline = provider_pipeline(dir.path(), "source.parquet", "result.parquet", "seaglass-local-file");
    let input = dir.path().join("additional.csv");
    write_text(&input, "name\nalice\n", "write conflicting file source");
    let result = runner().args([
        "--pipeline", pipeline.utf8_or_abort("pipeline"),
        "--provider-root", root.utf8_or_abort("provider root"),
        "--input", input.utf8_or_abort("conflicting input"),
    ]).output_or_abort("run conflicting source pipeline");
    assert!(!result.status.success(), "file source and provider source must conflict");
    assert!(!root.join("result.parquet").exists());
}

#[test]
fn runner_local_provider_requires_existing_directory_grant() {
    let dir = temp_dir();
    let pipeline = provider_pipeline(dir.path(), "source.parquet", "result.parquet", "seaglass-local-file");
    let missing_root = dir.path().join("missing-root");
    let result = runner().args([
        "--pipeline", pipeline.utf8_or_abort("pipeline"),
        "--provider-root", missing_root.utf8_or_abort("missing root"),
    ]).output_or_abort("run with missing provider root");
    assert!(!result.status.success(), "nonexistent --provider-root must fail");
    assert!(!missing_root.exists(), "CLI must not create its own provider root");
}
