// Full end-to-end pipeline tests.
//
// Each test exercises a realistic multi-step pipeline scenario:
// multi-node DAGs, output modes, where clauses, validations, and
// data integrity checks on the final output.

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn must_ok<T, E: std::fmt::Display>(result: Result<T, E>, context: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => {
            assert!(false, "{context}: {error}");
            std::process::abort();
        }
    }
}

fn must_some<T>(option: Option<T>, context: &str) -> T {
    match option {
        Some(value) => value,
        None => {
            assert!(false, "{context}");
            std::process::abort();
        }
    }
}

trait CommandTestExt {
    fn output_or_abort(&mut self, context: &str) -> std::process::Output;
}

impl CommandTestExt for std::process::Command {
    fn output_or_abort(&mut self, context: &str) -> std::process::Output {
        must_ok(self.output(), context)
    }
}

trait PathTestExt {
    fn utf8_or_abort(&self, context: &str) -> &str;
}

impl PathTestExt for std::path::Path {
    fn utf8_or_abort(&self, context: &str) -> &str {
        if let Ok(relative) = self.strip_prefix(project_root()) {
            return Box::leak(relative.to_string_lossy().into_owned().into_boxed_str());
        }
        must_some(self.to_str(), context)
    }
}

fn temp_dir() -> tempfile::TempDir {
    let root = project_root().join(".seaglass-test-tmp/seaglass-cli-e2e-tests");
    must_ok(
        std::fs::create_dir_all(&root),
        "create CLI e2e test temporary root",
    );
    must_ok(
        tempfile::Builder::new().prefix("case-").tempdir_in(root),
        "create temporary directory",
    )
}

fn read_text(path: &std::path::Path, context: &str) -> String {
    must_ok(std::fs::read_to_string(path), context)
}

fn run_pipeline_command(
    ncl: &std::path::Path,
    input_csv: &std::path::Path,
    output_csv: &std::path::Path,
) -> std::process::Output {
    cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert pipeline path to UTF-8"),
            "-i",
            input_csv.utf8_or_abort("convert input CSV path to UTF-8"),
            "-o",
            output_csv.utf8_or_abort("convert output CSV path to UTF-8"),
        ])
        .output_or_abort("run pipeline CLI command")
}

struct SingleNodeStep<'a> {
    dir: &'a std::path::Path,
    pipeline_name: &'a str,
    input_path: &'a std::path::Path,
    output_path: &'a std::path::Path,
    input_format: &'a str,
    output_format: &'a str,
    transform: TransformConfig,
}

fn run_named_single_node_step(step: SingleNodeStep<'_>) -> std::process::Output {
    let config = PipelineConfig {
        input_path: step.input_path.to_path_buf(),
        output_path: step.output_path.to_path_buf(),
        input_format: step.input_format.into(),
        output_format: step.output_format.into(),
        delimiter: None,
        nodes: vec![NodeConfig::single("n1", step.transform)],
    };
    let ncl = create_named_pipeline(step.dir, step.pipeline_name, &config);
    run_pipeline_command(&ncl, step.input_path, step.output_path)
}

fn read_optional_output(path: &std::path::Path) -> Option<String> {
    if path.exists() {
        Some(read_text(path, "read optional pipeline output"))
    } else {
        None
    }
}

fn run_generate_data_command(
    pipeline: &std::path::Path,
    out_csv: &std::path::Path,
    summary_json: &std::path::Path,
) -> std::process::Output {
    run_generate_data_command_with_mode(pipeline, out_csv, summary_json, "valid")
}

fn run_generate_data_command_with_mode(
    pipeline: &std::path::Path,
    out_csv: &std::path::Path,
    summary_json: &std::path::Path,
    mode: &str,
) -> std::process::Output {
    cli()
        .args([
            "generate-data",
            "--pipeline",
            pipeline.utf8_or_abort("convert synthetic pipeline path to UTF-8"),
            "--rows",
            "4",
            "--seed",
            "20260508",
            "--mode",
            mode,
            "--out",
            out_csv.utf8_or_abort("convert synthetic output CSV path to UTF-8"),
            "--summary-json",
            summary_json.utf8_or_abort("convert synthetic summary path to UTF-8"),
            // Each mode rewrites the same fixture paths on purpose.
            "--overwrite",
        ])
        .output_or_abort("run generate-data CLI command")
}

fn synthetic_status_literal_pipeline(dir: &std::path::Path, literal: &str) -> std::path::PathBuf {
    create_named_pipeline(
        dir,
        &format!("status-{literal}.ncl"),
        &PipelineConfig::csv_single(
            &dir.join("unused-input.csv"),
            &dir.join("unused-output.csv"),
            NodeConfig::multi("passthrough", vec![]).with_validations(vec![
                ValidationBlock::strict(
                    "status literal",
                    &format!("status = '{literal}'"),
                    "status must retain the required literal",
                ),
            ]),
        ),
    )
}

fn assert_synthetic_csv_rejection_preserves_outputs(
    dir: &std::path::Path,
    pipeline: &std::path::Path,
    case: &str,
    mode: &str,
) {
    let csv = dir.join(format!("existing-{case}-{mode}.csv"));
    let summary = dir.join(format!("existing-{case}-{mode}.json"));
    let prior_csv = "status\npreserved\n";
    let prior_summary = "{\"preserved\":true}\n";
    write_text(&csv, prior_csv, "seed preexisting CSV");
    write_text(&summary, prior_summary, "seed preexisting summary");
    let rejected = run_generate_data_command_with_mode(pipeline, &csv, &summary, mode);
    assert_eq!(
        rejected.status.code(),
        Some(3),
        "{case}/{mode} must reject CSV inference mismatch as invalid arguments: {}",
        String::from_utf8_lossy(&rejected.stderr)
    );
    assert_eq!(read_text(&csv, "read preserved CSV"), prior_csv);
    assert_eq!(read_text(&summary, "read preserved summary"), prior_summary);

    let parent = dir.join(format!("uncreated-{case}-{mode}"));
    let rejected = run_generate_data_command_with_mode(
        pipeline,
        &parent.join("csv/input.csv"),
        &parent.join("summary/result.json"),
        mode,
    );
    assert_eq!(
        rejected.status.code(),
        Some(3),
        "{case}/{mode} must reject before creating output parents: {}",
        String::from_utf8_lossy(&rejected.stderr)
    );
    assert!(!parent.exists(), "rejection must not create output parents");
}

fn parse_json(path: &std::path::Path, context: &str) -> serde_json::Value {
    must_ok(serde_json::from_str(&read_text(path, context)), context)
}

fn assert_synthetic_cli_summary(path: &std::path::Path, output_path: &std::path::Path) {
    assert_synthetic_cli_summary_for_mode(path, output_path, "valid");
}

fn assert_synthetic_cli_summary_for_mode(
    path: &std::path::Path,
    output_path: &std::path::Path,
    mode: &str,
) {
    let summary = parse_json(path, "parse synthetic summary JSON");
    assert_eq!(summary["dataset"], "pipeline-input");
    assert_eq!(summary["rows"], 4);
    assert_eq!(summary["seed"], 20260508_u64);
    assert_eq!(summary["mode"], mode);
    assert_eq!(summary["output_format"], "csv");
    assert_eq!(summary["csv_formula_policy"], "escape");
    assert_eq!(
        summary["output"],
        output_path.utf8_or_abort("convert generated output path to UTF-8")
    );
    let Some(columns) = summary["columns"].as_array() else {
        assert!(false, "summary columns should be an array: {summary}");
        return;
    };
    assert_eq!(columns.len(), 3, "summary should describe inferred columns");
    assert!(columns.iter().any(|column| column == "amount"));
    assert!(columns.iter().any(|column| column == "name"));
    assert!(columns.iter().any(|column| column == "status"));
    assert_eq!(summary["warnings"].as_array().map(Vec::len), Some(0));
}

fn assert_generated_cli_csv(content: &str) {
    assert!(
        content.starts_with("amount,name,status\n"),
        "generated CSV should include inferred header: {content}"
    );
    let rows: Vec<&str> = content.lines().skip(1).collect();
    assert_eq!(rows.len(), 4, "generated CSV should contain requested rows");
    for row in rows {
        let fields: Vec<&str> = row.split(',').collect();
        assert_eq!(
            fields.len(),
            3,
            "generated row should have three fields: {row}"
        );
        let amount = must_ok(fields[0].parse::<i64>(), "parse generated amount");
        assert!(
            (10..=12).contains(&amount),
            "amount should satisfy inferred range: {row}"
        );
        assert!(!fields[1].is_empty(), "name should be generated: {row}");
        assert!(
            matches!(fields[2], "new" | "paid"),
            "status should satisfy inferred enum: {row}"
        );
    }
}
