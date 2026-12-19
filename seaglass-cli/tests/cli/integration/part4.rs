#[test]
fn run_pipeline_missing_pipeline_file() {
    let out = cli()
        .args([
            "-p",
            "/tmp/nonexistent_seaglass_pipeline.ncl",
            "-i",
            "whatever.csv",
            "-o",
            "out.csv",
        ])
        .output_or_abort("run cli command");

    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_ne!(stderr, "", "should print an error: {stderr}");
}

#[test]
fn run_pipeline_missing_input_file() {
    let dir = temp_dir();
    // Pipeline points to a non-existent input CSV
    let missing_csv = dir.path().join("missing.csv");
    let out_csv = dir.path().join("out.csv");
    let ncl = create_pipeline(dir.path(), &missing_csv, &out_csv);

    let out = cli()
        .args(["-p", ncl.utf8_or_abort("convert test path to UTF-8")])
        .output_or_abort("run cli command");

    assert!(!out.status.success());
}

#[test]
fn run_pipeline_verbose() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\n");
    let out_csv = dir.path().join("out.csv");
    let ncl = create_pipeline(dir.path(), &csv, &out_csv);
    debug_assert!(
        ncl.exists(),
        "pipeline fixture should exist before verbose run"
    );

    let out = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out_csv.utf8_or_abort("convert test path to UTF-8"),
            "-v",
        ])
        .output_or_abort("run cli command");

    assert!(
        out.status.success(),
        "verbose run should succeed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_contains_any(
        &stdout,
        &["Input data loaded", "execution complete"],
        "verbose should show details",
    );
}

#[test]
fn run_pipeline_save_sg() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\n");
    let out_csv = dir.path().join("out.csv");
    let sg_path = dir.path().join("saved.sg");
    let ncl = create_pipeline(dir.path(), &csv, &out_csv);

    let out = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out_csv.utf8_or_abort("convert test path to UTF-8"),
            "--save-sg",
            sg_path.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");

    assert!(
        out.status.success(),
        "save-sg should succeed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(sg_path.exists(), ".sg file should be saved");
    assert!(
        metadata_len(&sg_path, "read saved .sg metadata") > 0,
        ".sg file should not be empty"
    );
}

#[test]
fn run_pipeline_validate_contracts() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\n");
    let out_csv = dir.path().join("out.csv");
    let ncl = create_pipeline(dir.path(), &csv, &out_csv);
    debug_assert!(
        ncl.exists(),
        "pipeline fixture should exist before contract run"
    );

    let out = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out_csv.utf8_or_abort("convert test path to UTF-8"),
            "--validate-contracts",
        ])
        .output_or_abort("run cli command");

    assert!(
        out.status.success(),
        "contract validation should pass for valid pipeline: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_contains_any(
        &stdout,
        &["Contract validation passed", "OK"],
        "should show contract validation result",
    );
}

#[test]
fn validate_contracts_turns_a_typo_into_a_stop_and_validate_agrees() {
    // `--validate-contracts` exists to stop on a parameter the transformation ignores; only its
    // passing case was tested, and `validate` refuses the same fixture.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "price\n1.234\n");
    write_text(
        &dir.path().join("typo.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{
                "id": "a", "name": "A", "input_source": "original",
                "transformations": [{
                    "type": "Round", "column": "price", "description": "", "enabled": true,
                    "params": { "decimal": "1" }, "order": 0,
                }],
            }],
        })
        .to_string(),
        "write a pipeline with a misspelled parameter",
    );

    let validate = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["validate", "-p", "typo.json"])
        .output_or_abort("validate the pipeline with a misspelled parameter");
    let stderr = String::from_utf8_lossy(&validate.stderr);
    assert_eq!(validate.status.code(), Some(3), "{stderr}");
    assert!(stderr.contains("unknown parameter 'decimal'"), "{stderr}");

    let stopped = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["-p", "typo.json", "--validate-contracts"])
        .output_or_abort("run with --validate-contracts");
    let stderr = String::from_utf8_lossy(&stopped.stderr);
    assert_eq!(stopped.status.code(), Some(3), "{stderr}");
    assert!(stderr.contains("unknown parameter 'decimal'"), "{stderr}");
    assert!(
        !dir.path().join("out.csv").exists(),
        "a stopped run publishes nothing"
    );

    let warned = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["-p", "typo.json"])
        .output_or_abort("run without --validate-contracts");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&warned.stdout),
        String::from_utf8_lossy(&warned.stderr)
    );
    assert!(warned.status.success(), "{log}");
    assert!(
        log.contains(
            "this run does not check them: [a] Round.decimal: unknown parameter 'decimal'"
        ),
        "{log}"
    );
}

// ---------------------------------------------------------------------------
// validate subcommand with .sg format
// ---------------------------------------------------------------------------

#[test]
fn rejected_log_file_alias_leaves_the_declared_input_untouched() {
    // `--log-file` opens before the pipeline loads, so a log path that aliases a declared
    // input was only rejected after the "Logging to file" line was appended to the input.
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "id,s\n1,a\n2,b\n");
    let out_csv = dir.path().join("out.csv");
    let pipeline = dir.path().join("log_alias.json");
    write_text(
        &pipeline,
        &serde_json::json!({
            "version": "0.1.0",
            "io": {
                "input_files": [csv.utf8_or_abort("convert test path to UTF-8")],
                "output_file": out_csv.utf8_or_abort("convert test path to UTF-8"),
            },
            "pipeline": [{
                "id": "n1", "name": "N", "input_source": "original",
                "transformations": [{
                    "type": "UpperCase", "column": "s", "description": "", "enabled": true,
                    "params": {}, "order": 0,
                }],
            }],
        })
        .to_string(),
        "write a pipeline whose input becomes the log file",
    );
    let before = read_text(&csv, "read the input before the rejected run");

    let out = cli()
        .args([
            "-p",
            pipeline.utf8_or_abort("convert test path to UTF-8"),
            "--log-file",
            csv.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run with a log file that aliases the declared input");

    assert_eq!(out.status.code(), Some(3), "{:?}", out);
    assert_eq!(
        read_text(&csv, "read the input after the rejected run"),
        before,
        "a rejected invocation must not append its log line to the input"
    );
}

#[test]
fn corrupt_preserves_pipeline_reports_one_data_loading_prefix() {
    // `PipelineFormatError` already renders "Data loading failed: ...", and the file
    // loader prefixed it again, so a corrupt `.prb` read
    // "Data loading failed: Data loading failed: Preserves pipeline codec failed: ...".
    let dir = temp_dir();
    let corrupt = dir.path().join("corrupt.prb");
    write_text(&corrupt, "not a preserves document", "write a corrupt .prb");

    let out = cli()
        .args([
            "validate",
            "-p",
            corrupt.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("validate a corrupt .prb");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    assert_eq!(out.status.code(), Some(3), "{log}");
    assert!(log.contains("Data loading failed:"), "{log}");
    assert!(
        !log.contains("Data loading failed: Data loading failed"),
        "{log}"
    );
}

#[test]
fn verbose_validate_prints_counts_that_read_naturally() {
    // The detail block said "Validation rules: 1 validations".
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "id,amount\n1,5\n");
    let out_csv = dir.path().join("out.csv");
    let pipeline = dir.path().join("verbose.json");
    write_text(
        &pipeline,
        &serde_json::json!({
            "version": "0.1.0",
            "io": {
                "input_files": [csv.utf8_or_abort("convert test path to UTF-8")],
                "output_file": out_csv.utf8_or_abort("convert test path to UTF-8"),
            },
            "pipeline": [{
                "id": "n1", "name": "N", "input_source": "original",
                "transformations": [{
                    "type": "UpperCase", "column": "id", "description": "", "enabled": true,
                    "params": {}, "order": 0,
                }],
                "validations": [{
                    "name": "small", "expression": "amount < 100", "column": "amount",
                    "active": true, "enabled": true, "error_message": "too big",
                    "mode": "warn", "order": 0,
                }],
            }],
        })
        .to_string(),
        "write a pipeline with one validation",
    );

    let out = cli()
        .args([
            "validate",
            "-p",
            pipeline.utf8_or_abort("convert test path to UTF-8"),
            "-v",
        ])
        .output_or_abort("validate a pipeline verbosely");
    let stdout = String::from_utf8_lossy(&out.stdout);

    assert!(out.status.success(), "{stdout}");
    assert!(stdout.contains("Validation rules: 1"), "{stdout}");
    assert!(stdout.contains("Enabled validations: 1"), "{stdout}");
}

#[test]
fn validate_sg_file() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\n");
    // `validate` applies the sink's output path policy, so the fixture names a relative output.
    let ncl = create_pipeline(dir.path(), &csv, std::path::Path::new("out.csv"));
    let sg = dir.path().join("pipeline.sg");

    // First convert to .sg
    let convert_out = cli()
        .args([
            "convert",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            sg.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");
    assert!(convert_out.status.success(), "convert should succeed first");

    // Then validate the .sg
    let out = cli()
        .args([
            "validate",
            "-p",
            sg.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");

    assert!(
        out.status.success(),
        "validate .sg should succeed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_contains_any(&stdout, &["OK", "valid"], "validate .sg should succeed");
}

fn write_generation_output_schema(dir: &std::path::Path) {
    write_text(
        &dir.join("schema.json"),
        r#"{
            "name": "destination-admission",
            "columns": [{"name": "amount", "primitive_type": "integer",
                         "integer_range": {"min": 7, "max": 7}}]
        }"#,
        "write generation output schema",
    );
}

fn generate_to_outputs(dir: &std::path::Path, csv: &str, summary: &str) -> std::process::Output {
    cli()
        .current_dir(dir)
        .env_remove("SEAGLASS_LIB_PATH")
        .args([
            "generate-data",
            "--schema",
            "schema.json",
            "--rows",
            "2",
            "--out",
            csv,
            "--summary-json",
            summary,
        ])
        .output_or_abort("generate CSV and summary outputs")
}

#[test]
fn generate_data_reports_a_file_schema_parent() {
    let dir = temp_dir();
    write_text(
        &dir.path().join("notdir"),
        "file, not a directory",
        "create schema parent file",
    );

    let output = cli()
        .current_dir(dir.path())
        .env_remove("SEAGLASS_LIB_PATH")
        .args([
            "generate-data",
            "--schema",
            "notdir/schema.json",
            "--out",
            "data.csv",
        ])
        .output_or_abort("generate under a file schema parent");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stderr}");
    assert!(
        stderr.contains("--schema parent is not a directory"),
        "{stderr}"
    );
}

#[test]
fn generate_data_reports_a_file_pipeline_parent() {
    let dir = temp_dir();
    write_text(
        &dir.path().join("notdir"),
        "file, not a directory",
        "create pipeline parent file",
    );

    let output = cli()
        .current_dir(dir.path())
        .env_remove("SEAGLASS_LIB_PATH")
        .args([
            "generate-data",
            "--pipeline",
            "notdir/pipeline.ncl",
            "--out",
            "data.csv",
        ])
        .output_or_abort("generate under a file pipeline parent");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stderr}");
    assert!(
        stderr.contains("--pipeline parent is not a directory"),
        "{stderr}"
    );
}

#[test]
fn generate_data_checks_the_csv_extension_before_reading_inputs() {
    let dir = temp_dir();
    let output = cli()
        .current_dir(dir.path())
        .env_remove("SEAGLASS_LIB_PATH")
        .args([
            "generate-data",
            "--schema",
            "missing.json",
            "--out",
            "data.txt",
        ])
        .output_or_abort("generate to a non-CSV destination with a missing schema");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stderr}");
    assert!(stderr.contains("CSV output paths only"), "{stderr}");
    assert!(!stderr.contains("Failed to read input data"), "{stderr}");
}

#[test]
fn generate_data_reports_file_output_parents() {
    let dir = temp_dir();
    write_generation_output_schema(dir.path());
    write_text(
        &dir.path().join("notdir"),
        "file, not a directory",
        "create output parent file",
    );

    for extra in [&[][..], &["--overwrite"][..]] {
        for (flag, path) in [
            ("--out", "notdir/out.csv"),
            ("--summary-json", "notdir/summary.json"),
        ] {
            let mut command = cli();
            command
                .current_dir(dir.path())
                .env_remove("SEAGLASS_LIB_PATH")
                .args(["generate-data", "--schema", "schema.json"]);
            if flag == "--out" {
                command.args(["--out", path]);
            } else {
                command.args(["--out", "data.csv", "--summary-json", path]);
            }
            let output = command
                .args(extra)
                .output_or_abort("generate under a file parent");
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert_eq!(output.status.code(), Some(3), "{flag}: {stderr}");
            assert!(
                stderr.contains("Output parent is not a directory"),
                "{flag}: {stderr}"
            );
        }
    }
}

#[test]
fn generate_data_reports_directory_outputs() {
    let dir = temp_dir();
    write_generation_output_schema(dir.path());
    std::fs::create_dir(dir.path().join("out.csv")).expect("create output directory");
    std::fs::create_dir(dir.path().join("summary.json")).expect("create summary directory");

    for extra in [&[][..], &["--overwrite"][..]] {
        for (flag, path) in [("--out", "out.csv"), ("--summary-json", "summary.json")] {
            let mut command = cli();
            command
                .current_dir(dir.path())
                .env_remove("SEAGLASS_LIB_PATH")
                .args(["generate-data", "--schema", "schema.json"]);
            if flag == "--out" {
                command.args(["--out", path]);
            } else {
                command.args(["--out", "data.csv", "--summary-json", path]);
            }
            let output = command
                .args(extra)
                .output_or_abort("generate onto a directory output");
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert_eq!(output.status.code(), Some(3), "{flag}: {stderr}");
            assert!(
                stderr.contains("must name a file, not a directory"),
                "{flag}: {stderr}"
            );
        }
    }
}

#[test]
fn generate_data_accepts_a_case_insensitive_csv_extension() {
    let dir = temp_dir();
    write_generation_output_schema(dir.path());
    for (out, accepted) in [("data.CSV", true), ("data.Csv", true), ("data.txt", false)] {
        let output = cli()
            .current_dir(dir.path())
            .env_remove("SEAGLASS_LIB_PATH")
            .args(["generate-data", "--schema", "schema.json", "--out", out])
            .output_or_abort("generate to a case-varied CSV extension");
        if accepted {
            assert!(
                output.status.success(),
                "{out}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            let csv = read_text(&dir.path().join(out), "read the generated CSV");
            assert_eq!(csv.lines().next(), Some("amount"), "{out}: {csv}");
        } else {
            assert_eq!(output.status.code(), Some(3), "{out}");
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert!(stderr.contains("CSV output paths only"), "{out}: {stderr}");
            assert!(!dir.path().join(out).exists(), "{out} is not published");
        }
    }
}

#[cfg(unix)]
#[test]
fn generate_data_reports_summary_stdout_failure_after_publication() {
    let dir = temp_dir();
    write_generation_output_schema(dir.path());
    let (reader, writer) = must_ok(
        std::os::unix::net::UnixStream::pair(),
        "create generation summary stdout stream",
    );
    drop(reader);
    let writer: std::os::fd::OwnedFd = writer.into();

    let output = cli()
        .current_dir(dir.path())
        .env_remove("SEAGLASS_LIB_PATH")
        .args([
            "generate-data",
            "--schema",
            "schema.json",
            "--rows",
            "2",
            "--out",
            "data.csv",
        ])
        .stdout(std::process::Stdio::from(writer))
        .output_or_abort("generate with disconnected summary stdout");

    assert_eq!(
        output.status.code(),
        Some(1),
        "summary I/O failure must use the output-error exit code: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        read_text(&dir.path().join("data.csv"), "read published generated CSV"),
        "amount\n7\n7\n"
    );
}

#[cfg(unix)]
#[test]
fn generate_data_summary_file_does_not_require_stdout() {
    let dir = temp_dir();
    write_generation_output_schema(dir.path());
    let (reader, writer) = must_ok(
        std::os::unix::net::UnixStream::pair(),
        "create unused generation stdout stream",
    );
    drop(reader);
    let writer: std::os::fd::OwnedFd = writer.into();

    let output = cli()
        .current_dir(dir.path())
        .env_remove("SEAGLASS_LIB_PATH")
        .args([
            "generate-data",
            "--schema",
            "schema.json",
            "--rows",
            "2",
            "--out",
            "data.csv",
            "--summary-json",
            "summary.json",
        ])
        .stdout(std::process::Stdio::from(writer))
        .output_or_abort("generate with file summary and disconnected stdout");

    assert!(
        output.status.success(),
        "a file summary must not depend on stdout: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        read_text(&dir.path().join("data.csv"), "read published generated CSV"),
        "amount\n7\n7\n"
    );
    let summary: serde_json::Value = must_ok(
        serde_json::from_str(&read_text(
            &dir.path().join("summary.json"),
            "read file summary",
        )),
        "parse generation file summary",
    );
    assert_eq!(summary["dataset"], "destination-admission");
    assert_eq!(summary["rows"], 2);
}

#[test]
fn json_pipeline_keys_the_loader_ignores_are_named_in_a_warning() {
    // The JSON loader ignores unknown keys outside `io`, so a misspelled top-level `pipeline`,
    // a node's `transformation`, or a transformation's `enable` loaded as if absent and the run
    // quietly did less.
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name\nada\n");
    let out_csv = dir.path().join("out.csv");
    let ncl = dir.path().join("branch.ncl");
    write_text(
        &ncl,
        &format!(
            r#"let T = import "transforms.ncl" in
let V = import "validations.ncl" in
{{
  version = "0.1.0",
  io = {{ input_files = ["{input}"], output_file = "{output}" }},
  pipeline = [
    {{ id = "all", name = "All", input_source = "original", transformations = [] }},
    {{ id = "upper", name = "Upper", input_source = "all", transformations = [T.upper "name"],
       validations = V.with_indices [
         V.rule "named" "name IS NOT NULL" "missing" {{ mode = "warn", description = "d" }},
       ] }},
  ],
}}"#,
            input = csv.utf8_or_abort("convert test path to UTF-8"),
            output = out_csv.utf8_or_abort("convert test path to UTF-8"),
        ),
        "write branching pipeline",
    );
    let json = dir.path().join("branch.json");
    let ncl_path = ncl.utf8_or_abort("convert test path to UTF-8");
    let json_path = json.utf8_or_abort("convert test path to UTF-8");
    let converted = cli()
        .args(["convert", ncl_path, json_path])
        .output_or_abort("convert the pipeline to JSON");
    assert!(
        converted.status.success(),
        "{}",
        String::from_utf8_lossy(&converted.stderr)
    );

    // A pass-through node is not a mistake, and `convert` writes only keys the loader reads.
    for path in [ncl_path, json_path] {
        let validated = cli()
            .args(["validate", "-p", path])
            .output_or_abort("validate a well-formed pipeline");
        let stderr = String::from_utf8_lossy(&validated.stderr);
        assert!(validated.status.success(), "{path}: {stderr}");
        assert!(
            !stderr.contains("[WARN]"),
            "{path} is not flagged: {stderr}"
        );
    }

    let mut document: serde_json::Value = must_ok(
        serde_json::from_str(&read_text(&json, "read converted pipeline")),
        "parse converted pipeline",
    );
    document["pipline"] = serde_json::json!([]);
    document["pipeline"][1]["transformation"] = serde_json::json!([]);
    document["pipeline"][1]["transformations"][0]["enable"] = serde_json::json!(false);
    let misspelled = dir.path().join("misspelled.json");
    write_text(
        &misspelled,
        &document.to_string(),
        "write pipeline with misspelled keys",
    );
    let misspelled_path = misspelled.utf8_or_abort("convert test path to UTF-8");
    let expected_keys = [
        "pipline",
        "pipeline.1.transformation",
        "pipeline.1.transformations.0.enable",
    ];
    let names_every_key = |text: &str| {
        text.contains("keys the JSON loader ignores")
            && expected_keys.iter().all(|key| text.contains(key))
    };

    let validated = cli()
        .args(["validate", "-p", misspelled_path])
        .output_or_abort("validate a pipeline with misspelled keys");
    let stderr = String::from_utf8_lossy(&validated.stderr);
    assert!(
        validated.status.success(),
        "validation still passes: {stderr}"
    );
    assert!(
        stderr.contains("[WARN]") && names_every_key(&stderr),
        "{stderr}"
    );

    let ran = cli()
        .args(["-p", misspelled_path, "--overwrite"])
        .output_or_abort("run a pipeline with misspelled keys");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr)
    );
    assert!(ran.status.success(), "the run still succeeds: {log}");
    assert!(log.contains("WARN") && names_every_key(&log), "{log}");

    let headless = std::process::Command::new(env!("CARGO_BIN_EXE_seaglass-run"))
        .current_dir(project_root())
        .args(["-p", misspelled_path, "--overwrite"])
        .output_or_abort("run the headless runner on misspelled keys");
    let stderr = String::from_utf8_lossy(&headless.stderr);
    assert!(headless.status.success(), "{stderr}");
    assert!(
        stderr.contains("Warning:") && names_every_key(&stderr),
        "{stderr}"
    );
}

#[test]
fn a_validation_rule_that_cannot_run_is_reported_as_not_run() {
    // A rule on a column that does not exist checks nothing. In the default collect mode the
    // run still succeeds and the console only said "Validation reported 1 error(s)", which
    // reads as one failing row.
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "id,amount\n1,5\n2,-1\n");
    let out_csv = dir.path().join("out.csv");
    for mode in ["collect", "warn"] {
        let ncl = dir.path().join("rule.ncl");
        write_text(
            &ncl,
            &format!(
                r#"let V = import "validations.ncl" in
{{
  version = "0.1.0",
  io = {{ input_files = ["{input}"], output_file = "{output}" }},
  pipeline = [{{
    id = "n1", name = "N", input_source = "original", transformations = [],
    validations = V.with_indices [
      V.rule "typo" "amout >= 0" "negative" {{ mode = "{mode}", description = "d" }},
    ],
  }}],
}}"#,
                input = csv.utf8_or_abort("convert test path to UTF-8"),
                output = out_csv.utf8_or_abort("convert test path to UTF-8"),
            ),
            "write pipeline with a rule on a missing column",
        );
        let output = cli()
            .args([
                "-p",
                ncl.utf8_or_abort("convert test path to UTF-8"),
                "--overwrite",
            ])
            .output_or_abort("run a pipeline with a rule that cannot run");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(output.status.success(), "{mode}: the run succeeds: {log}");
        assert!(
            log.contains("Validation 'typo' did not run, so it checked no rows")
                && log.contains("amout"),
            "{mode}: the rule is reported as not run: {log}"
        );
        assert!(
            log.contains("valid columns: [\"id\", \"amount\"]"),
            "{mode}: the message should list the data columns: {log}"
        );
        assert!(
            !log.contains("_original_row_index"),
            "{mode}: the internal row-index column is not a data column: {log}"
        );
    }
}

#[test]
fn deduplicate_names_a_missing_column_like_the_other_steps() {
    // `docs/transformations.md`: a `Deduplicate` column the frame lacks fails with `unable to find
    // column`; Polars' strict selector reported the doubled `not found: "nope" not found`.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id,g\n1,a\n2,b\n");
    let write = |columns: &str| {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": [{ "id": "n0", "name": "N0", "input_source": "original",
                               "transformations": [{
                                   "type": "Deduplicate", "column": "*", "description": "",
                                   "enabled": true, "params": { "columns": columns }, "order": 0,
                               }] }],
            })
            .to_string(),
            "write a deduplicate pipeline",
        );
    };

    write("[\"nope\"]");
    let refused = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["-p", "p.json", "--overwrite"])
        .output_or_abort("run deduplicate on a missing column");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&refused.stdout),
        String::from_utf8_lossy(&refused.stderr)
    );
    assert_eq!(refused.status.code(), Some(4), "{log}");
    assert!(
        log.contains("unable to find column \"nope\"; valid columns: [\"id\", \"g\"]"),
        "{log}"
    );

    write("[\"id\"]");
    let accepted = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["-p", "p.json", "--overwrite"])
        .output_or_abort("run deduplicate on a real column");
    assert!(
        accepted.status.success(),
        "{}",
        String::from_utf8_lossy(&accepted.stderr)
    );
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the deduplicated output"),
        "id,g\n1,a\n2,b\n"
    );
}

#[test]
fn count_reads_its_column_only_with_count_nulls_false() {
    // `docs/transformations.md`: the default counts rows and warns that the named column is not
    // read; `count_nulls = false` counts that column's non-null values, so the column must exist.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id,g\n1,ada\n2,\n3,bob\n");
    let write = |column: &str, params: serde_json::Value| {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": [{ "id": "n0", "name": "N0", "input_source": "original",
                               "transformations": [{
                                   "type": "Count", "column": column, "description": "",
                                   "enabled": true, "params": params, "order": 0,
                               }] }],
            })
            .to_string(),
            "write a count pipeline",
        );
    };
    let run = || {
        std::fs::remove_file(dir.path().join("out.csv")).ok();
        let output = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run a count pipeline");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let out = dir
            .path()
            .join("out.csv")
            .exists()
            .then(|| read_text(&dir.path().join("out.csv"), "read the count output"));
        (output.status.code(), log, out)
    };

    write("g", serde_json::json!({}));
    let (code, log, out) = run();
    assert_eq!(code, Some(0), "{log}");
    assert!(
        log.contains(
            "Count on node 'n0' names column 'g' but counts rows; set count_nulls = false"
        ),
        "{log}"
    );
    assert_eq!(out.as_deref(), Some("id,g,count\n1,ada,3\n2,,3\n3,bob,3\n"));

    write("g", serde_json::json!({ "count_nulls": "false" }));
    let (code, log, out) = run();
    assert_eq!(code, Some(0), "{log}");
    assert_eq!(out.as_deref(), Some("id,g,count\n1,ada,2\n2,,2\n3,bob,2\n"));

    write("nope", serde_json::json!({ "count_nulls": "false" }));
    let (code, log, out) = run();
    assert_eq!(code, Some(4), "{log}");
    assert!(
        log.contains("unable to find column \"nope\"; valid columns: [\"id\", \"g\"]"),
        "{log}"
    );
    assert!(out.is_none(), "nothing is published");

    // The default treats the column as a placeholder: the row count does not need it.
    write("nope", serde_json::json!({}));
    let (code, log, out) = run();
    assert_eq!(code, Some(0), "{log}");
    assert_eq!(out.as_deref(), Some("id,g,count\n1,ada,3\n2,,3\n3,bob,3\n"));
}

#[test]
fn generate_data_hints_lib_path_for_unresolved_nickel_imports() {
    let dir = temp_dir();
    must_ok(
        std::fs::create_dir_all(dir.path().join("lib")),
        "create helper directory",
    );
    write_text(
        &dir.path().join("lib/helpers.ncl"),
        r#"{ suffix = "_x" }"#,
        "write lib helper",
    );
    write_text(
        &dir.path().join("pipeline.ncl"),
        r#"let Helpers = import "helpers.ncl" in {
            version = "0.1.0",
            io = { input_files = ["data.csv"], output_file = "out.csv" },
            pipeline = [{ id = "n1", name = "N" ++ Helpers.suffix, input_source = "original",
                          transformations = [], validations = [] }],
        }"#,
        "write pipeline importing a lib helper",
    );

    let without = cli()
        .current_dir(dir.path())
        .env_remove("SEAGLASS_LIB_PATH")
        .args([
            "generate-data",
            "--pipeline",
            "pipeline.ncl",
            "--out",
            "data.csv",
        ])
        .output_or_abort("generate without --lib-path");
    let stderr = String::from_utf8_lossy(&without.stderr);
    assert_eq!(without.status.code(), Some(3), "{stderr}");
    assert!(
        stderr.contains("need --lib-path <DIR>"),
        "the import failure must name the flag: {stderr}"
    );

    let with = cli()
        .current_dir(dir.path())
        .env_remove("SEAGLASS_LIB_PATH")
        .args([
            "generate-data",
            "--pipeline",
            "pipeline.ncl",
            "--lib-path",
            "lib",
            "--rows",
            "2",
            "--out",
            "data.csv",
        ])
        .output_or_abort("generate with --lib-path");
    assert!(
        with.status.success(),
        "generation failed: {}",
        String::from_utf8_lossy(&with.stderr)
    );
    assert!(dir.path().join("data.csv").exists());
}

#[test]
fn lib_path_flag_entries_beat_the_environment_and_keep_their_order() {
    // `docs/transformations.md`: `--lib-path` directories are searched in the order given and
    // come before `SEAGLASS_LIB_PATH` entries; the first directory holding the module wins.
    let dir = temp_dir();
    for (name, transform) in [("flag", "LowerCase"), ("env", "UpperCase")] {
        must_ok(
            std::fs::create_dir_all(dir.path().join(name)),
            "create a lib directory",
        );
        write_text(
            &dir.path().join(name).join("helpers.ncl"),
            &format!(
                r#"{{ transforms = {{ up = fun col => {{ type = "{transform}", column = col,
                    description = "", enabled = true, index = 0 }} }} }}"#
            ),
            "write a helper module",
        );
    }
    create_csv(dir.path(), "in.csv", "name\nAda\n");
    write_text(
        &dir.path().join("p.ncl"),
        r#"let H = import "helpers.ncl" in
        {
          version = "0.1.0",
          io = { input_files = ["in.csv"], output_file = "out.csv" },
          pipeline = [{ id = "n0", name = "N", input_source = "original",
                        transformations = [H.transforms.up "name"] }],
        }"#,
        "write a pipeline importing the helper",
    );
    let run = |label: &str, args: &[&str], env_lib: Option<&str>| {
        std::fs::remove_file(dir.path().join("out.csv")).ok();
        let mut command = cli();
        command
            .current_dir(dir.path())
            .env_remove("RUST_LOG")
            .env_remove("SEAGLASS_LIB_PATH")
            .args(["-p", "p.ncl", "--overwrite"]);
        if let Some(value) = env_lib {
            command.env("SEAGLASS_LIB_PATH", value);
        }
        let out = command
            .args(args)
            .output_or_abort("resolve a shadowed helper module");
        assert!(
            out.status.success(),
            "{label}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        read_text(&dir.path().join("out.csv"), "read the helper output")
    };

    assert_eq!(
        run("flag before env", &["--lib-path", "flag"], Some("env")),
        "name\nada\n",
        "the flag directory must shadow the environment entry"
    );
    assert_eq!(
        run("env order env:flag", &[], Some("env:flag")),
        "name\nADA\n",
        "the first environment entry must win"
    );
    assert_eq!(
        run("env order flag:env", &[], Some("flag:env")),
        "name\nada\n",
        "the first environment entry must win"
    );
}

#[test]
fn lib_path_environment_entries_must_name_directories() {
    // `--lib-path` refused a missing directory, but the same typo in `SEAGLASS_LIB_PATH` was
    // filtered out silently, so a vanished module looked like a search-order problem.
    let dir = temp_dir();
    must_ok(
        std::fs::create_dir_all(dir.path().join("lib")),
        "create a lib directory",
    );
    create_csv(dir.path(), "in.csv", "id\n1\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a minimal pipeline",
    );

    let refused = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .env("SEAGLASS_LIB_PATH", "missing:lib")
        .args(["-p", "p.json", "--dry-run"])
        .output_or_abort("run with a missing environment lib path");
    assert_eq!(refused.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(
        stderr.contains("SEAGLASS_LIB_PATH entry 'missing' does not exist or is not a directory"),
        "{stderr}"
    );

    // A stray `:` contributes no entry, so an empty segment is not an error.
    let accepted = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .env("SEAGLASS_LIB_PATH", ":lib:")
        .args(["-p", "p.json", "--dry-run"])
        .output_or_abort("run with empty environment lib path segments");
    assert!(
        accepted.status.success(),
        "{}",
        String::from_utf8_lossy(&accepted.stderr)
    );
}

#[test]
fn generate_data_rows_satisfy_the_pipeline_rules() {
    // The help promises generated rows satisfy the supported validation rules; nothing ran the
    // generated file back through the same pipeline, and the contradictory refusal was untested.
    let dir = temp_dir();
    write_text(
        &dir.path().join("pipeline.ncl"),
        r#"let V = import "validations.ncl" in
        {
          version = "0.1.0",
          io = { input_files = ["in.csv"], output_file = "out.csv" },
          pipeline = [{
            id = "n1", name = "N", input_source = "original", transformations = [],
            validations = V.with_indices [
              V.rule "dept" "dept IN ('a','b')" "bad dept" { mode = "collect", description = "d" },
              V.rule "amount" "amount >= 0" "negative" { mode = "collect", description = "d" },
              V.rule "name" "name IS NOT NULL" "missing" { mode = "collect", description = "d" },
            ],
          }],
        }
        "#,
        "write a pipeline whose rules the generator supports",
    );

    let generated = cli()
        .current_dir(dir.path())
        .env_remove("SEAGLASS_LIB_PATH")
        .args([
            "generate-data",
            "--pipeline",
            "pipeline.ncl",
            "--rows",
            "5",
            "--out",
            "gen.csv",
        ])
        .output_or_abort("generate rows from the pipeline rules");
    assert!(
        generated.status.success(),
        "{}",
        String::from_utf8_lossy(&generated.stderr)
    );
    let rows = read_text(&dir.path().join("gen.csv"), "read the generated rows");
    let mut lines = rows.lines();
    let header = lines.next().unwrap_or_default();
    assert_eq!(header, "amount,dept,name", "{rows}");
    for line in lines {
        let cells: Vec<&str> = line.split(',').collect();
        assert_eq!(cells.len(), 3, "{line}");
        assert!(cells[0].parse::<i64>().is_ok(), "amount is numeric: {line}");
        assert!(
            cells[1] == "a" || cells[1] == "b",
            "dept is in the set: {line}"
        );
        assert_ne!(cells[2], "", "name is present: {line}");
    }

    let checked = cli()
        .current_dir(dir.path())
        .env_remove("SEAGLASS_LIB_PATH")
        .args([
            "-p",
            "pipeline.ncl",
            "-i",
            "gen.csv",
            "--validation-csv",
            "v.csv",
            "--overwrite",
        ])
        .output_or_abort("run the pipeline on the generated rows");
    assert!(
        checked.status.success(),
        "{}",
        String::from_utf8_lossy(&checked.stderr)
    );
    assert_eq!(
        read_text(&dir.path().join("v.csv"), "read the violations")
            .lines()
            .count(),
        1,
        "the generated rows produce no violations, only the header"
    );

    write_text(
        &dir.path().join("contradictory.ncl"),
        r#"let V = import "validations.ncl" in
        {
          version = "0.1.0",
          io = { input_files = ["in.csv"], output_file = "out.csv" },
          pipeline = [{
            id = "n1", name = "N", input_source = "original", transformations = [],
            validations = V.with_indices [
              V.rule "amount" "amount >= 0" "positive" { mode = "collect", description = "d" },
              V.rule "amount2" "amount < 0" "negative" { mode = "collect", description = "d" },
            ],
          }],
        }
        "#,
        "write a pipeline with contradictory rules",
    );
    let refused = cli()
        .current_dir(dir.path())
        .env_remove("SEAGLASS_LIB_PATH")
        .args([
            "generate-data",
            "--pipeline",
            "contradictory.ncl",
            "--rows",
            "3",
            "--out",
            "bad.csv",
        ])
        .output_or_abort("generate rows for contradictory rules");
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert_eq!(refused.status.code(), Some(3), "{stderr}");
    assert!(
        stderr.contains("cannot be satisfied in Valid mode"),
        "{stderr}"
    );
    assert!(
        !dir.path().join("bad.csv").exists(),
        "a refused generation publishes nothing"
    );
}

#[test]
fn a_reversed_synthetic_range_keeps_existing_output_and_summary() {
    // `docs/tabular-file-io-support-matrix.md`: reversed bounds fail with exit 3 before CSV or
    // summary publication in every mode, including `--rows 0`; existing files remain unchanged.
    let dir = temp_dir();
    write_text(
        &dir.path().join("schema.json"),
        r#"{"name": "reversed", "columns": [{"name": "a", "primitive_type": "integer",
             "integer_range": {"min": 10, "max": 1}}]}"#,
        "write a reversed-range schema",
    );
    write_text(
        &dir.path().join("data.csv"),
        "seed\n",
        "seed the CSV output",
    );
    write_text(&dir.path().join("summary.json"), "seed", "seed the summary");

    let output = cli()
        .current_dir(dir.path())
        .env_remove("SEAGLASS_LIB_PATH")
        .args([
            "generate-data",
            "--schema",
            "schema.json",
            "--rows",
            "0",
            "--out",
            "data.csv",
            "--summary-json",
            "summary.json",
            "--overwrite",
        ])
        .output_or_abort("generate from a reversed range");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stderr}");
    assert!(
        stderr.contains("synthetic column 'a' has an invalid range: min must be <= max"),
        "{stderr}"
    );
    assert_eq!(
        read_text(&dir.path().join("data.csv"), "read the seeded CSV"),
        "seed\n",
        "the existing output must survive the refused generation"
    );
    assert_eq!(
        read_text(&dir.path().join("summary.json"), "read the seeded summary"),
        "seed",
        "the existing summary must survive the refused generation"
    );
}

#[test]
fn generate_data_reports_a_missing_pipeline_as_a_missing_file() {
    // `--schema` and a run report a missing file with exit 2; `--pipeline` went through the
    // loader's configuration-error path and exited 3.
    let dir = temp_dir();
    let output = cli()
        .current_dir(dir.path())
        .env_remove("SEAGLASS_LIB_PATH")
        .args(["generate-data", "--pipeline", "nope.ncl", "--out", "g.csv"])
        .output_or_abort("generate from a missing pipeline");
    assert_eq!(
        output.status.code(),
        Some(2),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Failed to load pipeline from 'nope.ncl'"),
        "{stderr}"
    );
    assert!(!dir.path().join("g.csv").exists());
}

#[test]
fn generate_data_refuses_more_rows_than_the_generator_materializes() {
    // The generator builds every row in memory, so a mistyped `--rows` filled the heap and
    // the disk instead of failing.
    let dir = temp_dir();
    write_generation_output_schema(dir.path());
    let output = cli()
        .current_dir(dir.path())
        .env_remove("SEAGLASS_LIB_PATH")
        .args([
            "generate-data",
            "--schema",
            "schema.json",
            "--rows",
            "1000001",
            "--out",
            "data.csv",
        ])
        .output_or_abort("generate more rows than the bound allows");
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert_eq!(output.status.code(), Some(3), "{stderr}");
    assert!(
        stderr.contains("--rows 1000001 exceeds the maximum 1000000 generated rows"),
        "{stderr}"
    );
    assert!(
        !dir.path().join("data.csv").exists(),
        "nothing is published"
    );
}

#[test]
fn generate_data_reports_a_malformed_schema_file_by_name_as_invalid_configuration() {
    // A schema that was not valid JSON for the spec used to surface as "JSON serialization
    // error: ..." with exit 1, naming neither the option nor the file.
    let dir = temp_dir();
    for (content, expected) in [
        ("{ not json", "key must be a string"),
        ("", "EOF while parsing"),
        (
            r#"{"name": "x", "columns": [{"name": "amount"}]}"#,
            "missing field `primitive_type`",
        ),
    ] {
        write_text(
            &dir.path().join("schema.json"),
            content,
            "write malformed schema",
        );
        let output = cli()
            .current_dir(dir.path())
            .env_remove("SEAGLASS_LIB_PATH")
            .args([
                "generate-data",
                "--schema",
                "schema.json",
                "--out",
                "data.csv",
            ])
            .output_or_abort("generate from a malformed schema");
        let stderr = String::from_utf8_lossy(&output.stderr);

        assert_eq!(output.status.code(), Some(3), "{content:?}: {stderr}");
        assert!(
            stderr.contains("invalid --schema file 'schema.json'") && stderr.contains(expected),
            "{content:?}: {stderr}"
        );
        assert!(
            !dir.path().join("data.csv").exists(),
            "nothing is published"
        );
    }
}

#[test]
fn generate_data_rejects_a_blank_schema_column_name() {
    let dir = temp_dir();
    write_text(
        &dir.path().join("schema.json"),
        r#"{
            "name": "blank-column",
            "columns": [{"name": "  ", "primitive_type": "integer"}]
        }"#,
        "write a schema with a blank column name",
    );
    let output = cli()
        .current_dir(dir.path())
        .env_remove("SEAGLASS_LIB_PATH")
        .args([
            "generate-data",
            "--schema",
            "schema.json",
            "--out",
            "data.csv",
        ])
        .output_or_abort("generate from a blank column name");
    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("synthetic column name must not be empty or whitespace-only"),
        "{stderr}"
    );
    assert!(
        !dir.path().join("data.csv").exists(),
        "nothing is published"
    );
}

#[test]
fn generate_data_reports_an_escaped_header_collision_as_invalid_configuration() {
    let dir = temp_dir();
    write_text(
        &dir.path().join("schema.json"),
        r#"{
            "name": "header-collision",
            "columns": [
                {"name": "=a", "primitive_type": "integer"},
                {"name": "'=a", "primitive_type": "integer"}
            ]
        }"#,
        "write a schema whose headers collide after escaping",
    );
    let output = cli()
        .current_dir(dir.path())
        .env_remove("SEAGLASS_LIB_PATH")
        .args([
            "generate-data",
            "--schema",
            "schema.json",
            "--out",
            "data.csv",
        ])
        .output_or_abort("generate from colliding headers");
    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("escaped header collision at column index 1"),
        "{stderr}"
    );
    assert!(
        !dir.path().join("data.csv").exists(),
        "nothing is published"
    );
}

#[test]
fn generate_data_rejects_nul_bytes_in_schema_names_and_enums() {
    let dir = temp_dir();
    for (schema, expected) in [
        (
            serde_json::json!({"name": "nul", "columns": [
                {"name": "a\u{0}b", "primitive_type": "integer"}]}),
            "synthetic column name must not contain a NUL byte",
        ),
        (
            serde_json::json!({"name": "nul", "columns": [
                {"name": "s", "primitive_type": "string",
                 "enum_values": ["a\u{0}b"]}]}),
            "synthetic string enum value must not contain a NUL byte",
        ),
    ] {
        write_text(
            &dir.path().join("schema.json"),
            &schema.to_string(),
            "write a schema containing a NUL",
        );
        let output = cli()
            .current_dir(dir.path())
            .env_remove("SEAGLASS_LIB_PATH")
            .args([
                "generate-data",
                "--schema",
                "schema.json",
                "--out",
                "data.csv",
            ])
            .output_or_abort("generate from a schema containing a NUL");
        assert_eq!(output.status.code(), Some(3), "{expected}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(expected), "{expected}: {stderr}");
        assert!(
            !dir.path().join("data.csv").exists(),
            "nothing is published"
        );
    }
}

#[test]
fn generate_data_accepts_a_bom_prefixed_schema() {
    let dir = temp_dir();
    let schema = br#"{"name":"bom","columns":[{"name":"a","primitive_type":"integer"}]}"#;
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(schema);
    must_ok(
        std::fs::write(dir.path().join("schema.json"), bytes),
        "write a BOM-prefixed schema",
    );
    let output = cli()
        .current_dir(dir.path())
        .env_remove("SEAGLASS_LIB_PATH")
        .args([
            "generate-data",
            "--schema",
            "schema.json",
            "--rows",
            "1",
            "--out",
            "data.csv",
        ])
        .output_or_abort("generate from a BOM-prefixed schema");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(dir.path().join("data.csv").exists());
}

#[test]
fn generate_data_accepts_case_insensitive_modes() {
    let dir = temp_dir();
    write_text(
        &dir.path().join("schema.json"),
        r#"{"name":"modes","columns":[{"name":"a","primitive_type":"integer"}]}"#,
        "write a mode schema",
    );
    for mode in ["VALID", "Valid", "invalid"] {
        let output = cli()
            .current_dir(dir.path())
            .env_remove("SEAGLASS_LIB_PATH")
            .args([
                "generate-data",
                "--schema",
                "schema.json",
                "--rows",
                "1",
                "--mode",
                mode,
                "--out",
                &format!("{mode}.csv"),
            ])
            .output_or_abort("generate with a case-varied mode");
        assert!(
            output.status.success(),
            "{mode}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let refused = cli()
        .current_dir(dir.path())
        .env_remove("SEAGLASS_LIB_PATH")
        .args([
            "generate-data",
            "--schema",
            "schema.json",
            "--mode",
            "bogus",
            "--out",
            "bogus.csv",
        ])
        .output_or_abort("generate with an unknown mode");
    assert_eq!(refused.status.code(), Some(3));
}

#[test]
fn generate_data_refuses_a_constraint_that_does_not_apply_to_its_type() {
    // The generator ignored the field, so the published fixture was not the one the
    // document described.
    let dir = temp_dir();
    write_text(
        &dir.path().join("schema.json"),
        r#"{
            "name": "mixed-up",
            "columns": [
                {"name": "id", "primitive_type": "integer", "enum_values": ["a"]},
                {"name": "note", "primitive_type": "string",
                 "integer_range": {"min": 1, "max": 2}}
            ]
        }"#,
        "write a schema with inapplicable constraints",
    );
    for (apply, expected) in [
        ("id", "synthetic integer column 'id' cannot use enum_values"),
        (
            "note",
            "synthetic string column 'note' cannot use integer_range",
        ),
    ] {
        let mut spec: serde_json::Value = serde_json::from_str(&read_text(
            &dir.path().join("schema.json"),
            "read the inapplicable-constraint schema",
        ))
        .expect("schema is JSON");
        spec["columns"] = spec["columns"]
            .as_array()
            .expect("columns array")
            .iter()
            .filter(|column| column["name"] == apply)
            .cloned()
            .collect::<Vec<_>>()
            .into();
        write_text(
            &dir.path().join("one.json"),
            &spec.to_string(),
            "write the single-column schema",
        );
        let output = cli()
            .current_dir(dir.path())
            .env_remove("SEAGLASS_LIB_PATH")
            .args(["generate-data", "--schema", "one.json", "--out", "data.csv"])
            .output_or_abort("generate from an inapplicable constraint");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(3), "{apply}: {stderr}");
        assert!(stderr.contains(expected), "{apply}: {stderr}");
        assert!(
            !dir.path().join("data.csv").exists(),
            "nothing is published"
        );
    }
}

#[test]
fn generate_data_refuses_an_existing_summary_before_writing_the_csv() {
    // Writing `--out` first and failing on an existing `--summary-json` left a fresh CSV beside
    // the error for an invocation that published nothing.
    let dir = temp_dir();
    write_generation_output_schema(dir.path());
    write_text(
        &dir.path().join("summary.json"),
        "STALE\n",
        "seed an existing summary",
    );
    let output = cli()
        .env_remove("SEAGLASS_LIB_PATH")
        .current_dir(dir.path())
        .args([
            "generate-data",
            "--schema",
            "schema.json",
            "--rows",
            "2",
            "--out",
            "data.csv",
            "--summary-json",
            "summary.json",
        ])
        .output_or_abort("generate with an existing summary");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.status.code(), Some(3), "{log}");
    assert!(
        log.contains("Output file 'summary.json' already exists"),
        "{log}"
    );
    assert!(
        !dir.path().join("data.csv").exists(),
        "the CSV is not written: {log}"
    );
    assert_eq!(
        read_text(&dir.path().join("summary.json"), "read the seeded summary"),
        "STALE\n"
    );

    let overwritten = cli()
        .env_remove("SEAGLASS_LIB_PATH")
        .current_dir(dir.path())
        .args([
            "generate-data",
            "--schema",
            "schema.json",
            "--rows",
            "2",
            "--out",
            "data.csv",
            "--summary-json",
            "summary.json",
            "--overwrite",
        ])
        .output_or_abort("generate with --overwrite");
    assert!(
        overwritten.status.success(),
        "{}",
        String::from_utf8_lossy(&overwritten.stderr)
    );
    assert!(dir.path().join("data.csv").exists());
    assert!(dir.path().join("summary.json").exists());
}

#[test]
fn generate_data_rejects_aliasing_outputs_before_writes() {
    let dir = temp_dir();
    write_generation_output_schema(dir.path());
    let csv = dir.path().join("data.csv");
    write_text(&csv, "existing CSV", "seed protected CSV output");

    let output = generate_to_outputs(dir.path(), "data.csv", "uncreated/../data.csv");

    assert_eq!(
        output.status.code(),
        Some(3),
        "aliased outputs must fail admission: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(read_text(&csv, "read protected CSV"), "existing CSV");
    assert!(!dir.path().join("uncreated").exists());
}

#[cfg(any(target_os = "linux", target_os = "android"))]
#[cfg(unix)]
#[test]
fn convert_refuses_an_output_that_reaches_the_symlinked_input() {
    // `convert link.json real.json` where `link.json` points at `real.json` read the target
    // and then replaced it; the admission compared the link's own directory entry to the
    // output and saw no alias.
    let dir = temp_dir();
    let pipeline = serde_json::json!({
        "version": "0.1.0",
        "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
        "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                       "transformations": [] }],
    })
    .to_string();
    write_text(
        &dir.path().join("real.json"),
        &pipeline,
        "write the real pipeline",
    );
    std::os::unix::fs::symlink("real.json", dir.path().join("link.json"))
        .expect("create the input symlink");

    let refused = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["convert", "link.json", "real.json", "--overwrite"])
        .output_or_abort("convert onto the symlinked input's target");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&refused.stdout),
        String::from_utf8_lossy(&refused.stderr)
    );
    assert_eq!(refused.status.code(), Some(3), "{log}");
    assert!(
        log.contains("the output file must not replace the input file 'link.json'"),
        "{log}"
    );
    assert_eq!(
        read_text(&dir.path().join("real.json"), "read the untouched pipeline"),
        pipeline
    );
    assert!(dir.path().join("link.json").is_symlink(), "the link stays");

    // Reading through a symlink into a different destination is fine.
    let converted = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["convert", "link.json", "copy.json", "--overwrite"])
        .output_or_abort("convert through an input symlink");
    assert!(
        converted.status.success(),
        "{}",
        String::from_utf8_lossy(&converted.stderr)
    );

    // A *destination* symlink is replaced as an entry; the file it pointed at is untouched.
    write_text(
        &dir.path().join("source.json"),
        &pipeline,
        "write the source pipeline",
    );
    std::os::unix::fs::symlink("source.json", dir.path().join("dest.json"))
        .expect("create the destination symlink");
    let replaced = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["convert", "source.json", "dest.json", "--overwrite"])
        .output_or_abort("convert onto a destination symlink");
    assert!(
        replaced.status.success(),
        "{}",
        String::from_utf8_lossy(&replaced.stderr)
    );
    assert_eq!(
        read_text(&dir.path().join("source.json"), "read the source pipeline"),
        pipeline
    );
    assert!(
        !dir.path().join("dest.json").is_symlink(),
        "the entry is replaced"
    );
}

#[cfg(unix)]
#[test]
fn run_refuses_an_artifact_that_reaches_the_symlinked_pipeline() {
    // The source-leaf resolution also covers the pipeline definition: `-p link.json` reads
    // `real.json` through the link, so an artifact naming `real.json` would destroy it.
    let dir = temp_dir();
    let pipeline = serde_json::json!({
        "version": "0.1.0",
        "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
        "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                       "transformations": [] }],
    })
    .to_string();
    create_csv(dir.path(), "in.csv", "n\n1\n");
    write_text(
        &dir.path().join("real.json"),
        &pipeline,
        "write the real pipeline",
    );
    std::os::unix::fs::symlink("real.json", dir.path().join("link.json"))
        .expect("create the pipeline symlink");

    for args in [
        vec!["-p", "link.json", "--output", "real.json", "--overwrite"],
        vec!["-p", "link.json", "--save-sg", "real.json"],
        vec![
            "-p",
            "link.json",
            "--validation-csv",
            "real.json",
            "--overwrite",
        ],
        // The log writer opens its destination before admission, so this case also proves the
        // rejection restores the bytes it appended through the symlink.
        vec!["-p", "link.json", "--log-file", "real.json"],
    ] {
        let output = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(&args)
            .output_or_abort("run against the symlinked pipeline");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(output.status.code(), Some(3), "{args:?}: {log}");
        assert!(
            log.contains("must not replace the --pipeline file 'link.json'"),
            "{args:?}: {log}"
        );
        assert_eq!(
            read_text(&dir.path().join("real.json"), "read the untouched pipeline"),
            pipeline,
            "{args:?}"
        );
    }

    let ran = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["-p", "link.json", "--overwrite"])
        .output_or_abort("run through the pipeline symlink");
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(
        read_text(
            &dir.path().join("real.json"),
            "read the pipeline after the run"
        ),
        pipeline
    );
}

#[test]
fn generate_data_rejects_symlink_parent_output_aliases() {
    let dir = temp_dir();
    write_generation_output_schema(dir.path());
    let real = dir.path().join("real");
    must_ok(
        std::fs::create_dir_all(real.join("nested")),
        "create real parent",
    );
    let alias = dir.path().join("alias");
    must_ok(
        std::os::unix::fs::symlink(real.join("nested"), &alias),
        "create parent directory alias",
    );

    let output = generate_to_outputs(
        dir.path(),
        "real/future/data.csv",
        "alias/../future/data.csv",
    );

    assert_eq!(
        output.status.code(),
        Some(3),
        "symlink parent aliases must fail admission: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!real.join("future").exists());
    assert!(alias.is_symlink());
}

#[cfg(any(target_os = "linux", target_os = "android"))]
#[test]
fn generate_data_keeps_distinct_leaf_symlink_outputs_independent() {
    let dir = temp_dir();
    write_generation_output_schema(dir.path());
    let csv = dir.path().join("data.csv");
    write_text(&csv, "previous generation", "seed existing CSV");
    let summary = dir.path().join("summary.json");
    must_ok(
        std::os::unix::fs::symlink(&csv, &summary),
        "create summary leaf symlink",
    );

    let output = cli()
        .current_dir(dir.path())
        .env_remove("SEAGLASS_LIB_PATH")
        .args([
            "generate-data",
            "--schema",
            "schema.json",
            "--rows",
            "2",
            "--out",
            "data.csv",
            "--summary-json",
            "summary.json",
            "--overwrite",
        ])
        .output_or_abort("replace the seeded CSV and summary through their leaf symlink");

    assert!(
        output.status.success(),
        "distinct publication entries must stay valid: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let content = read_text(&csv, "read generated CSV");
    assert_eq!(content.lines().collect::<Vec<_>>(), ["amount", "7", "7"]);
    let report: serde_json::Value = must_ok(
        serde_json::from_str(&read_text(&summary, "read generated summary")),
        "parse generation summary",
    );
    assert_eq!(report["rows"], 2);
    assert_eq!(report["dataset"], "destination-admission");
    assert!(!summary.is_symlink());
}

#[test]
fn generate_data_files_cannot_replace_the_spec_they_read() {
    let dir = temp_dir();
    write_generation_output_schema(dir.path());
    let schema = dir.path().join("schema.json");
    let original = read_text(&schema, "read generation schema");

    let output = generate_to_outputs(dir.path(), "data.csv", "./schema.json");

    assert_eq!(
        output.status.code(),
        Some(3),
        "a summary must not replace the schema it was generated from: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(read_text(&schema, "read generation schema"), original);
    assert!(
        !dir.path().join("data.csv").exists(),
        "generation must be rejected before publishing the CSV"
    );
}

#[test]
fn a_run_flag_without_a_pipeline_is_an_invalid_invocation() {
    let dir = temp_dir();
    for (label, args) in [
        ("-i", vec!["-i", "in.csv"]),
        ("--profile", vec!["--profile"]),
    ] {
        let refused = cli()
            .current_dir(dir.path())
            .env_remove("RUST_LOG")
            .args(args)
            .output_or_abort("run a flag without a pipeline");
        assert_eq!(refused.status.code(), Some(3), "{label}");
        let stderr = String::from_utf8_lossy(&refused.stderr);
        assert!(
            stderr.contains("the pipeline is required for a run") && stderr.contains("--pipeline"),
            "{label}: {stderr}"
        );
    }

    // A bare invocation is still a help request, not an error.
    let bare = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .output_or_abort("print help with no arguments");
    assert!(
        bare.status.success(),
        "{}",
        String::from_utf8_lossy(&bare.stderr)
    );
    assert!(
        String::from_utf8_lossy(&bare.stdout).contains("Usage:"),
        "bare invocation prints usage"
    );
}

#[test]
fn run_flags_cannot_precede_a_subcommand() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id\n1\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a minimal pipeline",
    );
    for args in [
        vec!["--profile", "validate", "-p", "p.json"],
        vec!["-i", "in.csv", "list-transformations"],
        vec!["--output", "out.csv", "validate", "-p", "p.json"],
    ] {
        let refused = cli()
            .current_dir(dir.path())
            .env_remove("RUST_LOG")
            .args(&args)
            .output_or_abort("combine a run flag with a subcommand");
        assert_eq!(refused.status.code(), Some(3), "{args:?}");
        let stderr = String::from_utf8_lossy(&refused.stderr);
        assert!(stderr.contains("cannot be used with"), "{args:?}: {stderr}");
    }

    // The subcommand alone still works.
    let accepted = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["validate", "-p", "p.json"])
        .output_or_abort("validate without run flags");
    assert!(
        accepted.status.success(),
        "{}",
        String::from_utf8_lossy(&accepted.stderr)
    );
}

#[test]
fn generate_data_names_a_schema_it_cannot_read() {
    let dir = temp_dir();
    must_ok(
        std::fs::create_dir(dir.path().join("schema-directory.json")),
        "create directory standing in for a schema",
    );

    for (schema, exit_code, expected) in [
        ("missing-schema.json", 2, "Input file not found"),
        ("schema-directory.json", 1, "Failed to read input data"),
    ] {
        let output = cli()
            .current_dir(dir.path())
            .env_remove("SEAGLASS_LIB_PATH")
            .args([
                "generate-data",
                "--schema",
                schema,
                "--rows",
                "1",
                "--out",
                "data.csv",
            ])
            .output_or_abort("generate from an unreadable schema");

        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(exit_code), "{stderr}");
        assert!(
            stderr.contains(expected) && !stderr.contains("pipeline"),
            "an unreadable schema is not a pipeline load failure: {stderr}"
        );
        assert!(
            !dir.path().join("data.csv").exists(),
            "a failed read must not publish a CSV"
        );
    }
}

#[test]
fn data_preview_and_sample_log_show_dates_as_calendar_text() {
    let dir = temp_dir();
    let csv = create_csv(
        dir.path(),
        "in.csv",
        "id,when,stamp\n1,2024-01-05,2024-01-05 10:30:00\n2,,\n",
    );
    let out_csv = dir.path().join("out.csv");
    let ncl = dir.path().join("dates.ncl");
    write_text(
        &ncl,
        r#"{
            version = "0.1.0",
            io = { input_files = ["in.csv"], output_file = "out.csv", input_format = "csv", output_format = "csv" },
            pipeline = [{
                id = "n1", name = "Dates", input_source = "original",
                transformations = [
                    { "type" = "ToDate", column = "when", index = 0 },
                    { "type" = "ToDateTime", column = "stamp", index = 1 },
                ],
            }],
        }"#,
        "write date conversion pipeline",
    );

    let out = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out_csv.utf8_or_abort("convert test path to UTF-8"),
            "--show-data-preview",
        ])
        .output_or_abort("run date conversion pipeline with a data preview");

    assert!(
        out.status.success(),
        "pipeline should succeed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let console = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        console
            .matches("when=2024-01-05, stamp=2024-01-05 10:30:00")
            .count(),
        2,
        "the sample log and the preview should both show calendar text: {console}"
    );
    assert!(
        !console.contains("Date("),
        "internal date encodings leaked: {console}"
    );
    assert!(
        !console.contains("Datetime("),
        "internal datetime encodings leaked: {console}"
    );
}

#[test]
fn dates_written_to_a_workbook_read_back_as_dates() {
    let dir = temp_dir();
    let csv = create_csv(
        dir.path(),
        "in.csv",
        "id,when,stamp\n1,2024-01-05,2024-01-05 10:30:00\n2,,\n3,2023-12-31,2023-12-31 23:59:59\n",
    );
    let workbook = dir.path().join("dates.xlsx");
    let write_ncl = dir.path().join("write.ncl");
    write_text(
        &write_ncl,
        r#"{
            version = "0.1.0",
            io = { input_files = ["in.csv"], output_file = "dates.xlsx", input_format = "csv", output_format = "excel" },
            pipeline = [{
                id = "n1", name = "Dates", input_source = "original",
                transformations = [
                    { "type" = "ToDate", column = "when", index = 0 },
                    { "type" = "ToDateTime", column = "stamp", index = 1 },
                ],
            }],
        }"#,
        "write date conversion pipeline",
    );
    let written = cli()
        .args([
            "-p",
            write_ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            workbook.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("convert dates and write a workbook");
    assert!(
        written.status.success(),
        "writing the workbook should succeed: {}",
        String::from_utf8_lossy(&written.stderr)
    );

    let back_csv = dir.path().join("back.csv");
    let read_ncl = dir.path().join("read.ncl");
    write_text(
        &read_ncl,
        r#"{
            version = "0.1.0",
            io = { input_files = ["dates.xlsx"], output_file = "back.csv", input_format = "excel", output_format = "csv" },
            pipeline = [{ id = "n1", name = "Read", input_source = "original", transformations = [] }],
        }"#,
        "write workbook read pipeline",
    );
    let read = cli()
        .args([
            "-p",
            read_ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            workbook.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            back_csv.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("read the workbook back");
    assert!(
        read.status.success(),
        "reading the workbook should succeed: {}",
        String::from_utf8_lossy(&read.stderr)
    );

    let back = read_text(&back_csv, "read the CSV written from the workbook");
    assert_eq!(back.lines().count(), 4, "header and three rows: {back}");
    for expected in ["2024-01-05", "10:30:00", "2023-12-31", "23:59:59"] {
        assert!(back.contains(expected), "{expected} missing: {back}");
    }
    for serial in ["45296", "45291"] {
        assert!(
            !back.contains(serial),
            "the Excel serial number {serial} leaked: {back}"
        );
    }
}

#[test]
fn workbook_output_refuses_integers_excel_cannot_store_exactly() {
    let dir = temp_dir();
    let csv = create_csv(
        dir.path(),
        "in.csv",
        "id,name\n9007199254740993,big\n42,small\n",
    );
    let workbook = dir.path().join("ids.xlsx");
    let refuse_ncl = dir.path().join("refuse.ncl");
    write_text(
        &refuse_ncl,
        r#"{
            version = "0.1.0",
            io = { input_files = ["in.csv"], output_file = "ids.xlsx", input_format = "csv", output_format = "excel" },
            pipeline = [{ id = "n1", name = "Pass", input_source = "original", transformations = [] }],
        }"#,
        "write pass-through pipeline",
    );

    let refused = cli()
        .args([
            "-p",
            refuse_ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            workbook.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("write a workbook holding an inexact integer");

    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(
        !refused.status.success(),
        "a rounded integer must not be written silently: {stderr}"
    );
    assert!(stderr.contains("column 'id'"), "{stderr}");
    assert!(
        stderr.contains("ToString"),
        "the message names the remedy: {stderr}"
    );
    assert!(
        !workbook.exists(),
        "a refused export must not leave a workbook behind"
    );

    let text_ncl = dir.path().join("text.ncl");
    write_text(
        &text_ncl,
        r#"{
            version = "0.1.0",
            io = { input_files = ["in.csv"], output_file = "ids.xlsx", input_format = "csv", output_format = "excel" },
            pipeline = [{
                id = "n1", name = "Text", input_source = "original",
                transformations = [{ "type" = "ToString", column = "id", index = 0 }],
            }],
        }"#,
        "write text conversion pipeline",
    );
    let converted = cli()
        .args([
            "-p",
            text_ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            workbook.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("write the integers as text");
    assert!(
        converted.status.success(),
        "converting the column to text should succeed: {}",
        String::from_utf8_lossy(&converted.stderr)
    );

    let back_csv = dir.path().join("back.csv");
    let read_ncl = dir.path().join("read.ncl");
    write_text(
        &read_ncl,
        r#"{
            version = "0.1.0",
            io = { input_files = ["ids.xlsx"], output_file = "back.csv", input_format = "excel", output_format = "csv" },
            pipeline = [{ id = "n1", name = "Read", input_source = "original", transformations = [] }],
        }"#,
        "write workbook read pipeline",
    );
    let read = cli()
        .args([
            "-p",
            read_ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            workbook.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            back_csv.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("read the workbook back");
    assert!(
        read.status.success(),
        "reading the workbook should succeed: {}",
        String::from_utf8_lossy(&read.stderr)
    );
    let back = read_text(&back_csv, "read the CSV written from the workbook");
    assert!(
        back.contains("9007199254740993"),
        "every digit of the id survives as text: {back}"
    );
}

#[test]
fn utf16_csv_input_is_refused_instead_of_read_as_garbage() {
    let dir = temp_dir();
    let mut wide = vec![0xFF, 0xFE];
    for unit in "id,name\n1,Ada\n2,Ben\n".encode_utf16() {
        wide.extend(unit.to_le_bytes());
    }
    must_ok(
        std::fs::write(dir.path().join("in.csv"), wide),
        "write UTF-16 CSV fixture",
    );
    let ncl = dir.path().join("pass.ncl");
    write_text(
        &ncl,
        r#"{
            version = "0.1.0",
            io = { input_files = ["in.csv"], output_file = "out.csv", input_format = "csv", output_format = "csv" },
            pipeline = [{ id = "n1", name = "Pass", input_source = "original", transformations = [] }],
        }"#,
        "write pass-through pipeline",
    );
    let csv = dir.path().join("in.csv");
    let out = dir.path().join("out.csv");

    for extra in [&[][..], &["--enable-streaming"][..]] {
        let refused = cli()
            .args([
                "-p",
                ncl.utf8_or_abort("convert test path to UTF-8"),
                "-i",
                csv.utf8_or_abort("convert test path to UTF-8"),
                "-o",
                out.utf8_or_abort("convert test path to UTF-8"),
            ])
            .args(extra)
            .output_or_abort("read a UTF-16 CSV");

        let stderr = String::from_utf8_lossy(&refused.stderr);
        assert!(
            !refused.status.success(),
            "a UTF-16 file must not load as garbage ({extra:?}): {stderr}"
        );
        assert!(stderr.contains("UTF-16"), "{extra:?}: {stderr}");
        assert!(
            !out.exists(),
            "a refused read must not publish output ({extra:?})"
        );
    }
}

#[test]
fn cr_only_csv_input_is_refused_instead_of_read_as_one_header_line() {
    let dir = temp_dir();
    must_ok(
        std::fs::write(dir.path().join("in.csv"), "id,name\r1,Ada\r2,Ben\r"),
        "write CR-only CSV fixture",
    );
    let ncl = dir.path().join("pass.ncl");
    write_text(
        &ncl,
        r#"{
            version = "0.1.0",
            io = { input_files = ["in.csv"], output_file = "out.csv", input_format = "csv", output_format = "csv" },
            pipeline = [{ id = "n1", name = "Pass", input_source = "original", transformations = [] }],
        }"#,
        "write pass-through pipeline",
    );
    let csv = dir.path().join("in.csv");
    let out = dir.path().join("out.csv");

    for extra in [&[][..], &["--enable-streaming"][..]] {
        let refused = cli()
            .args([
                "-p",
                ncl.utf8_or_abort("convert test path to UTF-8"),
                "-i",
                csv.utf8_or_abort("convert test path to UTF-8"),
                "-o",
                out.utf8_or_abort("convert test path to UTF-8"),
            ])
            .args(extra)
            .output_or_abort("read a CR-only CSV");

        let stderr = String::from_utf8_lossy(&refused.stderr);
        assert!(
            !refused.status.success(),
            "a CR-only file must not load as one header line ({extra:?}): {stderr}"
        );
        assert!(stderr.contains("carriage return"), "{extra:?}: {stderr}");
        assert!(
            !out.exists(),
            "a refused read must not publish output ({extra:?})"
        );
    }
}

#[test]
fn csv_header_with_trailing_delimiter_fails_with_its_likely_cause() {
    // `id,name,` names a third, empty column. The failure must say what usually
    // produces one, not only that "the sink schema" has an empty name.
    let dir = temp_dir();
    must_ok(
        std::fs::write(dir.path().join("in.csv"), "id,name,\n1,Ada,\n2,Ben,\n"),
        "write CSV fixture with a trailing header delimiter",
    );
    let ncl = dir.path().join("pass.ncl");
    write_text(
        &ncl,
        r#"{
            version = "0.1.0",
            io = { input_files = ["in.csv"], output_file = "out.csv", input_format = "csv", output_format = "csv" },
            pipeline = [{ id = "n1", name = "Pass", input_source = "original", transformations = [] }],
        }"#,
        "write pass-through pipeline",
    );
    let csv = dir.path().join("in.csv");
    let out = dir.path().join("out.csv");

    for extra in [&[][..], &["--enable-streaming"][..]] {
        let refused = cli()
            .args([
                "-p",
                ncl.utf8_or_abort("convert test path to UTF-8"),
                "-i",
                csv.utf8_or_abort("convert test path to UTF-8"),
                "-o",
                out.utf8_or_abort("convert test path to UTF-8"),
            ])
            .args(extra)
            .output_or_abort("read a CSV with an unnamed column");

        let stderr = String::from_utf8_lossy(&refused.stderr);
        assert!(
            !refused.status.success(),
            "an unnamed column must not be published ({extra:?}): {stderr}"
        );
        assert!(
            stderr.contains("trailing or doubled delimiter"),
            "{extra:?}: {stderr}"
        );
        assert!(
            !out.exists(),
            "a refused run must not publish output ({extra:?})"
        );
    }
}

#[test]
fn unapplied_rules_and_mapping_flags_are_refused_before_the_run() {
    // `--rules` and `--mapping` were once parsed and ignored. A run that quietly
    // skips a file the operator supplied is worse than a refusal, and the
    // refusal must not publish output.
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name\na\nb\n");
    let out_csv = dir.path().join("out.csv");
    let ncl = create_pipeline(dir.path(), &csv, &out_csv);

    for flag in ["--rules", "--mapping"] {
        let refused = cli()
            .args([
                "-p",
                ncl.utf8_or_abort("convert test path to UTF-8"),
                "-i",
                csv.utf8_or_abort("convert test path to UTF-8"),
                "-o",
                out_csv.utf8_or_abort("convert test path to UTF-8"),
                flag,
                "ignored.file",
            ])
            .output_or_abort("run with a flag the CLI does not apply");

        let stderr = String::from_utf8_lossy(&refused.stderr);
        assert_eq!(
            refused.status.code(),
            Some(3),
            "{flag} must be refused as an invalid argument: {stderr}"
        );
        assert!(
            stderr.contains(flag),
            "the refusal must name {flag}: {stderr}"
        );
        assert!(!out_csv.exists(), "{flag} must not run the pipeline");
    }
}

#[test]
fn output_row_limit_failure_names_the_flag_that_raises_it() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name\na\nb\nc\n");
    let out_csv = dir.path().join("out.csv");
    let ncl = create_pipeline(dir.path(), &csv, &out_csv);
    let run = |extra: &[&str]| {
        cli()
            .args([
                "-p",
                ncl.utf8_or_abort("convert test path to UTF-8"),
                "-i",
                csv.utf8_or_abort("convert test path to UTF-8"),
                "-o",
                out_csv.utf8_or_abort("convert test path to UTF-8"),
            ])
            .args(extra)
            .output_or_abort("run pipeline with an output row limit")
    };

    let refused = run(&["--max-output-rows", "2"]);

    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(
        stderr.contains("Output row limit exceeded: output has 3 rows, limit 2 rows"),
        "{stderr}"
    );
    assert!(stderr.contains("--max-output-rows <ROWS>"), "{stderr}");
    assert!(!out_csv.exists(), "a refused run must not publish output");

    let admitted = run(&["--max-output-rows", "3"]);
    assert!(
        admitted.status.success(),
        "a limit equal to the row count admits the output: {}",
        String::from_utf8_lossy(&admitted.stderr)
    );
}

#[test]
fn a_row_limit_failure_leaves_the_export_file_in_place() {
    // `docs/transformations.md`: `Export` publishes while the node runs, before the primary sink,
    // so a later `--max-output-rows` failure exits 4 with the side file already written.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id,g\n1,a\n2,b\n3,c\n");
    write_text(
        &dir.path().join("export.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{
                "id": "n0", "name": "N", "input_source": "original",
                "transformations": [{
                    "type": "Export", "column": "", "description": "", "enabled": true,
                    "params": {
                        "output_path": "side.csv", "format": "csv",
                        "csv_delimiter": "comma",
                    },
                    "order": 0,
                }],
            }],
        })
        .to_string(),
        "write a pipeline with an export",
    );

    let run = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["-p", "export.json", "--overwrite", "--max-output-rows", "2"])
        .output_or_abort("run an export with a row limit");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );

    assert_eq!(run.status.code(), Some(4), "{log}");
    assert!(log.contains("Output row limit exceeded"), "{log}");
    assert!(!dir.path().join("out.csv").exists(), "no primary output");
    assert_eq!(
        read_text(&dir.path().join("side.csv"), "read the surviving export"),
        "id,g\n1,a\n2,b\n3,c\n",
        "the export ran before the primary sink's limit"
    );
}

#[test]
fn existing_output_refusal_names_the_flag_that_replaces_it() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name\na\nb\n");
    let out_csv = dir.path().join("out.csv");
    let ncl = create_pipeline(dir.path(), &csv, &out_csv);
    let run = |extra: &[&str]| {
        cli()
            .args([
                "-p",
                ncl.utf8_or_abort("convert test path to UTF-8"),
                "-i",
                csv.utf8_or_abort("convert test path to UTF-8"),
                "-o",
                out_csv.utf8_or_abort("convert test path to UTF-8"),
            ])
            .args(extra)
            .output_or_abort("run pipeline against an existing output")
    };

    let first = run(&[]);
    assert!(
        first.status.success(),
        "the first run publishes the output: {}",
        String::from_utf8_lossy(&first.stderr)
    );
    let published = must_ok(
        std::fs::read_to_string(&out_csv),
        "read the published output",
    );

    let refused = run(&[]);
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(
        !refused.status.success(),
        "a second run must not replace the output: {stderr}"
    );
    assert!(
        stderr.contains("--overwrite"),
        "the refusal must name the flag: {stderr}"
    );
    assert_eq!(
        must_ok(
            std::fs::read_to_string(&out_csv),
            "re-read the published output"
        ),
        published,
        "a refused run leaves the existing output untouched"
    );

    let replaced = run(&["--overwrite"]);
    assert!(
        replaced.status.success(),
        "--overwrite replaces the output: {}",
        String::from_utf8_lossy(&replaced.stderr)
    );
}

#[test]
fn an_empty_node_name_is_refused_instead_of_panicking() {
    // `Pipeline::from_durable_spec` asserted a non-empty name while the CLI converted the loaded
    // pipeline, before validation could report `Node 'a' name must not be empty`.
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name\na\n");
    let out_csv = dir.path().join("out.csv");
    let pipeline = dir.path().join("empty-name.json");
    write_text(
        &pipeline,
        &serde_json::json!({
            "version": "0.1.0",
            "io": {
                "input_files": [csv.utf8_or_abort("convert test path to UTF-8")],
                "output_file": out_csv.utf8_or_abort("convert test path to UTF-8"),
            },
            "pipeline": [{
                "id": "a", "name": "", "input_source": "original", "transformations": [],
            }],
        })
        .to_string(),
        "write a JSON pipeline with an empty node name",
    );

    for args in [
        vec!["-p", pipeline.utf8_or_abort("convert test path to UTF-8")],
        vec![
            "validate",
            "-p",
            pipeline.utf8_or_abort("convert test path to UTF-8"),
        ],
    ] {
        let run = cli()
            .env_remove("RUST_LOG")
            .args(&args)
            .output_or_abort("run a pipeline with an empty node name");
        let stderr = String::from_utf8_lossy(&run.stderr);
        assert_ne!(run.status.code(), Some(101), "must not panic: {stderr}");
        assert_eq!(run.status.code(), Some(3), "{stderr}");
        assert!(stderr.contains("name must not be empty"), "{stderr}");
    }
}

#[test]
fn empty_and_oversized_contract_names_are_unknown_instead_of_panicking() {
    // `contracts ''` and `contracts <5000 chars>` tripped debug/assert bounds (exit 101).
    let dir = temp_dir();
    let long_name = "a".repeat(5000);
    for name in ["", long_name.as_str()] {
        let run = cli()
            .env_remove("RUST_LOG")
            .args(["contracts", name])
            .output_or_abort("query a transformation contract");
        let stderr = String::from_utf8_lossy(&run.stderr);
        assert_ne!(
            run.status.code(),
            Some(101),
            "contracts {name:?} must not panic: {stderr}"
        );
        assert_eq!(run.status.code(), Some(3), "{stderr}");
        assert!(stderr.contains("Unknown transformation"), "{stderr}");
    }
    let _ = dir;
}

#[test]
fn empty_paths_are_refused_instead_of_panicking() {
    // `convert '' x.json`, `convert p.json ''`, `validate -p ''`, and `new --output ''` each
    // tripped a debug assertion (exit 101) before their real checks.
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name\na\n");
    let out_csv = dir.path().join("out.csv");
    let pipeline = create_pipeline(dir.path(), &csv, &out_csv);
    let pipeline_path = pipeline.utf8_or_abort("convert test path to UTF-8");

    for (label, args) in [
        ("convert input", vec!["convert", "", "out.json"]),
        ("convert output", vec!["convert", pipeline_path, ""]),
        ("validate", vec!["validate", "-p", ""]),
        ("new", vec!["new", "--output", ""]),
    ] {
        let run = cli()
            .env_remove("RUST_LOG")
            .args(&args)
            .output_or_abort("run with an empty path");
        let stderr = String::from_utf8_lossy(&run.stderr);
        assert_ne!(
            run.status.code(),
            Some(101),
            "{label} must not panic: {stderr}"
        );
        assert!(
            matches!(run.status.code(), Some(2 | 3)),
            "{label} exits with a configuration or missing-file code: {stderr}"
        );
        assert_ne!(stderr, "", "{label} names the problem");
    }
}

#[test]
fn an_empty_lib_path_is_refused_instead_of_panicking() {
    // `--lib-path ''` tripped a debug assertion (exit 101) before the existence check.
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name\na\n");
    let out_csv = dir.path().join("out.csv");
    let pipeline = create_pipeline(dir.path(), &csv, &out_csv);

    let run = cli()
        .env_remove("RUST_LOG")
        .args([
            "-p",
            pipeline.utf8_or_abort("convert test path to UTF-8"),
            "--lib-path",
            "",
        ])
        .output_or_abort("run with an empty lib path");
    let stderr = String::from_utf8_lossy(&run.stderr);

    assert_eq!(run.status.code(), Some(3), "{stderr}");
    assert!(stderr.contains("--lib-path must not be empty"), "{stderr}");
}

#[test]
fn a_pipeline_with_no_nodes_says_the_output_copies_the_input() {
    // A misspelled top-level `pipeline` key loads with no nodes, and the run then copies the
    // input to the output and exits 0.
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name\na\n");
    let out_csv = dir.path().join("out.csv");
    let pipeline = dir.path().join("typo.json");
    write_text(
        &pipeline,
        &serde_json::json!({
            "version": "0.1.0",
            "io": {
                "input_files": [csv.utf8_or_abort("convert test path to UTF-8")],
                "output_file": out_csv.utf8_or_abort("convert test path to UTF-8"),
            },
            "pipline": [{
                "id": "n1", "name": "N", "input_source": "original", "transformations": [],
            }],
        })
        .to_string(),
        "write a JSON pipeline with a misspelled pipeline key",
    );

    let run = cli()
        .env_remove("RUST_LOG")
        .args(["-p", pipeline.utf8_or_abort("convert test path to UTF-8")])
        .output_or_abort("run a JSON pipeline with no nodes");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );

    assert!(run.status.success(), "{log}");
    assert!(
        log.contains("the pipeline has no nodes, so the output is a copy of the input"),
        "{log}"
    );
    assert!(log.contains("pipline"), "the ignored key is named: {log}");
}

#[test]
fn an_output_override_supplies_a_missing_pipeline_output() {
    // The file-driven runtime needs an output in the pipeline or the request; `-o` is the
    // documented second source, and the receipt must record the override as the sink.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "name\nada\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"] },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write an output-less pipeline",
    );

    let refused = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["-p", "p.json"])
        .output_or_abort("run an output-less pipeline");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&refused.stdout),
        String::from_utf8_lossy(&refused.stderr)
    );
    assert_eq!(refused.status.code(), Some(3), "{log}");
    assert!(
        log.contains("requires an output file in the pipeline or request overrides"),
        "{log}"
    );

    let run = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args([
            "-p",
            "p.json",
            "-o",
            "out.csv",
            "--audit-receipt",
            "receipt.json",
            "--execution-timestamp",
            "2026-05-05T00:00:00Z",
        ])
        .output_or_abort("run with an output override");
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the override output"),
        "name\nada\n"
    );
    let receipt: serde_json::Value = serde_json::from_str(&read_text(
        &dir.path().join("receipt.json"),
        "read the override receipt",
    ))
    .expect("the receipt is JSON");
    let sinks: Vec<&str> = receipt["facts"]["file_artifacts"]
        .as_array()
        .expect("file artifacts")
        .iter()
        .filter(|artifact| artifact["direction"] == "sink")
        .filter_map(|artifact| artifact["artifact_identity"].as_str())
        .collect();
    assert_eq!(sinks, ["out.csv"]);
}

#[test]
fn an_output_may_replace_input_data_but_never_the_pipeline_file() {
    // `-o p.json --overwrite` wrote the rows over the pipeline file and exited 0.
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name\na\n");
    let out_csv = dir.path().join("out.csv");
    let pipeline = create_pipeline(dir.path(), &csv, &out_csv);
    let pipeline_path = pipeline.utf8_or_abort("convert test path to UTF-8");
    let original = must_ok(
        std::fs::read_to_string(&pipeline),
        "read the pipeline definition",
    );

    let refused = cli()
        .args(["-p", pipeline_path, "-o", pipeline_path, "--overwrite"])
        .output_or_abort("run with the pipeline file as the output");
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(
        !refused.status.success(),
        "the pipeline file must be protected: {stderr}"
    );
    assert!(
        stderr.contains("--output must not replace the --pipeline file"),
        "{stderr}"
    );
    assert_eq!(
        must_ok(
            std::fs::read_to_string(&pipeline),
            "re-read the pipeline definition"
        ),
        original,
        "the refused run leaves the pipeline definition untouched"
    );

    let replaced = cli()
        .args([
            "-p",
            pipeline_path,
            "-o",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "--overwrite",
        ])
        .output_or_abort("run with an input data file as the output");
    assert!(
        replaced.status.success(),
        "--overwrite still replaces input data: {}",
        String::from_utf8_lossy(&replaced.stderr)
    );
}

#[test]
fn execution_settings_the_runtime_ignores_are_named_in_a_warning() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name\na\n");
    let out_csv = dir.path().join("out.csv");
    let run = |execution: &str| {
        let pipeline = format!(
            r#"{{
  version = "0.1.0",
  io = {{ input_files = ["{input}"], output_file = "{output}" }},
  {execution}
  pipeline = [{{ id = "n1", name = "Pass", input_source = "original", transformations = [] }}],
}}"#,
            input = csv.utf8_or_abort("convert test path to UTF-8"),
            output = out_csv.utf8_or_abort("convert test path to UTF-8"),
        );
        let ncl = dir.path().join("execution.ncl");
        write_text(&ncl, &pipeline, "write pipeline with an execution block");
        let output = cli()
            .args([
                "-p",
                ncl.utf8_or_abort("convert test path to UTF-8"),
                "--overwrite",
            ])
            .output_or_abort("run pipeline with an execution block");
        assert!(
            output.status.success(),
            "the run succeeds: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    };

    let ignored = run("execution = { memory_limit_mb = 1, timeout_secs = 1 },");
    assert!(
        ignored.contains("stored but not applied")
            && ignored.contains("memory_limit_mb = 1")
            && ignored.contains("timeout_secs = 1"),
        "the ignored settings are named: {ignored}"
    );

    let plain = run("");
    assert!(
        !plain.contains("stored but not applied"),
        "a pipeline without an execution block stays quiet: {plain}"
    );
}

#[test]
fn json_execution_settings_match_the_nickel_bounds() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id\n1\n");
    for (execution, field) in [
        (
            serde_json::json!({ "memory_limit_mb": 0 }),
            "execution.memory_limit_mb",
        ),
        (
            serde_json::json!({ "timeout_secs": 0 }),
            "execution.timeout_secs",
        ),
        (
            serde_json::json!({ "batch_size_rows": 0 }),
            "execution.batch_size_rows",
        ),
        (
            serde_json::json!({ "log_level": "bogus" }),
            "execution.log_level",
        ),
    ] {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "execution": execution,
                "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                               "transformations": [] }],
            })
            .to_string(),
            "write a JSON pipeline with an out-of-contract execution setting",
        );
        let refused = cli()
            .current_dir(dir.path())
            .env_remove("RUST_LOG")
            .args(["validate", "-p", "p.json"])
            .output_or_abort("validate an out-of-contract execution setting");
        assert_eq!(refused.status.code(), Some(3), "{field}");
        let stderr = String::from_utf8_lossy(&refused.stderr);
        assert!(stderr.contains(field), "{field}: {stderr}");
    }

    write_text(
        &dir.path().join("ok.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "execution": { "memory_limit_mb": 1, "timeout_secs": 1,
                           "batch_size_rows": 1, "log_level": "debug" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a JSON pipeline with valid execution settings",
    );
    let accepted = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["validate", "-p", "ok.json"])
        .output_or_abort("validate valid JSON execution settings");
    assert!(
        accepted.status.success(),
        "{}",
        String::from_utf8_lossy(&accepted.stderr)
    );
}

#[test]
fn json_metadata_matches_the_nickel_contract() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id\n1\n");
    for (metadata, field) in [
        (
            serde_json::json!({ "created_at": "not-a-date" }),
            "metadata.created_at",
        ),
        (serde_json::json!({ "tags": [""] }), "metadata.tags"),
        (serde_json::json!({ "name": "  " }), "metadata.name"),
    ] {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "metadata": metadata,
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                               "transformations": [] }],
            })
            .to_string(),
            "write a JSON pipeline with invalid metadata",
        );
        let refused = cli()
            .current_dir(dir.path())
            .env_remove("RUST_LOG")
            .args(["validate", "-p", "p.json"])
            .output_or_abort("validate invalid metadata");
        assert_eq!(refused.status.code(), Some(3), "{field}");
        let stderr = String::from_utf8_lossy(&refused.stderr);
        assert!(stderr.contains(field), "{field}: {stderr}");
    }

    write_text(
        &dir.path().join("ok.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "metadata": { "created_at": "2026-01-01T00:00:00Z", "name": "fixture",
                          "tags": ["test"] },
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a JSON pipeline with valid metadata",
    );
    let accepted = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["validate", "-p", "ok.json"])
        .output_or_abort("validate valid metadata");
    assert!(
        accepted.status.success(),
        "{}",
        String::from_utf8_lossy(&accepted.stderr)
    );
}

#[test]
fn disabled_transformations_are_not_contract_checked() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id\n1\n");
    for (enabled, accepted) in [(false, true), (true, false)] {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                    "transformations": [{
                        "type": "Deduplicate", "column": "", "description": "",
                        "enabled": enabled, "params": { "colums": "id" },
                        "where_clause": null, "validate": null,
                        "output_mode": "replace", "order": 0,
                    }] }],
            })
            .to_string(),
            "write a pipeline with a bad disabled parameter",
        );
        let result = cli()
            .current_dir(dir.path())
            .env_remove("RUST_LOG")
            .args(["validate", "-p", "p.json"])
            .output_or_abort("validate a disabled contract violation");
        if accepted {
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            let run = cli()
                .current_dir(dir.path())
                .env_remove("RUST_LOG")
                .args(["-p", "p.json", "--overwrite"])
                .output_or_abort("run a disabled contract violation");
            assert!(run.status.success());
            let log = format!(
                "{}{}",
                String::from_utf8_lossy(&run.stdout),
                String::from_utf8_lossy(&run.stderr)
            );
            assert!(!log.contains("break their contracts"), "{log}");
        } else {
            assert_eq!(result.status.code(), Some(3));
            let stderr = String::from_utf8_lossy(&result.stderr);
            assert!(stderr.contains("unknown parameter 'colums'"), "{stderr}");
        }
    }
}

#[test]
fn json_pipelines_accept_a_utf8_bom() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id\n1\n");
    let pipeline = serde_json::json!({
        "version": "0.1.0",
        "extra": 1,
        "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
        "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                       "transformations": [] }],
    });
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(pipeline.to_string().as_bytes());
    must_ok(
        std::fs::write(dir.path().join("p.json"), bytes),
        "write a BOM-prefixed JSON pipeline",
    );
    let validated = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["validate", "-p", "p.json"])
        .output_or_abort("validate a BOM-prefixed pipeline");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&validated.stdout),
        String::from_utf8_lossy(&validated.stderr)
    );
    assert_eq!(validated.status.code(), Some(0), "{log}");
    assert!(log.contains("keys the JSON loader ignores"), "{log}");

    let run = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["-p", "p.json", "--overwrite"])
        .output_or_abort("run a BOM-prefixed pipeline");
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(dir.path().join("out.csv").exists());

    let converted = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["convert", "p.json", "q.ncl"])
        .output_or_abort("convert a BOM-prefixed pipeline");
    assert!(
        converted.status.success(),
        "{}",
        String::from_utf8_lossy(&converted.stderr)
    );
    assert!(dir.path().join("q.ncl").exists());
}

#[test]
fn nickel_pipelines_accept_a_utf8_bom() {
    let dir = temp_dir();
    create_csv(dir.path(), "input.csv", "name\nab\n");
    let created = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["new", "--output", "p.ncl"])
        .output_or_abort("create a Nickel template");
    assert!(created.status.success());
    let source = must_ok(std::fs::read(dir.path().join("p.ncl")), "read the template");
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(&source);
    must_ok(
        std::fs::write(dir.path().join("p.ncl"), bytes),
        "prefix the template with a BOM",
    );

    let validated = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["validate", "-p", "p.ncl"])
        .output_or_abort("validate a BOM-prefixed Nickel pipeline");
    assert!(
        validated.status.success(),
        "{}",
        String::from_utf8_lossy(&validated.stderr)
    );
    let run = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["-p", "p.ncl", "--overwrite"])
        .output_or_abort("run a BOM-prefixed Nickel pipeline");
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let converted = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["convert", "p.ncl", "q.json"])
        .output_or_abort("convert a BOM-prefixed Nickel pipeline");
    assert!(
        converted.status.success(),
        "{}",
        String::from_utf8_lossy(&converted.stderr)
    );
    assert!(dir.path().join("q.json").exists());
}

#[test]
fn preserves_text_pipelines_accept_a_utf8_bom() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id\n1\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a JSON pipeline for Preserves conversion",
    );
    let converted = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["convert", "p.json", "p.pr"])
        .output_or_abort("convert a pipeline to Preserves text");
    assert!(converted.status.success());
    let source = must_ok(
        std::fs::read(dir.path().join("p.pr")),
        "read Preserves text",
    );
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(&source);
    must_ok(
        std::fs::write(dir.path().join("p.pr"), bytes),
        "prefix Preserves text with a BOM",
    );
    let validated = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["validate", "-p", "p.pr"])
        .output_or_abort("validate a BOM-prefixed Preserves pipeline");
    assert!(
        validated.status.success(),
        "{}",
        String::from_utf8_lossy(&validated.stderr)
    );
    let back = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["convert", "p.pr", "q.json"])
        .output_or_abort("convert a BOM-prefixed Preserves pipeline");
    assert!(
        back.status.success(),
        "{}",
        String::from_utf8_lossy(&back.stderr)
    );
    assert!(dir.path().join("q.json").exists());
}

#[test]
fn enum_valued_cli_options_ignore_surrounding_whitespace() {
    let dir = temp_dir();
    let created = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["new", "--template", " composed ", "--output", "c.ncl"])
        .output_or_abort("create a template with padded name");
    assert!(
        created.status.success(),
        "{}",
        String::from_utf8_lossy(&created.stderr)
    );
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [],
        })
        .to_string(),
        "write a JSON pipeline",
    );
    let converted = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["convert", "p.json", "q.ncl", "--from", " JSON "])
        .output_or_abort("convert with padded format");
    assert!(
        converted.status.success(),
        "{}",
        String::from_utf8_lossy(&converted.stderr)
    );
    assert!(dir.path().join("q.ncl").exists());
}

#[test]
fn day_offsets_outside_the_safe_range_fail_without_panicking() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "d\n2026-01-01\n");
    for (kind, days) in [
        ("AddDays", "9223372036854775807"),
        ("SubtractDays", "-9223372036854775807"),
    ] {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                    "transformations": [
                        { "type": "ParseDate", "column": "d", "description": "",
                          "enabled": true, "params": { "format": "%Y-%m-%d" },
                          "where_clause": null, "validate": null,
                          "output_mode": "replace", "order": 0 },
                        { "type": kind, "column": "d", "description": "",
                          "enabled": true, "params": { "days": days },
                          "where_clause": null, "validate": null,
                          "output_mode": "replace", "order": 1 },
                    ] }],
            })
            .to_string(),
            "write a pipeline with an unsafe day offset",
        );
        let validated = cli()
            .current_dir(dir.path())
            .env_remove("RUST_LOG")
            .args(["validate", "-p", "p.json"])
            .output_or_abort("validate an unsafe day offset");
        assert_eq!(validated.status.code(), Some(3), "{kind}");
        let run = cli()
            .current_dir(dir.path())
            .env_remove("RUST_LOG")
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run an unsafe day offset");
        assert_eq!(run.status.code(), Some(4), "{kind}");
        let stderr = String::from_utf8_lossy(&run.stderr);
        assert!(
            stderr.contains("must be between -90000000 and 90000000 days"),
            "{kind}: {stderr}"
        );
    }
}

#[test]
fn abs_refuses_the_unrepresentable_signed_minimum() {
    let dir = temp_dir();
    for (data, expected) in [
        (
            "x\n-9223372036854775808\n",
            Some("cannot represent the minimum signed integer"),
        ),
        (
            "x\n-170141183460469231731687303715884105728\n",
            Some("cannot represent the minimum signed integer"),
        ),
        ("x\n-5\n5\n", None),
    ] {
        must_ok(
            std::fs::write(dir.path().join("in.csv"), data),
            "write an Abs input",
        );
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                    "transformations": [{ "type": "Abs", "column": "x",
                        "description": "", "enabled": true, "params": {},
                        "where_clause": null, "validate": null,
                        "output_mode": "replace", "order": 0 }] }],
            })
            .to_string(),
            "write an Abs pipeline",
        );
        let output = cli()
            .current_dir(dir.path())
            .env_remove("RUST_LOG")
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run Abs");
        match expected {
            Some(message) => {
                assert_eq!(output.status.code(), Some(4));
                let stderr = String::from_utf8_lossy(&output.stderr);
                assert!(stderr.contains(message), "{stderr}");
            }
            None => {
                assert!(output.status.success());
                assert_eq!(
                    must_ok(
                        std::fs::read_to_string(dir.path().join("out.csv")),
                        "read Abs output"
                    ),
                    "x\n5\n5\n"
                );
            }
        }
    }
}

#[test]
fn sql_like_wildcards_match_newlines() {
    let dir = temp_dir();
    must_ok(
        std::fs::write(dir.path().join("in.csv"), b"x\n\"a\nb\"\n"),
        "write a multiline CSV value",
    );
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                "transformations": [{ "type": "SqlQuery", "column": "",
                    "description": "", "enabled": true,
                    "params": { "query": "SELECT x LIKE 'a%b' AS y FROM input" },
                    "where_clause": null, "validate": null,
                    "output_mode": "replace", "order": 0 }] }],
        })
        .to_string(),
        "write a newline LIKE pipeline",
    );
    let output = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["-p", "p.json", "--overwrite"])
        .output_or_abort("run a newline LIKE query");
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        must_ok(
            std::fs::read_to_string(dir.path().join("out.csv")),
            "read the LIKE output",
        ),
        "y\ntrue\n"
    );
}

#[test]
fn sql_abs_refuses_the_unrepresentable_signed_minimum() {
    let dir = temp_dir();
    let run = |input: &str, query: &str| {
        must_ok(
            std::fs::write(dir.path().join("in.csv"), input),
            "write an ABS input",
        );
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                    "transformations": [{ "type": "SqlQuery", "column": "",
                        "description": "", "enabled": true,
                        "params": { "query": query },
                        "where_clause": null, "validate": null,
                        "output_mode": "replace", "order": 0 }] }],
            })
            .to_string(),
            "write a SQL ABS pipeline",
        );
        std::fs::remove_file(dir.path().join("out.csv")).ok();
        let output = cli()
            .current_dir(dir.path())
            .env_remove("RUST_LOG")
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run SQL ABS");
        (
            output.status.code(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
            std::fs::read_to_string(dir.path().join("out.csv")).ok(),
        )
    };

    for input in [
        "x\n-9223372036854775808\n",
        "x\n-170141183460469231731687303715884105728\n",
    ] {
        let (code, stderr, written) = run(input, "SELECT ABS(x) AS y FROM input");
        assert_eq!(code, Some(4), "{stderr}");
        assert_eq!(written, None);
        assert!(
            stderr.contains("ABS cannot represent the minimum signed integer"),
            "{stderr}"
        );
    }

    // A literal ABS must not install the result-checking map on an unknown dtype.
    let (code, stderr, written) = run("x\n1\n", "SELECT ABS(-7) AS y FROM input");
    assert_eq!(code, Some(0), "{stderr}");
    assert_eq!(written.as_deref(), Some("y\n7\n"));
}

#[test]
fn aggregate_alias_must_be_a_real_output_name() {
    let dir = temp_dir();
    must_ok(
        std::fs::write(dir.path().join("in.csv"), "g,x\na,1\na,2\n"),
        "write an aggregate input",
    );
    for (alias, expected) in [
        ("", "Sum parameter 'alias': must not be empty"),
        ("  ", "Sum parameter 'alias': must not be empty"),
        (
            "*",
            "Sum parameter 'alias': '*' is the whole-row placeholder, not an output column name",
        ),
    ] {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                    "transformations": [{ "type": "Sum", "column": "x",
                        "description": "", "enabled": true,
                        "params": { "alias": alias },
                        "where_clause": null, "validate": null,
                        "output_mode": "replace", "order": 0 }] }],
            })
            .to_string(),
            "write an aggregate alias pipeline",
        );
        for args in [
            vec!["validate", "-p", "p.json"],
            vec!["-p", "p.json", "--overwrite"],
        ] {
            let output = cli()
                .current_dir(dir.path())
                .env_remove("RUST_LOG")
                .args(args)
                .output_or_abort("check an aggregate alias");
            assert_eq!(output.status.code(), Some(3), "alias {alias:?}");
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert!(stderr.contains(expected), "{alias:?}: {stderr}");
        }
    }

    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                "transformations": [{ "type": "Sum", "column": "x",
                    "description": "", "enabled": true,
                    "params": { "group_by": "g", "alias": "g" },
                    "where_clause": null, "validate": null,
                    "output_mode": "replace", "order": 0 }] }],
        })
        .to_string(),
        "write a grouping-alias pipeline",
    );
    let output = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["validate", "-p", "p.json"])
        .output_or_abort("check a grouping-column alias");
    assert_eq!(output.status.code(), Some(3));
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("repeats grouping column 'g'; choose a different alias"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn aggregate_group_by_must_not_repeat_a_column() {
    let dir = temp_dir();
    must_ok(
        std::fs::write(dir.path().join("in.csv"), "g,x\na,1\na,2\n"),
        "write a duplicate group_by input",
    );
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                "transformations": [{ "type": "Sum", "column": "x",
                    "description": "", "enabled": true,
                    "params": { "group_by": "g,g" },
                    "where_clause": null, "validate": null,
                    "output_mode": "replace", "order": 0 }] }],
        })
        .to_string(),
        "write a duplicate group_by pipeline",
    );
    for args in [
        vec!["validate", "-p", "p.json"],
        vec!["-p", "p.json", "--overwrite"],
    ] {
        let output = cli()
            .current_dir(dir.path())
            .env_remove("RUST_LOG")
            .args(args)
            .output_or_abort("check a duplicate group_by");
        assert_eq!(output.status.code(), Some(3));
        assert!(
            String::from_utf8_lossy(&output.stderr)
                .contains("grouping column 'g' is listed more than once"),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn sql_unary_minus_refuses_the_unrepresentable_signed_minimum() {
    let dir = temp_dir();
    must_ok(
        std::fs::write(dir.path().join("in.csv"), "x\n-9223372036854775808\n"),
        "write a negation input",
    );
    let run = |query: &str| {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                    "transformations": [{ "type": "SqlQuery", "column": "",
                        "description": "", "enabled": true,
                        "params": { "query": query },
                        "where_clause": null, "validate": null,
                        "output_mode": "replace", "order": 0 }] }],
            })
            .to_string(),
            "write a negation pipeline",
        );
        std::fs::remove_file(dir.path().join("out.csv")).ok();
        let output = cli()
            .current_dir(dir.path())
            .env_remove("RUST_LOG")
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run a negation query");
        (
            output.status.code(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
            dir.path().join("out.csv").exists(),
        )
    };

    let (code, stderr, wrote) = run("SELECT -x AS y FROM input");
    assert_eq!(code, Some(4), "{stderr}");
    assert!(!wrote);
    assert!(
        stderr.contains("unary minus cannot represent the minimum signed integer"),
        "{stderr}"
    );

    let (code, stderr, wrote) = run("SELECT -7 AS y FROM input");
    assert_eq!(code, Some(0), "{stderr}");
    assert!(wrote);
    assert_eq!(
        must_ok(
            std::fs::read_to_string(dir.path().join("out.csv")),
            "read the literal negation output",
        ),
        "y\n-7\n"
    );
}

#[test]
fn sql_unary_minus_refuses_the_int128_minimum() {
    let dir = temp_dir();
    must_ok(
        std::fs::write(
            dir.path().join("in.csv"),
            "x\n-170141183460469231731687303715884105728\n",
        ),
        "write an Int128 negation input",
    );
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                "transformations": [{ "type": "SqlQuery", "column": "",
                    "description": "", "enabled": true,
                    "params": { "query": "SELECT -x AS y FROM input" },
                    "where_clause": null, "validate": null,
                    "output_mode": "replace", "order": 0 }] }],
        })
        .to_string(),
        "write an Int128 negation pipeline",
    );
    let output = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["-p", "p.json", "--overwrite"])
        .output_or_abort("run an Int128 negation");
    assert_eq!(output.status.code(), Some(4));
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("unary minus cannot represent the minimum signed integer"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn sql_unary_minus_supports_int128_values() {
    let dir = temp_dir();
    must_ok(
        std::fs::write(
            dir.path().join("in.csv"),
            "x\n-123456789012345678901234567890\n123456789012345678901234567890\n",
        ),
        "write an Int128 negation input",
    );
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                "transformations": [{ "type": "SqlQuery", "column": "",
                    "description": "", "enabled": true,
                    "params": { "query": "SELECT -x AS y FROM input" },
                    "where_clause": null, "validate": null,
                    "output_mode": "replace", "order": 0 }] }],
        })
        .to_string(),
        "write an Int128 negation pipeline",
    );
    let output = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["-p", "p.json", "--overwrite"])
        .output_or_abort("run an Int128 negation");
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        must_ok(
            std::fs::read_to_string(dir.path().join("out.csv")),
            "read the Int128 negation output",
        ),
        "y\n123456789012345678901234567890\n-123456789012345678901234567890\n"
    );
}

#[test]
fn aggregate_default_alias_must_not_repeat_the_source_column() {
    let dir = temp_dir();
    must_ok(
        std::fs::write(dir.path().join("in.csv"), "count\n1\n2\n"),
        "write a count-column input",
    );
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                "transformations": [{ "type": "Count", "column": "count",
                    "description": "", "enabled": true, "params": {},
                    "where_clause": null, "validate": null,
                    "output_mode": "replace", "order": 0 }] }],
        })
        .to_string(),
        "write a count-source alias pipeline",
    );
    for args in [
        vec!["validate", "-p", "p.json"],
        vec!["-p", "p.json", "--overwrite"],
    ] {
        let output = cli()
            .current_dir(dir.path())
            .env_remove("RUST_LOG")
            .args(args)
            .output_or_abort("check a count-source alias");
        assert_eq!(output.status.code(), Some(3));
        assert!(
            String::from_utf8_lossy(&output.stderr)
                .contains("repeats the source column 'count'; choose a different alias"),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn aggregate_default_alias_must_not_repeat_a_grouping_column() {
    let dir = temp_dir();
    must_ok(
        std::fs::write(dir.path().join("in.csv"), "x,x_sum\n1,2\n"),
        "write a default-alias grouping input",
    );
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                "transformations": [{ "type": "Sum", "column": "x",
                    "description": "", "enabled": true,
                    "params": { "group_by": "x_sum" },
                    "where_clause": null, "validate": null,
                    "output_mode": "replace", "order": 0 }] }],
        })
        .to_string(),
        "write a default-alias grouping pipeline",
    );
    for args in [
        vec!["validate", "-p", "p.json"],
        vec!["-p", "p.json", "--overwrite"],
    ] {
        let output = cli()
            .current_dir(dir.path())
            .env_remove("RUST_LOG")
            .args(args)
            .output_or_abort("check a default grouping alias");
        assert_eq!(output.status.code(), Some(3));
        assert!(
            String::from_utf8_lossy(&output.stderr)
                .contains("repeats grouping column 'x_sum'; choose a different alias"),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn aggregate_alias_must_not_overwrite_an_input_column() {
    let dir = temp_dir();
    must_ok(
        std::fs::write(dir.path().join("in.csv"), "x,x_sum\n1,99\n2,98\n"),
        "write an aggregate collision input",
    );
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                "transformations": [{ "type": "Sum", "column": "x",
                    "description": "", "enabled": true, "params": {},
                    "where_clause": null, "validate": null,
                    "output_mode": "replace", "order": 0 }] }],
        })
        .to_string(),
        "write an aggregate collision pipeline",
    );
    let output = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["-p", "p.json", "--overwrite"])
        .output_or_abort("run an aggregate collision");
    assert_eq!(output.status.code(), Some(4));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("output column 'x_sum' already exists in the input"),
        "{stderr}"
    );
}

#[test]
fn non_utf8_input_failure_says_how_to_re_encode_it() {
    let dir = temp_dir();
    let csv = dir.path().join("latin1.csv");
    must_ok(
        std::fs::write(&csv, b"name,city\nJos\xe9,Z\xfcrich\n"),
        "write Latin-1 CSV fixture",
    );
    let out_csv = dir.path().join("out.csv");
    let ncl = create_pipeline(dir.path(), &csv, &out_csv);
    let output = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out_csv.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run pipeline on a Latin-1 input");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success(),
        "invalid UTF-8 must not load: {stderr}"
    );
    assert!(
        stderr.contains("invalid utf-8"),
        "the failure keeps the reader's diagnosis: {stderr}"
    );
    assert!(
        stderr.contains("iconv"),
        "the failure names a re-encoding command: {stderr}"
    );
    assert!(!out_csv.exists(), "a failed read publishes nothing");
}

#[test]
fn a_dry_run_artifact_records_the_input_and_output_overrides() {
    // The help promises `--save-sg` is also written during `--dry-run` and that `--input`/
    // `--output` overrides are recorded in the artifact; only the failing-run case was tested.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "name\nada\n");
    create_csv(dir.path(), "other.csv", "name\nzoe\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "declared.csv" },
            "pipeline": [{ "id": "a", "name": "A", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a pipeline with declared io paths",
    );

    let run = cli()
        .current_dir(dir.path())
        .args([
            "-p",
            "p.json",
            "-i",
            "other.csv",
            "-o",
            "other_out.csv",
            "--dry-run",
            "--save-sg",
            "planned.sg",
            "--overwrite",
        ])
        .output_or_abort("plan a pipeline with overrides and an artifact");
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(
        dir.path().join("planned.sg").exists(),
        "--dry-run still writes the artifact"
    );
    assert!(
        !dir.path().join("other_out.csv").exists(),
        "--dry-run publishes no data output"
    );

    let converted = cli()
        .current_dir(dir.path())
        .args(["convert", "planned.sg", "planned.json"])
        .output_or_abort("convert the planned artifact to JSON");
    assert!(
        converted.status.success(),
        "{}",
        String::from_utf8_lossy(&converted.stderr)
    );
    let document: serde_json::Value = serde_json::from_str(&read_text(
        &dir.path().join("planned.json"),
        "read the converted artifact",
    ))
    .expect("the converted artifact is JSON");
    assert_eq!(
        document["io"]["input_files"],
        serde_json::json!(["other.csv"]),
        "the -i override is recorded"
    );
    assert_eq!(
        document["io"]["output_file"],
        serde_json::json!("other_out.csv"),
        "the -o override is recorded"
    );
}

#[test]
fn a_replayed_run_reports_a_cached_node_with_its_cache_keys() {
    // The audit receipt marks a replayed node `cached` and carries the keys; only `completed`
    // and `idle` were asserted anywhere in the CLI tests.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "name\nada\n");
    let pipeline = dir.path().join("p.json");
    write_text(
        &pipeline,
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{
                "id": "a", "name": "A", "input_source": "original",
                "transformations": [{
                    "type": "UpperCase", "column": "name", "description": "",
                    "enabled": true, "params": {}, "order": 0,
                }],
            }],
        })
        .to_string(),
        "write a cacheable pipeline",
    );

    let run = |receipt: &str| {
        let out = cli()
            .current_dir(dir.path())
            .args([
                "-p",
                "p.json",
                "--enable-cache",
                "--cache-dir",
                "cache",
                "--audit-receipt",
                receipt,
                "--execution-timestamp",
                "2026-11-01T00:00:00Z",
                "--overwrite",
            ])
            .output_or_abort("run a cacheable pipeline");
        assert!(
            out.status.success(),
            "{receipt}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let document: serde_json::Value =
            serde_json::from_str(&read_text(&dir.path().join(receipt), "read the receipt"))
                .expect("the receipt is JSON");
        (
            document,
            read_text(&dir.path().join("out.csv"), "read the output"),
        )
    };

    let (first, first_output) = run("first.json");
    assert_eq!(first["nodes"][0]["execution_state"], "completed");
    let (second, second_output) = run("second.json");
    assert_eq!(second["nodes"][0]["execution_state"], "cached");
    assert!(
        second["nodes"][0]["input_cache_key_u64"].is_u64(),
        "a replayed node carries its input key: {}",
        second["nodes"][0]
    );
    assert!(second["cache_hits"].as_u64().unwrap_or_default() >= 1);
    assert_eq!(
        first_output, second_output,
        "a replay publishes the same bytes"
    );
}

#[test]
fn a_streaming_fallback_still_uses_the_cache() {
    // `--enable-streaming` with a barrier falls back to chunked-output compatibility, which
    // materializes the result; the external cache must then apply (miss, then hit).
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "n\n1\n2\n3\n");
    write_text(
        &dir.path().join("sql.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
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
        "write a barrier pipeline",
    );
    let run = |receipt: &str| {
        std::fs::remove_file(dir.path().join("out.csv")).ok();
        std::fs::remove_file(dir.path().join(receipt)).ok();
        let out = cli()
            .current_dir(dir.path())
            .env_remove("RUST_LOG")
            .args([
                "-p",
                "sql.json",
                "--enable-streaming",
                "--enable-cache",
                "--cache-dir",
                "cache",
                "--audit-receipt",
                receipt,
                "--execution-timestamp",
                "2026-05-05T00:00:00Z",
            ])
            .output_or_abort("stream a barrier pipeline with the cache");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(out.status.success(), "{receipt}: {log}");
        let document: serde_json::Value =
            serde_json::from_str(&read_text(&dir.path().join(receipt), "read the receipt"))
                .expect("the receipt is JSON");
        (
            document,
            read_text(&dir.path().join("out.csv"), "read the output"),
        )
    };

    let (first, first_output) = run("first.json");
    assert_eq!(first_output, "total\n6\n");
    assert_eq!(
        first["plan"]["streaming_mode"],
        "chunked_output_compatibility"
    );
    assert_eq!(first["cache_hits"], 0);
    assert_eq!(first["cache_misses"], 1);
    assert_eq!(first["nodes"][0]["execution_state"], "completed");

    let (second, second_output) = run("second.json");
    assert_eq!(second_output, first_output);
    assert_eq!(second["cache_hits"], 1);
    assert_eq!(second["cache_misses"], 0);
    assert_eq!(second["nodes"][0]["execution_state"], "cached");
}

#[test]
fn a_validated_node_is_not_replayed_from_the_external_cache() {
    // `docs/cache-replay-provenance.md`: external replay is limited to nodes without validations,
    // because the cache stores only the primary DataFrame. Replaying a validated node would drop
    // the findings from later runs.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id\n1\n2\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{
                "id": "n0", "name": "N", "input_source": "original",
                "transformations": [],
                "validations": [{
                    "name": "r0", "column": "id", "expression": "id > 5",
                    "error_message": "too small", "severity": "warning",
                    "enabled": true, "order": 0, "mode": "warn", "where_clause": null,
                }],
            }],
        })
        .to_string(),
        "write a validated pipeline",
    );

    for attempt in 1..=2 {
        std::fs::remove_file(dir.path().join("out.csv")).ok();
        let out = cli()
            .current_dir(dir.path())
            .env_remove("RUST_LOG")
            .args([
                "-p",
                "p.json",
                "--enable-cache",
                "--cache-dir",
                "cache",
                "--overwrite",
            ])
            .output_or_abort("run a validated pipeline twice");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(out.status.success(), "attempt {attempt}: {log}");
        assert!(
            log.contains("Validation reported 0 error(s) and 2 warning(s)"),
            "attempt {attempt} must still run the rule: {log}"
        );
        assert_eq!(
            read_text(&dir.path().join("out.csv"), "read the validated output"),
            "id\n1\n2\n"
        );
    }
}

#[test]
fn a_changed_input_file_invalidates_the_cache() {
    // A cache keyed by path instead of input content would replay the previous output for new
    // data; the replay tests only ever rerun the same bytes.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "name\nada\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{
                "id": "a", "name": "A", "input_source": "original",
                "transformations": [{
                    "type": "UpperCase", "column": "name", "description": "",
                    "enabled": true, "params": {}, "order": 0,
                }],
            }],
        })
        .to_string(),
        "write a cacheable pipeline",
    );

    let run = |receipt: &str| {
        let out = cli()
            .current_dir(dir.path())
            .args([
                "-p",
                "p.json",
                "--enable-cache",
                "--cache-dir",
                "cache",
                "--audit-receipt",
                receipt,
                "--execution-timestamp",
                "2026-11-01T00:00:00Z",
                "--overwrite",
            ])
            .output_or_abort("run a cacheable pipeline");
        assert!(
            out.status.success(),
            "{receipt}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let document: serde_json::Value =
            serde_json::from_str(&read_text(&dir.path().join(receipt), "read the receipt"))
                .expect("the receipt is JSON");
        (
            document["nodes"][0]["execution_state"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
            read_text(&dir.path().join("out.csv"), "read the output"),
        )
    };

    let (state, output) = run("first.json");
    assert_eq!(state, "completed");
    assert_eq!(output, "name\nADA\n");

    create_csv(dir.path(), "in.csv", "name\nbob\n");
    let (state, output) = run("second.json");
    assert_eq!(
        state, "completed",
        "a changed input must not replay the cached node"
    );
    assert_eq!(output, "name\nBOB\n");

    let (state, output) = run("third.json");
    assert_eq!(state, "cached");
    assert_eq!(output, "name\nBOB\n");
}

#[test]
fn every_artifact_flag_is_refused_before_it_can_replace_the_output() {
    // Each artifact shares the output-admission check; a regression there would let a log or
    // report truncate the file the run publishes.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "n\n1\n");
    let pipeline = dir.path().join("p.json");
    write_text(
        &pipeline,
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "a", "name": "A", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a pipeline whose output is the artifact path",
    );

    let flags = [
        (["--log-file"], false),
        (["--validation-csv"], false),
        (["--validation-report"], false),
        (["--save-sg"], false),
        (["--audit-receipt"], true),
    ];
    for (flag, needs_timestamp) in flags {
        write_text(
            &dir.path().join("out.csv"),
            "PRECIOUS\n",
            "seed the declared output file",
        );
        let mut args = vec![
            "-p".to_string(),
            "p.json".to_string(),
            flag[0].to_string(),
            "out.csv".to_string(),
            "--overwrite".to_string(),
        ];
        if needs_timestamp {
            args.push("--execution-timestamp".to_string());
            args.push("2026-11-01T00:00:00Z".to_string());
        }
        let out = cli()
            .current_dir(dir.path())
            .args(&args)
            .output_or_abort("run with an artifact that names the output");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(3), "{args:?}: {stderr}");
        assert!(
            stderr.contains("must refer to different output destinations"),
            "{args:?}: {stderr}"
        );
        assert_eq!(
            read_text(&dir.path().join("out.csv"), "read the preserved output"),
            "PRECIOUS\n",
            "{flag:?} must be refused before it truncates the output"
        );
    }
}

#[test]
fn an_output_override_reports_its_own_format_mismatch() {
    // `-o` replaces the declared output path but not `io.output_format`, so `-o override.csv`
    // on a JSON pipeline wrote JSON into a CSV name with no warning.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "n\n1\n2\n");
    let pipeline = dir.path().join("p.json");
    write_text(
        &pipeline,
        &serde_json::json!({
            "version": "0.1.0",
            "io": {
                "input_files": ["in.csv"],
                "output_file": "declared.json",
                "output_format": "json",
            },
            "pipeline": [{ "id": "a", "name": "A", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a JSON-output pipeline",
    );

    for (override_name, expected_warning) in [
        (
            "override.csv",
            "the '-o' output file 'override.csv', which names csv",
        ),
        (
            "override.sg",
            "the '.sg' output file names a Seaglass pipeline document",
        ),
    ] {
        let out = cli()
            .current_dir(dir.path())
            .env_remove("RUST_LOG")
            .args(["-p", "p.json", "-o", override_name, "--overwrite"])
            .output_or_abort("run with a conflicting output override");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(out.status.success(), "{override_name}: {log}");
        assert!(
            log.contains(expected_warning),
            "{override_name} should warn: {log}"
        );
        assert_eq!(
            read_text(
                &dir.path().join(override_name),
                "read the overridden output"
            ),
            "[{\"n\":1},{\"n\":2}]",
            "the sink writes the declared format into the override path"
        );
    }

    let out = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["-p", "p.json", "-o", "override.json", "--overwrite"])
        .output_or_abort("run with a matching output override");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.status.success(), "{log}");
    assert!(
        !log.contains("disagrees"),
        "a matching override stays quiet: {log}"
    );
}

#[test]
fn a_usage_error_exits_with_the_documented_invalid_arguments_code() {
    // clap exits 2 for a usage error, but the help reserves 2 for a missing file and
    // documents 3 for invalid arguments, so a script could not tell the two apart.
    let cli_cases: [&[&str]; 2] = [&["--bogus"], &["validate"]];
    for args in cli_cases {
        let output = cli().args(args).output_or_abort("run with a usage error");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(3), "{args:?}: {stderr}");
        assert!(
            stderr.contains("unexpected argument") || stderr.contains("required arguments"),
            "{args:?}: {stderr}"
        );
    }

    let headless = || std::process::Command::new(env!("CARGO_BIN_EXE_seaglass-run"));
    let run_cases: [&[&str]; 2] = [&["--bogus"], &[]];
    for args in run_cases {
        let output = headless()
            .args(args)
            .output_or_abort("run the headless runner with a usage error");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(3), "{args:?}: {stderr}");
    }

    for mut binary in [cli(), headless()] {
        let output = binary.arg("--help").output_or_abort("print help");
        assert_eq!(output.status.code(), Some(0), "help still exits 0");
    }

    let missing = cli()
        .args(["validate", "-p", "absent.json"])
        .output_or_abort("validate a missing pipeline");
    assert_eq!(
        missing.status.code(),
        Some(2),
        "a missing file keeps the documented code"
    );
}

#[test]
fn a_fail_mode_validation_stop_writes_a_failure_receipt_naming_the_rule() {
    // A fail-mode rule stops the run after the node executes; the receipt must name the
    // rule, row and value, and no output file may be published.
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "n\n1\n2\n");
    let out_csv = dir.path().join("out.csv");
    let receipt = dir.path().join("receipt.json");
    let pipeline = dir.path().join("fail.json");
    write_text(
        &pipeline,
        &serde_json::json!({
            "version": "0.1.0",
            "io": {
                "input_files": [csv.utf8_or_abort("convert test path to UTF-8")],
                "output_file": out_csv.utf8_or_abort("convert test path to UTF-8"),
            },
            "pipeline": [{
                "id": "n1", "name": "N", "input_source": "original",
                "transformations": [],
                "validations": [{
                    "name": "small", "column": "n", "expression": "n < 2",
                    "error_message": "too big", "severity": "error",
                    "enabled": true, "order": 0, "mode": "fail",
                }],
            }],
        })
        .to_string(),
        "write a pipeline with a fail-mode rule",
    );

    let run = cli()
        .args([
            "-p",
            pipeline.utf8_or_abort("convert test path to UTF-8"),
            "--audit-receipt",
            receipt.utf8_or_abort("convert test path to UTF-8"),
            "--execution-timestamp",
            "2026-11-01T00:00:00Z",
            "--overwrite",
        ])
        .output_or_abort("run a fail-mode validation stop");

    assert_eq!(run.status.code(), Some(4));
    assert!(!out_csv.exists(), "a fail-mode stop publishes nothing");
    let document: serde_json::Value =
        serde_json::from_str(&read_text(&receipt, "read the failure receipt"))
            .expect("the failure receipt is JSON");
    let error = document["error"]
        .as_str()
        .expect("the receipt carries an error");
    assert!(
        error.contains("validation 'small' reported 1 fail-mode violation(s)")
            && error.contains("too big (column 'n', row 1, value '2')"),
        "{error}"
    );
    assert_eq!(document["nodes"][0]["execution_state"], "completed");
}

#[test]
fn a_whole_table_aggregate_rule_without_group_by_reports_every_row_or_none() {
    // Docs: `COUNT(*) = 6` without GROUP BY is a row predicate whose value is the table-wide
    // aggregate, so a false rule reports every row and a true one reports none. Only the true
    // direction was covered.
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "v\n1\n2\n3\n4\n5\n6\n");
    let out_csv = dir.path().join("out.csv");
    let report = dir.path().join("report.kv");
    let write_pipeline = |expression: &str| {
        let pipeline = dir.path().join("count.json");
        write_text(
            &pipeline,
            &serde_json::json!({
                "version": "0.1.0",
                "io": {
                    "input_files": [csv.utf8_or_abort("convert test path to UTF-8")],
                    "output_file": out_csv.utf8_or_abort("convert test path to UTF-8"),
                },
                "pipeline": [{
                    "id": "n1", "name": "N", "input_source": "original",
                    "transformations": [],
                    "validations": [{
                        "name": "count", "column": "v", "expression": expression,
                        "error_message": "wrong count", "severity": "error",
                        "enabled": true, "order": 0, "mode": "collect",
                    }],
                }],
            })
            .to_string(),
            "write a pipeline with a whole-table rule",
        );
        pipeline.to_string_lossy().into_owned()
    };

    let failing = write_pipeline("COUNT(*) = 7");
    let run = cli()
        .args([
            "-p",
            failing.as_str(),
            "--validation-report",
            report.utf8_or_abort("convert test path to UTF-8"),
            "--overwrite",
        ])
        .output_or_abort("run a failing whole-table rule");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(run.status.success(), "{log}");
    assert!(
        log.contains("Validation reported 6 error(s)"),
        "a false whole-table rule reports every row: {log}"
    );
    let kv = read_text(&report, "read the whole-table report");
    let rows = kv
        .lines()
        .filter(|line| line.starts_with("type=\"row\""))
        .count();
    assert_eq!(
        rows, 6,
        "one record per row, not one aggregate record: {kv}"
    );

    let passing = write_pipeline("COUNT(*) = 6");
    let run = cli()
        .args(["-p", passing.as_str(), "--overwrite"])
        .output_or_abort("run a passing whole-table rule");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(run.status.success(), "{log}");
    assert!(
        log.contains("Validation rules passed without filtering rows"),
        "a true whole-table rule reports nothing: {log}"
    );
}

#[test]
fn blank_validation_rule_names_are_refused_before_execution() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "n\n5\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [],
                           "validations": [{ "name": "  ", "column": "n",
                               "expression": "n > 0", "error_message": "neg",
                               "enabled": true, "order": 0, "mode": "warn" }] }],
        })
        .to_string(),
        "write a pipeline with a blank validation name",
    );
    for args in [
        ["validate", "-p", "p.json"],
        ["-p", "p.json", "--overwrite"],
    ] {
        let output = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(args)
            .output_or_abort("run with a blank validation name");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(3), "{args:?}: {stderr}");
        assert!(
            stderr.contains("validations[0].name must not be empty on node 'n0'"),
            "{args:?}: {stderr}"
        );
    }
}

#[test]
fn a_clean_validation_run_writes_header_only_reports() {
    // The guide promises both artifacts come from a completed run; a run with no findings
    // used to be untested, so a missing write or a stray empty record would go unnoticed.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "n\n5\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [],
                           "validations": [{ "name": "pos", "column": "n",
                               "expression": "n > 0", "error_message": "neg",
                               "severity": "warning", "enabled": true, "order": 0,
                               "mode": "warn" }] }],
        })
        .to_string(),
        "write a clean validation pipeline",
    );
    let output = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args([
            "-p",
            "p.json",
            "--overwrite",
            "--validation-csv",
            "rep.csv",
            "--validation-report",
            "rep.kv",
        ])
        .output_or_abort("run a clean validation pipeline");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.status.success(), "{log}");
    assert_eq!(
        read_text(&dir.path().join("rep.csv"), "read the clean CSV report"),
        "node_id,node_name,column,row,original_row,value,condition,message,rule\n"
    );
    let kv = read_text(
        &dir.path().join("rep.kv"),
        "read the clean key-value report",
    );
    assert_eq!(kv.lines().count(), 1, "one heading and no records: {kv}");
    assert!(kv.starts_with("# Validation Errors - "), "{kv}");
    assert!(log.contains("Validation CSV written to: rep.csv"), "{log}");
    assert!(
        log.contains("Validation report written to: rep.kv"),
        "{log}"
    );
}

#[test]
fn streaming_refuses_a_validation_rule_that_reads_the_whole_table() {
    // Streaming evaluated `COUNT(*) = 6` per chunk, so a six-row input that satisfies the rule
    // was reported as violating it in every two-row chunk.
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "v\n1\n2\n3\n4\n5\n6\n");
    let out_csv = dir.path().join("out.csv");
    let ncl = dir.path().join("count.ncl");
    write_text(
        &ncl,
        &format!(
            r#"let V = import "validations.ncl" in
{{
  version = "0.1.0",
  io = {{ input_files = ["{input}"], output_file = "{output}" }},
  pipeline = [{{
    id = "n1", name = "N", input_source = "original", transformations = [],
    validations = V.with_indices [
      V.rule "six" "COUNT(*) = 6" "wrong count" {{ mode = "collect", description = "d" }},
    ],
  }}],
}}"#,
            input = csv.utf8_or_abort("convert test path to UTF-8"),
            output = out_csv.utf8_or_abort("convert test path to UTF-8"),
        ),
        "write pipeline with a whole-table rule",
    );
    let ncl = ncl.utf8_or_abort("convert test path to UTF-8");

    let streamed = cli()
        .args([
            "-p",
            ncl,
            "--enable-streaming",
            "--streaming-chunk-size",
            "2",
        ])
        .output_or_abort("stream a pipeline with a whole-table rule");
    let stderr = String::from_utf8_lossy(&streamed.stderr);
    assert_eq!(streamed.status.code(), Some(4), "{stderr}");
    assert!(
        stderr.contains("Validation 'six' on node 'n1' calls an aggregate function")
            && stderr.contains(
                "Hint: run without --enable-streaming to process the whole input in memory"
            ),
        "{stderr}"
    );
    assert!(!out_csv.exists(), "a refused stream publishes nothing");

    let in_memory = cli()
        .args(["-p", ncl])
        .output_or_abort("run a pipeline with a whole-table rule in memory");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&in_memory.stdout),
        String::from_utf8_lossy(&in_memory.stderr)
    );
    assert!(in_memory.status.success(), "{log}");
    assert!(
        log.contains("Validation rules passed without filtering rows"),
        "the rule holds for the whole table: {log}"
    );
}

#[test]
fn streamed_validation_reports_count_rows_like_an_in_memory_run() {
    // Each two-row chunk was validated on its own, so the failing rows 1, 3, and 5 were all
    // reported as row 1.
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "v\n3\n1\n3\n2\n5\n1\n");
    let ncl = dir.path().join("rows.ncl");
    let out_csv = dir.path().join("out.csv");
    write_text(
        &ncl,
        &format!(
            r#"let V = import "validations.ncl" in
{{
  version = "0.1.0",
  io = {{ input_files = ["{input}"], output_file = "{output}" }},
  pipeline = [{{
    id = "n1", name = "N", input_source = "original", transformations = [],
    validations = V.with_indices [
      V.rule "big" "v > 2" "small" {{ mode = "collect", description = "d" }},
      V.rule "note" "v > 2" "small" {{ mode = "warn", description = "d" }},
    ],
  }}],
}}"#,
            input = csv.utf8_or_abort("convert test path to UTF-8"),
            output = out_csv.utf8_or_abort("convert test path to UTF-8"),
        ),
        "write pipeline with row rules",
    );
    let report_rows = |extra: &[&str], report_name: &str| {
        let report = dir.path().join(report_name);
        // Start each run without an output file, so neither run needs `--overwrite`.
        if out_csv.exists() {
            must_ok(std::fs::remove_file(&out_csv), "remove previous output");
        }
        let output = cli()
            .args([
                "-p",
                ncl.utf8_or_abort("convert test path to UTF-8"),
                "--validation-csv",
                report.utf8_or_abort("convert test path to UTF-8"),
            ])
            .args(extra)
            .output_or_abort("run pipeline with row rules");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        read_text(&report, "read validation CSV")
    };

    let in_memory = report_rows(&[], "memory.csv");
    let streamed = report_rows(
        &["--enable-streaming", "--streaming-chunk-size", "2"],
        "streamed.csv",
    );

    assert_eq!(streamed, in_memory);
    assert!(
        in_memory.contains("n1,N,v,5,5,1,v > 2,small") && in_memory.contains(",,v,5,5,,,small"),
        "{in_memory}"
    );
}

#[test]
fn streamed_validation_counts_rows_after_an_upstream_filter() {
    // `docs/validations.md`: for a node that follows another node, `row` counts that node's input
    // rows, and a streamed run numbers rows from the start of the node's whole input. The existing
    // offset test validates the original input only; a filtered node is numbered differently.
    let dir = temp_dir();
    let rows: Vec<String> = (0..100).map(|id| id.to_string()).collect();
    create_csv(dir.path(), "in.csv", &format!("id\n{}\n", rows.join("\n")));
    write_text(
        &dir.path().join("chain.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [
                { "id": "n0", "name": "F", "input_source": "original",
                  "transformations": [{
                      "type": "Filter", "column": "", "description": "", "enabled": true,
                      "params": {}, "where_clause": "id % 3 = 0", "order": 0,
                  }] },
                { "id": "n1", "name": "V", "input_source": { "Node": "n0" },
                  "transformations": [],
                  "validations": [{
                      "name": "r0", "column": "id", "expression": "id < 90",
                      "error_message": "big", "severity": "warning",
                      "enabled": true, "order": 0, "mode": "warn", "where_clause": null,
                  }] },
            ],
        })
        .to_string(),
        "write a filtered pipeline with a rule",
    );

    let report_rows = |report_name: &str, extra: &[&str]| {
        let report = dir.path().join(report_name);
        std::fs::remove_file(dir.path().join("out.csv")).ok();
        let output = cli()
            .current_dir(dir.path())
            .env_remove("RUST_LOG")
            .args(["-p", "chain.json", "--validation-csv", report_name])
            .args(extra)
            .output_or_abort("run the filtered rule pipeline");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(output.status.success(), "{extra:?}: {log}");
        read_text(&report, "read the filtered rule report")
    };

    let in_memory = report_rows("memory.csv", &[]);
    let streamed = report_rows(
        "streamed.csv",
        &["--enable-streaming", "--streaming-chunk-size", "7"],
    );

    assert_eq!(
        streamed, in_memory,
        "streamed rows must match in-memory rows"
    );
    for row in [31_u32, 32, 33] {
        assert!(
            in_memory.contains(&format!(",,id,{row},{row},,,big")),
            "row {row} of the filtered input must be reported: {in_memory}"
        );
    }
}

#[test]
fn json_pipelines_warn_about_parameters_their_transformations_ignore() {
    // Authored Nickel refuses an unknown parameter when it loads, but a JSON pipeline ran a
    // Deduplicate whose `colums` typo was dropped, so it deduplicated on every column.
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "id,a\n1,x\n2,x\n");
    let out_csv = dir.path().join("out.csv");
    let pipeline = dir.path().join("dedup.json");
    write_text(
        &pipeline,
        &serde_json::json!({
            "version": "0.1.0",
            "io": {
                "input_files": [csv.utf8_or_abort("convert test path to UTF-8")],
                "output_file": out_csv.utf8_or_abort("convert test path to UTF-8"),
            },
            "pipeline": [{
                "id": "n1", "name": "N", "input_source": "original",
                "transformations": [{
                    "type": "Deduplicate", "column": "*", "description": "", "enabled": true,
                    "params": { "colums": "a" }, "order": 0,
                }],
            }],
        })
        .to_string(),
        "write JSON pipeline with a misspelled parameter",
    );
    let pipeline = pipeline.utf8_or_abort("convert test path to UTF-8");

    let run = cli()
        .env_remove("RUST_LOG")
        .args(["-p", pipeline])
        .output_or_abort("run JSON pipeline with a misspelled parameter");
    let runner = std::process::Command::new(env!("CARGO_BIN_EXE_seaglass-run"))
        .current_dir(project_root())
        .args(["--pipeline", pipeline, "--overwrite"])
        .output_or_abort("run JSON pipeline with seaglass-run");

    for (output, name) in [(&run, "seaglass-cli"), (&runner, "seaglass-run")] {
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(output.status.success(), "{name}: {log}");
        assert!(
            log.contains(
                "this run does not check them: [n1] Deduplicate.colums: unknown parameter 'colums'"
            ),
            "{name}: {log}"
        );
    }
}

#[test]
fn the_runner_allows_streaming_overwrite_for_a_new_output() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "name,amount\nada,10\ngrace,20\n");
    write_text(
        &dir.path().join("stream.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "a", "name": "A", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a runner streaming pipeline",
    );
    let run = |extra: &[&str]| {
        let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_seaglass-run"));
        command
            .current_dir(dir.path())
            .env_remove("RUST_LOG")
            .args(["--pipeline", "stream.json", "--enable-streaming"]);
        command.args(extra);
        command.output_or_abort("run the headless runner with streaming overwrite")
    };

    let created = run(&["--overwrite"]);
    assert!(
        created.status.success(),
        "{}",
        String::from_utf8_lossy(&created.stderr)
    );
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the streamed output"),
        "name,amount\nada,10\ngrace,20\n"
    );

    write_text(
        &dir.path().join("out.csv"),
        "preserved\n",
        "seed the runner destination",
    );
    let refused = run(&["--overwrite"]);
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert_eq!(refused.status.code(), Some(4), "{stderr}");
    assert!(
        stderr.contains("streaming overwrite is unsupported"),
        "{stderr}"
    );
    assert_eq!(
        read_text(
            &dir.path().join("out.csv"),
            "read the preserved runner output"
        ),
        "preserved\n"
    );

    std::fs::remove_file(dir.path().join("out.csv")).expect("remove runner output");
    std::fs::create_dir(dir.path().join("out.csv")).expect("create runner output directory");
    let directory = run(&["--overwrite"]);
    let stderr = String::from_utf8_lossy(&directory.stderr);
    assert_eq!(directory.status.code(), Some(4), "{stderr}");
    assert!(
        stderr.contains("Output path rejected by policy: output path is a directory"),
        "{stderr}"
    );
    assert!(
        stderr.contains("choose a file path for the output"),
        "the preflight must keep the directory hint: {stderr}"
    );

    std::fs::remove_dir(dir.path().join("out.csv")).expect("remove runner output directory");
    write_text(
        &dir.path().join("notdir"),
        "file, not a directory\n",
        "create runner parent file",
    );
    let parent_file = run(&["--overwrite", "-o", "notdir/out.csv"]);
    let stderr = String::from_utf8_lossy(&parent_file.stderr);
    assert_eq!(parent_file.status.code(), Some(4), "{stderr}");
    assert!(
        stderr.contains("Output parent is not a directory: 'notdir/out.csv'"),
        "{stderr}"
    );

    write_text(
        &dir.path().join("stream.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "notdir/out.csv" },
            "pipeline": [{ "id": "a", "name": "A", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "point the declared runner output under a file",
    );
    let declared_parent_file = run(&["--overwrite"]);
    let stderr = String::from_utf8_lossy(&declared_parent_file.stderr);
    assert_eq!(declared_parent_file.status.code(), Some(4), "{stderr}");
    assert!(
        stderr.contains("Output parent is not a directory: 'notdir/out.csv'"),
        "{stderr}"
    );
    assert!(
        stderr.contains("choose a path under a directory"),
        "the declared parent must keep the parent-file hint: {stderr}"
    );
}

#[test]
fn regex_extract_empty_pattern_fails_validation() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "s\nabc\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [{ "type": "RegexExtract", "column": "s",
                               "description": "", "enabled": true,
                               "params": { "pattern": "", "group": "0" },
                               "order": 0 }] }],
        })
        .to_string(),
        "write an empty-regex pipeline",
    );

    let validated = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["validate", "-p", "p.json"])
        .output_or_abort("validate an empty regex pattern");
    let stderr = String::from_utf8_lossy(&validated.stderr);
    assert_eq!(validated.status.code(), Some(3), "{stderr}");
    assert!(
        stderr.contains("RegexExtract parameter 'pattern'"),
        "{stderr}"
    );
    assert!(stderr.contains("must not be empty"), "{stderr}");
}

#[test]
fn regex_replace_and_validate_compile_their_patterns() {
    for (kind, extra) in [
        ("RegexReplace", serde_json::json!({ "replacement": "x" })),
        ("RegexValidate", serde_json::json!({})),
    ] {
        let dir = temp_dir();
        create_csv(dir.path(), "in.csv", "s\nabc\n");
        let mut params = serde_json::json!({ "pattern": "[" });
        if let (Some(params), Some(extra)) = (params.as_object_mut(), extra.as_object()) {
            params.extend(extra.clone());
        }
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                               "transformations": [{ "type": kind, "column": "s",
                                   "description": "", "enabled": true,
                                   "params": params,
                                   "order": 0 }] }],
            })
            .to_string(),
            "write an invalid-regex pipeline",
        );

        let validated = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["validate", "-p", "p.json"])
            .output_or_abort("validate an invalid regex pattern");
        let stderr = String::from_utf8_lossy(&validated.stderr);
        assert_eq!(validated.status.code(), Some(3), "{kind}: {stderr}");
        assert!(
            stderr.contains(&format!("{kind} parameter 'pattern'")),
            "{kind}: {stderr}"
        );
    }
}

#[test]
fn regex_extract_invalid_pattern_fails_validation() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "s\nabc\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [{ "type": "RegexExtract", "column": "s",
                               "description": "", "enabled": true,
                               "params": { "pattern": "[", "group": "0" },
                               "order": 0 }] }],
        })
        .to_string(),
        "write an invalid regex pipeline",
    );

    let validated = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["validate", "-p", "p.json"])
        .output_or_abort("validate an invalid regex pattern");
    let stderr = String::from_utf8_lossy(&validated.stderr);
    assert_eq!(validated.status.code(), Some(3), "{stderr}");
    assert!(
        stderr.contains("RegexExtract parameter 'pattern'"),
        "{stderr}"
    );
}

#[test]
fn the_runner_allows_an_export_to_create_its_primary_output() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "a\n1\n");
    let write_pipeline = |output_file: &str| {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": output_file },
                "pipeline": [{
                    "id": "n0", "name": "N", "input_source": "original",
                    "transformations": [{
                        "type": "Export", "column": "*", "description": "", "enabled": true,
                        "params": {
                            "output_path": "side.csv",
                            "format": "csv",
                            "csv_delimiter": "comma",
                        },
                        "order": 0,
                    }],
                }],
            })
            .to_string(),
            "write an export-over-output pipeline",
        );
    };
    let runner = || {
        let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_seaglass-run"));
        command.current_dir(dir.path());
        command
    };

    write_pipeline("o.csv");
    let output = runner()
        .args(["--pipeline", "p.json", "--output", "side.csv"])
        .output_or_abort("run an export over the --output override");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        read_text(&dir.path().join("side.csv"), "read the exported output"),
        "a\n1\n"
    );
    std::fs::remove_file(dir.path().join("side.csv")).expect("remove exported output");

    write_pipeline("side.csv");
    let output = runner()
        .args(["--pipeline", "p.json"])
        .output_or_abort("run an export over the declared output");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        read_text(&dir.path().join("side.csv"), "read the declared output"),
        "a\n1\n"
    );
}

#[test]
fn export_must_not_replace_a_validation_report() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "a\n1\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{
                "id": "n0", "name": "N", "input_source": "original",
                "transformations": [{
                    "type": "Export", "column": "*", "description": "", "enabled": true,
                    "params": {
                        "output_path": "report.csv",
                        "format": "csv",
                        "csv_delimiter": "comma",
                        "overwrite": "true",
                    },
                    "order": 0,
                }],
            }],
        })
        .to_string(),
        "write an export over the validation report",
    );

    let output = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args([
            "-p",
            "p.json",
            "--overwrite",
            "--validation-report",
            "report.csv",
        ])
        .output_or_abort("run an export over the validation report");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stderr}");
    assert!(
        stderr.contains("writes to --validation-report path 'report.csv'"),
        "{stderr}"
    );
    assert!(
        !dir.path().join("report.csv").exists(),
        "no artifact may be written"
    );
}

#[test]
fn export_must_not_replace_the_log_file() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "a\n1\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{
                "id": "n0", "name": "N", "input_source": "original",
                "transformations": [{
                    "type": "Export", "column": "*", "description": "", "enabled": true,
                    "params": {
                        "output_path": "run.log",
                        "format": "csv",
                        "csv_delimiter": "comma",
                        "overwrite": "true",
                    },
                    "order": 0,
                }],
            }],
        })
        .to_string(),
        "write an export over the log file",
    );

    let output = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["-p", "p.json", "--overwrite", "--log-file", "run.log"])
        .output_or_abort("run an export over the log file");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stderr}");
    assert!(
        stderr.contains("writes to --log-file path 'run.log'"),
        "{stderr}"
    );
    assert!(
        !dir.path().join("run.log").exists(),
        "the rejected log file must be restored"
    );

    write_text(
        &dir.path().join("run.log"),
        "KEEP\n",
        "seed the existing log",
    );
    let output = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["-p", "p.json", "--overwrite", "--log-file", "run.log"])
        .output_or_abort("run an export over an existing log file");
    assert_eq!(output.status.code(), Some(3));
    assert_eq!(
        read_text(&dir.path().join("run.log"), "read the restored log"),
        "KEEP\n"
    );
}

#[test]
fn export_must_not_replace_save_sg_or_audit_receipts() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "a\n1\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{
                "id": "n0", "name": "N", "input_source": "original",
                "transformations": [{
                    "type": "Export", "column": "*", "description": "", "enabled": true,
                    "params": {
                        "output_path": "side.csv",
                        "format": "csv",
                        "csv_delimiter": "comma",
                        "overwrite": "true",
                    },
                    "order": 0,
                }],
            }],
        })
        .to_string(),
        "write an export over save-sg and receipts",
    );

    for args in [
        vec!["-p", "p.json", "--overwrite", "--save-sg", "side.csv"],
        vec![
            "-p",
            "p.json",
            "--overwrite",
            "--audit-receipt",
            "side.csv",
            "--execution-timestamp",
            "2026-01-01T00:00:00Z",
        ],
    ] {
        let output = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(&args)
            .output_or_abort("run an export over another artifact");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(3), "{args:?}: {stderr}");
        assert!(
            stderr.contains("writes to --") && stderr.contains("path 'side.csv'"),
            "{args:?}: {stderr}"
        );
        assert!(!dir.path().join("side.csv").exists(), "{args:?}");
    }
}

#[test]
fn export_must_not_replace_the_pipeline_definition() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "a\n1\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{
                "id": "n0", "name": "N", "input_source": "original",
                "transformations": [{
                    "type": "Export", "column": "*", "description": "", "enabled": true,
                    "params": {
                        "output_path": "p.json",
                        "format": "csv",
                        "csv_delimiter": "comma",
                        "overwrite": "true",
                    },
                    "order": 0,
                }],
            }],
        })
        .to_string(),
        "write an export over the pipeline definition",
    );
    let original = must_ok(
        std::fs::read_to_string(dir.path().join("p.json")),
        "read the pipeline definition",
    );

    let validated = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["validate", "-p", "p.json"])
        .output_or_abort("validate an export over the pipeline definition");
    let stderr = String::from_utf8_lossy(&validated.stderr);
    assert_eq!(validated.status.code(), Some(3), "{stderr}");
    assert!(
        stderr.contains("writes to the pipeline definition 'p.json'"),
        "{stderr}"
    );

    let ran = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["-p", "p.json", "--overwrite"])
        .output_or_abort("run an export over the pipeline definition");
    let stderr = String::from_utf8_lossy(&ran.stderr);
    assert_eq!(ran.status.code(), Some(3), "{stderr}");

    let headless = std::process::Command::new(env!("CARGO_BIN_EXE_seaglass-run"))
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["--pipeline", "p.json", "--overwrite"])
        .output_or_abort("run the headless runner over its own definition");
    assert_eq!(headless.status.code(), Some(3));
    assert_eq!(
        must_ok(
            std::fs::read_to_string(dir.path().join("p.json")),
            "re-read the pipeline definition",
        ),
        original
    );
}

#[test]
fn the_runner_refuses_an_export_over_its_report() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "a\n1\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{
                "id": "n0", "name": "N", "input_source": "original",
                "transformations": [{
                    "type": "Export", "column": "*", "description": "", "enabled": true,
                    "params": {
                        "output_path": "report.json",
                        "format": "csv",
                        "csv_delimiter": "comma",
                        "overwrite": "true",
                    },
                    "order": 0,
                }],
            }],
        })
        .to_string(),
        "write a runner export over its report",
    );
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_seaglass-run"))
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args([
            "--pipeline",
            "p.json",
            "--report-json",
            "report.json",
            "--overwrite",
        ])
        .output_or_abort("run the headless runner over its report");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stderr}");
    assert!(
        stderr.contains("writes to --report-json path 'report.json'"),
        "{stderr}"
    );
    assert!(!dir.path().join("report.json").exists());
}

#[test]
fn blank_csv_lines_are_reported() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "a,b\n1,2\n\n3,4\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a blank-line CSV pipeline",
    );
    for mut command in [
        cli(),
        std::process::Command::new(env!("CARGO_BIN_EXE_seaglass-run")),
    ] {
        let output = command
            .current_dir(dir.path())
            .env_remove("RUST_LOG")
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run a pipeline with a blank CSV line");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(output.status.success(), "{log}");
        assert!(log.contains("has a blank line"), "{log}");
    }

    let validated = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["validate", "-p", "p.json"])
        .output_or_abort("validate a pipeline with a blank CSV line");
    let stderr = String::from_utf8_lossy(&validated.stderr);
    assert!(validated.status.success(), "{stderr}");
    assert!(
        stderr.contains("has a blank line"),
        "validate must surface the blank-record warning: {stderr}"
    );

    std::fs::remove_file(dir.path().join("out.csv")).expect("remove output before streaming");
    let streamed = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["-p", "p.json", "--enable-streaming", "--overwrite"])
        .output_or_abort("stream a pipeline with a blank CSV line");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&streamed.stdout),
        String::from_utf8_lossy(&streamed.stderr)
    );
    assert!(streamed.status.success(), "{log}");
    assert!(log.contains("has a blank line"), "{log}");
}

#[test]
fn the_runner_refuses_an_export_over_its_receipt() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "a\n1\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{
                "id": "n0", "name": "N", "input_source": "original",
                "transformations": [{
                    "type": "Export", "column": "*", "description": "", "enabled": true,
                    "params": {
                        "output_path": "receipt.json",
                        "format": "csv",
                        "csv_delimiter": "comma",
                        "overwrite": "true",
                    },
                    "order": 0,
                }],
            }],
        })
        .to_string(),
        "write a runner export over its receipt",
    );
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_seaglass-run"))
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args([
            "--pipeline",
            "p.json",
            "--audit-receipt",
            "receipt.json",
            "--execution-timestamp",
            "2026-01-01T00:00:00Z",
            "--overwrite",
        ])
        .output_or_abort("run the headless runner over its receipt");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stderr}");
    assert!(
        stderr.contains("writes to --audit-receipt path 'receipt.json'"),
        "{stderr}"
    );
    assert!(!dir.path().join("receipt.json").exists());
}

#[test]
fn the_runner_prints_csv_header_warnings() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id,id\n1,2\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "o.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a runner duplicate-header pipeline",
    );
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_seaglass-run"))
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["--pipeline", "p.json", "--overwrite"])
        .output_or_abort("run the headless runner with duplicate CSV headers");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    assert!(
        stderr.contains("repeats the column name 'id'"),
        "the runner must surface the loader warning: {stderr}"
    );

    create_csv(dir.path(), "in.csv", "id\n");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_seaglass-run"))
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["--pipeline", "p.json", "--overwrite"])
        .output_or_abort("run the headless runner with a header-only CSV");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    assert!(
        stderr.contains("has no data rows"),
        "the runner must surface the header-only warning: {stderr}"
    );
}

#[test]
fn the_runner_prints_the_shared_error_hints() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "a\n1\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "o.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a runner hint pipeline",
    );
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_seaglass-run"))
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["--pipeline", "p.json", "--output", "missing/out.csv"])
        .output_or_abort("run the headless runner with a missing output parent");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(4), "{stderr}");
    assert!(
        stderr.contains("create the output file's parent directory first"),
        "{stderr}"
    );
}

#[test]
fn the_runner_points_cli_only_flags_at_seaglass_cli() {
    // The runner's help lists these as compatibility-only, but clap answered with the bare
    // `unexpected argument '--dry-run' found`, which names no alternative.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id\n1\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N0", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write the runner pipeline",
    );
    let runner = || {
        let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_seaglass-run"));
        command
            .current_dir(dir.path())
            .arg("--pipeline")
            .arg("p.json")
            .arg("--overwrite");
        command
    };

    for (flag, value) in [
        ("--dry-run", None),
        ("--validate-contracts", None),
        ("--memory-budget-mb", Some("512")),
        ("--streaming-chunk-size", Some("10")),
    ] {
        let mut command = runner();
        command.arg(flag);
        if let Some(value) = value {
            command.arg(value);
        }
        let output = command.output_or_abort("run a cli-only flag");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(output.status.code(), Some(3), "{flag}: {log}");
        assert!(
            log.contains(&format!("{flag} is only supported by seaglass-cli")),
            "{flag}: {log}"
        );
    }

    let output = runner().output_or_abort("run the supported surface");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn the_runner_answers_for_cli_only_artifacts() {
    // clap answered `unexpected argument '--save-sg' found` for flags whose only home is
    // seaglass-cli, naming no alternative.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id\n1\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N0", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write the runner pipeline",
    );

    for (flag, value, expected) in [
        ("--save-sg", "x.sg", "save the pipeline there"),
        ("--log-file", "x.log", "prints failures to stderr"),
        (
            "--validation-report",
            "v.txt",
            "reports validation totals in --report-json",
        ),
        (
            "--validation-csv",
            "v.csv",
            "reports validation totals in --report-json",
        ),
        (
            "--rules",
            "r.json",
            "author the validation rules on the pipeline's nodes instead",
        ),
        ("--mapping", "m.json", "it has no mapping runtime"),
    ] {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_seaglass-run"))
            .current_dir(dir.path())
            .args(["--pipeline", "p.json", "--overwrite", flag, value])
            .output_or_abort("run a CLI-only artifact flag");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(output.status.code(), Some(3), "{flag}: {log}");
        assert!(log.contains(expected), "{flag}: {log}");
    }
}

#[test]
fn the_runner_prints_the_validation_prefix_once() {
    // The runtime reason already starts with `Pipeline validation failed:`, and the runner's
    // error variant added another one for an input that is not a regular file.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id\n1\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N0", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write the runner pipeline",
    );
    let runner = std::process::Command::new(env!("CARGO_BIN_EXE_seaglass-run"))
        .current_dir(dir.path())
        .args(["--pipeline", "p.json", "--input", "."])
        .output_or_abort("run with a directory input");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&runner.stdout),
        String::from_utf8_lossy(&runner.stderr)
    );
    assert_eq!(runner.status.code(), Some(3), "{log}");
    assert_eq!(
        log.matches("Pipeline validation failed: ").count(),
        1,
        "{log}"
    );
    assert!(log.contains("Input path is not a regular file: ."), "{log}");
}

#[test]
fn explicit_streaming_refuses_an_export_instead_of_publishing_a_partial_file() {
    // Every chunk exported its own rows to the same path, so chunk 2 refused the file chunk 1
    // had just written: exit 4 with "pass overwrite=true", a partial export left behind, and
    // no primary output.
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "id,s\n1,a\n2,b\n3,c\n");
    let out_csv = dir.path().join("out.csv");
    let export_csv = dir.path().join("export.csv");
    let pipeline = dir.path().join("export.json");
    write_text(
        &pipeline,
        &serde_json::json!({
            "version": "0.1.0",
            "io": {
                "input_files": [csv.utf8_or_abort("convert test path to UTF-8")],
                "output_file": out_csv.utf8_or_abort("convert test path to UTF-8"),
            },
            "pipeline": [{
                "id": "n1", "name": "N", "input_source": "original",
                "transformations": [
                    {
                        "type": "UpperCase", "column": "s", "description": "", "enabled": true,
                        "params": {}, "order": 0,
                    },
                    {
                        "type": "Export", "column": "*", "description": "", "enabled": true,
                        "params": {
                            "output_path": export_csv.utf8_or_abort("convert test path to UTF-8"),
                            "format": "csv",
                            "csv_delimiter": ",",
                        },
                        "order": 1,
                    },
                ],
            }],
        })
        .to_string(),
        "write an exporting JSON pipeline",
    );

    let run = cli()
        .env_remove("RUST_LOG")
        .args([
            "-p",
            pipeline.utf8_or_abort("convert test path to UTF-8"),
            "--enable-streaming",
            "--streaming-chunk-size",
            "1",
        ])
        .output_or_abort("run an exporting pipeline with explicit streaming");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );

    assert_eq!(run.status.code(), Some(4), "{log}");
    assert!(
        log.contains("Transformation 'Export' is not compatible with streaming mode"),
        "{log}"
    );
    assert!(log.contains("run without --enable-streaming"), "{log}");
    assert!(!export_csv.exists(), "no partial export may be published");
    assert!(!out_csv.exists(), "no primary output may be published");
}

#[test]
fn a_saved_pipeline_records_the_input_and_output_overrides() {
    // The `--save-sg` help promises that `--input`/`--output` overrides are recorded in the
    // document, so a run of the artifact without overrides must use them.
    let dir = temp_dir();
    create_csv(dir.path(), "declared.csv", "name\nada\n");
    create_csv(dir.path(), "override.csv", "name\ngrace\n");
    let pipeline = dir.path().join("overrides.json");
    write_text(
        &pipeline,
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["declared.csv"], "output_file": "declared_out.csv" },
            "pipeline": [{
                "id": "a", "name": "A", "input_source": "original",
                "transformations": [{
                    "type": "UpperCase", "column": "name", "description": "",
                    "enabled": true, "params": {}, "order": 0,
                }],
            }],
        })
        .to_string(),
        "write a pipeline with declared io paths",
    );

    let first = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args([
            "-p",
            "overrides.json",
            "-i",
            "override.csv",
            "-o",
            "override_out.csv",
            "--save-sg",
            "saved.sg",
            "--overwrite",
        ])
        .output_or_abort("run with input and output overrides");
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert_eq!(
        read_text(
            &dir.path().join("override_out.csv"),
            "read the override output"
        ),
        "name\nGRACE\n"
    );

    std::fs::remove_file(dir.path().join("override_out.csv")).ok();
    let replay = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["-p", "saved.sg", "--overwrite"])
        .output_or_abort("run the saved pipeline without overrides");
    assert!(
        replay.status.success(),
        "{}",
        String::from_utf8_lossy(&replay.stderr)
    );
    assert_eq!(
        read_text(
            &dir.path().join("override_out.csv"),
            "read the recorded override output"
        ),
        "name\nGRACE\n",
        "the artifact records the override paths"
    );
    assert!(
        !dir.path().join("declared_out.csv").exists(),
        "the declared output is not used once overrides are recorded"
    );
}

#[test]
fn wide_integer_csv_values_survive_and_profile_exactly() {
    // A column holding both `u64::MAX` and `i64::MIN` reads as i128; going through f64 would
    // publish rounded digits, and the profile's Min/Max promise exact integer digits.
    let dir = temp_dir();
    create_csv(
        dir.path(),
        "in.csv",
        "u\n18446744073709551615\n9223372036854775808\n-9223372036854775808\n",
    );
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a wide-integer pipeline",
    );

    let run = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["-p", "p.json", "--overwrite", "--profile"])
        .output_or_abort("profile wide integers");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(run.status.success(), "{log}");
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the wide-integer output"),
        "u\n18446744073709551615\n9223372036854775808\n-9223372036854775808\n"
    );
    assert!(
        log.contains("u       i128") || log.contains("u      i128") || log.contains("i128"),
        "the column should read as i128: {log}"
    );
    let profile_row = log
        .lines()
        .find(|line| line.trim_start().starts_with("u "))
        .unwrap_or_else(|| panic!("no profile row: {log}"));
    assert!(
        profile_row.contains("-9223372036854775808")
            && profile_row.contains("18446744073709551615"),
        "Min/Max must keep every digit: {profile_row}"
    );
}

#[test]
fn multi_file_inputs_stack_in_declaration_order_for_csv_and_json() {
    // `docs/tabular-file-io-support-matrix.md`: files are read in declaration order and stacked
    // when they share the column names (in any order) and the column types.
    let dir = temp_dir();
    create_csv(dir.path(), "a.csv", "id,g\n1,ada\n");
    create_csv(dir.path(), "b.csv", "g,id\nbob,2\n");
    write_text(
        &dir.path().join("b.ndjson"),
        "{\"id\":3,\"g\":\"cy\"}\n",
        "write the first NDJSON fixture",
    );
    write_text(
        &dir.path().join("c.ndjson"),
        "{\"g\":\"dee\",\"id\":4}\n",
        "write the second NDJSON fixture",
    );
    let pipeline = |files: &[&str], format: &str, output: &str| {
        serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": files, "input_format": format, "output_file": output },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string()
    };
    write_text(
        &dir.path().join("csv.json"),
        &pipeline(&["a.csv", "b.csv"], "csv", "stacked.csv"),
        "write the CSV stacking pipeline",
    );
    write_text(
        &dir.path().join("json.json"),
        &pipeline(&["b.ndjson", "c.ndjson"], "json", "stacked_json.csv"),
        "write the JSON stacking pipeline",
    );

    for (pipeline_file, output) in [
        ("csv.json", "stacked.csv"),
        ("json.json", "stacked_json.csv"),
    ] {
        let run = cli()
            .current_dir(dir.path())
            .env_remove("RUST_LOG")
            .args(["-p", pipeline_file, "--overwrite"])
            .output_or_abort("run a multi-file pipeline");
        assert!(
            run.status.success(),
            "{pipeline_file}: {}",
            String::from_utf8_lossy(&run.stderr)
        );
        assert_eq!(
            read_text(&dir.path().join(output), "read the stacked output"),
            if output == "stacked.csv" {
                "id,g\n1,ada\n2,bob\n"
            } else {
                "id,g\n3,cy\n4,dee\n"
            },
            "{pipeline_file}"
        );
    }
}

#[test]
fn a_header_only_file_beside_populated_data_does_not_warn_about_text_columns() {
    // `docs/tabular-file-io-support-matrix.md`: a header-only file in a multi-file list adopts
    // the populated file's column types, so the "columns read as text" warning applies only to
    // a lone header-only CSV (or a list of only header-only files).
    let dir = temp_dir();
    create_csv(dir.path(), "empty.csv", "id,g\n");
    create_csv(dir.path(), "full.csv", "id,g\n1,ada\n");
    let pipeline = |files: &[&str]| {
        serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": files, "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string()
    };
    write_text(
        &dir.path().join("mixed.json"),
        &pipeline(&["empty.csv", "full.csv"]),
        "write a mixed header-only pipeline",
    );
    write_text(
        &dir.path().join("lone.json"),
        &pipeline(&["empty.csv"]),
        "write a lone header-only pipeline",
    );

    let mixed = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["-p", "mixed.json", "--overwrite"])
        .output_or_abort("run a mixed header-only pipeline");
    let mixed_log = format!(
        "{}{}",
        String::from_utf8_lossy(&mixed.stdout),
        String::from_utf8_lossy(&mixed.stderr)
    );
    assert_eq!(mixed.status.code(), Some(0), "{mixed_log}");
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the mixed output"),
        "id,g\n1,ada\n",
        "the empty file adds no rows and does not change the types"
    );
    assert!(
        !mixed_log.contains("has no data rows"),
        "a header-only file beside populated data must not warn about text columns: {mixed_log}"
    );

    std::fs::remove_file(dir.path().join("out.csv")).ok();
    let lone = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["-p", "lone.json", "--overwrite"])
        .output_or_abort("run a lone header-only pipeline");
    let lone_log = format!(
        "{}{}",
        String::from_utf8_lossy(&lone.stdout),
        String::from_utf8_lossy(&lone.stderr)
    );
    assert_eq!(lone.status.code(), Some(0), "{lone_log}");
    assert!(
        lone_log.contains("CSV input 'empty.csv' has no data rows"),
        "a lone header-only CSV still warns: {lone_log}"
    );
}

#[test]
fn a_streamed_header_only_csv_keeps_the_text_columns_warning() {
    // Source-bounded streaming reads the header-only file through its own source; the text-type
    // warning must survive there too, because a numeric step fails with the same dtype error.
    let dir = temp_dir();
    create_csv(dir.path(), "empty.csv", "id,g\n");
    write_text(
        &dir.path().join("lone.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["empty.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a lone header-only pipeline",
    );

    let run = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["-p", "lone.json", "--enable-streaming"])
        .output_or_abort("stream a header-only pipeline");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(run.status.code(), Some(0), "{log}");
    assert_eq!(
        read_text(
            &dir.path().join("out.csv"),
            "read the streamed empty output"
        ),
        "id,g\n"
    );
    assert!(
        log.contains("CSV input 'empty.csv' has no data rows"),
        "a streamed header-only CSV still warns: {log}"
    );
}

#[test]
fn a_sink_guardrail_failure_skips_the_validation_files_with_a_warning() {
    // `docs/validations.md`: validations run before the primary sink; a sink guardrail that fails
    // afterwards carries no report, so even warn findings are neither summarized nor written.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id\n1\n2\n3\n");
    write_text(
        &dir.path().join("warn.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{
                "id": "n0", "name": "N", "input_source": "original",
                "transformations": [],
                "validations": [{
                    "name": "r0", "column": "id", "expression": "id > 5",
                    "error_message": "too small", "severity": "warning",
                    "enabled": true, "order": 0, "mode": "warn", "where_clause": null,
                }],
            }],
        })
        .to_string(),
        "write a warn-rule pipeline",
    );

    let run = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args([
            "-p",
            "warn.json",
            "--overwrite",
            "--max-output-rows",
            "2",
            "--validation-csv",
            "findings.csv",
            "--validation-report",
            "report.txt",
        ])
        .output_or_abort("run past the row limit");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );

    assert_eq!(run.status.code(), Some(4), "{log}");
    assert!(log.contains("Output row limit exceeded"), "{log}");
    assert!(
        !log.contains("Validation reported"),
        "no summary on a sink failure: {log}"
    );
    assert!(
        log.contains(
            "--validation-csv 'findings.csv' was not written because pipeline execution failed"
        ),
        "{log}"
    );
    assert!(
        log.contains(
            "--validation-report 'report.txt' was not written because pipeline execution failed"
        ),
        "{log}"
    );
    for path in ["out.csv", "findings.csv", "report.txt"] {
        assert!(
            !dir.path().join(path).exists(),
            "{path} must not be published"
        );
    }
}

#[test]
fn an_escaped_csv_header_collision_names_both_headers() {
    // The policy applies to headers too, and two headers that differ only by a formula-leading
    // apostrophe collapse into one. The error used to name only the column index, which is hard
    // to map in a wide CSV.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "=a,'=a\n1,2\n");
    write_text(
        &dir.path().join("collision.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a pipeline whose headers collide after escaping",
    );

    let run = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["-p", "collision.json", "--overwrite"])
        .output_or_abort("run a pipeline with colliding headers");

    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(run.status.code(), Some(4), "{log}");
    assert!(
        log.contains("escaped header collision at column index 1"),
        "{log}"
    );
    assert!(log.contains("'=a' and ''=a'"), "{log}");
    assert!(!dir.path().join("out.csv").exists(), "nothing is published");
}

#[test]
fn saved_pipeline_bytes_are_deterministic() {
    // `docs/cli-output-publication.md`: the bytes are deterministic for the same pipeline. The
    // `.sg` writer uses Automerge, whose actor IDs and timestamps could make two saves differ.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id,g\n1,ada\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a pipeline to save twice",
    );

    let save = |name: &str, extra: &[&str]| {
        let mut args = vec!["-p", "p.json", "--overwrite", "--save-sg", name];
        args.extend_from_slice(extra);
        let out = cli()
            .current_dir(dir.path())
            .env_remove("RUST_LOG")
            .args(&args)
            .output_or_abort("save the pipeline");
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        std::fs::read(dir.path().join(name)).expect("the saved pipeline must exist")
    };

    assert_eq!(save("first.sg", &[]), save("second.sg", &[]));
    let overrides = ["-i", "in.csv", "-o", "overridden.csv"];
    assert_eq!(
        save("third.sg", &overrides),
        save("fourth.sg", &overrides),
        "recorded overrides must not make the bytes vary"
    );
}

#[test]
fn a_saved_single_input_override_replaces_a_multi_file_list() {
    // `docs/tabular-file-io-support-matrix.md`: `--input` replaces the whole `input_files` list,
    // not its first entry. A saved artifact must record that replacement, or a replay stacks the
    // remaining declared files again.
    let dir = temp_dir();
    create_csv(dir.path(), "a.csv", "id,g\n1,ada\n");
    create_csv(dir.path(), "b.csv", "id,g\n2,bob\n");
    create_csv(dir.path(), "c.csv", "id,g\n3,cy\n");
    write_text(
        &dir.path().join("multi.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["a.csv", "b.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a multi-file pipeline",
    );

    let save = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args([
            "-p",
            "multi.json",
            "-i",
            "c.csv",
            "-o",
            "out.csv",
            "--save-sg",
            "saved.sg",
        ])
        .output_or_abort("save a single-input override");
    assert!(
        save.status.success(),
        "{}",
        String::from_utf8_lossy(&save.stderr)
    );
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the override output"),
        "id,g\n3,cy\n"
    );

    let converted = cli()
        .current_dir(dir.path())
        .args(["convert", "saved.sg", "back.json"])
        .output_or_abort("convert the saved override");
    assert!(
        converted.status.success(),
        "{}",
        String::from_utf8_lossy(&converted.stderr)
    );
    let document: serde_json::Value = serde_json::from_str(&read_text(
        &dir.path().join("back.json"),
        "read the saved override",
    ))
    .expect("the saved pipeline is JSON");
    assert_eq!(document["io"]["input_files"], serde_json::json!(["c.csv"]));
    assert_eq!(document["io"]["output_file"], "out.csv");

    std::fs::remove_file(dir.path().join("out.csv")).ok();
    let replay = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["-p", "saved.sg", "--overwrite"])
        .output_or_abort("replay the saved override");
    assert!(
        replay.status.success(),
        "{}",
        String::from_utf8_lossy(&replay.stderr)
    );
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the replay output"),
        "id,g\n3,cy\n"
    );
}

#[test]
fn a_failed_run_still_saves_a_loadable_pipeline() {
    // `--save-sg` is documented to write after a failed run; the artifact must load, validate,
    // and reproduce the failure instead of being a half-written document.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "name,amount\nada,10\n");
    let out_csv = dir.path().join("out.csv");
    let pipeline = dir.path().join("failing.json");
    let saved = dir.path().join("saved.sg");
    write_text(
        &pipeline,
        &serde_json::json!({
            "version": "0.1.0",
            // Portable relative io paths: the artifact is re-planned from the same directory.
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{
                "id": "a", "name": "A", "input_source": "original",
                "transformations": [{
                    "type": "UpperCase", "column": "amount", "description": "",
                    "enabled": true, "params": {}, "order": 0,
                }],
            }],
        })
        .to_string(),
        "write a pipeline that fails at execution",
    );

    let run = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args([
            "-p",
            "failing.json",
            "--save-sg",
            // A cwd-relative name: `temp_dir()` is relative to the repository, so an absolute
            // form would resolve inside the temporary working directory.
            "saved.sg",
            "--overwrite",
        ])
        .output_or_abort("run a failing pipeline with --save-sg");
    assert_eq!(
        run.status.code(),
        Some(4),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(
        saved.exists(),
        "the pipeline artifact is written after a failed run"
    );
    assert!(!out_csv.exists(), "a failed run publishes no output");

    let validated = cli()
        .current_dir(dir.path())
        .args(["-p", "saved.sg", "--dry-run"])
        .output_or_abort("validate the saved pipeline");
    assert!(
        validated.status.success(),
        "the saved artifact must load and plan: {}",
        String::from_utf8_lossy(&validated.stderr)
    );

    let rerun = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["-p", "saved.sg", "--overwrite"])
        .output_or_abort("rerun the saved pipeline");
    assert_eq!(
        rerun.status.code(),
        Some(4),
        "the saved pipeline reproduces the failure: {}",
        String::from_utf8_lossy(&rerun.stderr)
    );
}

#[test]
fn a_missing_input_writes_no_saved_pipeline() {
    // `--save-sg` is written after a failed execution, but a run that stops at input admission
    // never ran a loaded pipeline; the destination must stay untouched rather than hold an
    // artifact for a pipeline the operator did not get to run.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "name\nada\n");
    write_text(
        &dir.path().join("missing-input.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["does-not-exist.csv"], "output_file": "out.csv" },
            "pipeline": [{
                "id": "a", "name": "A", "input_source": "original",
                "transformations": [],
            }],
        })
        .to_string(),
        "write a pipeline whose input is missing",
    );

    let run = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["-p", "missing-input.json", "--save-sg", "saved.sg"])
        .output_or_abort("run a pipeline whose input is missing");

    assert_eq!(
        run.status.code(),
        Some(2),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(
        !dir.path().join("saved.sg").exists(),
        "a missing input writes no pipeline artifact"
    );
}

#[test]
fn a_split_pipeline_receipt_records_every_branch_and_the_published_rows() {
    // A `ConditionalSplit` feeds a matched and an unmatched branch; the receipt must list all
    // three nodes as completed and carry the digest of the rows the last branch published.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id,amount\n1,10\n2,-5\n3,20\n");
    let step = |kind: &str, column: &str, params: serde_json::Value| {
        serde_json::json!({
            "type": kind, "column": column, "description": "", "enabled": true,
            "params": params, "order": 0,
        })
    };
    write_text(
        &dir.path().join("split.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [
                {
                    "id": "s", "name": "S", "input_source": "original",
                    "transformations": [step("ConditionalSplit", "*", serde_json::json!({ "condition": "amount > 0" }))],
                },
                {
                    "id": "m", "name": "M", "input_source": { "Node": "s" },
                    "transformations": [step("ComputedColumn", "*", serde_json::json!({ "output_column": "x", "expression": "id * 2" }))],
                },
                {
                    "id": "u", "name": "U", "input_source": { "NodeUnmatched": "s" },
                    "transformations": [step("ComputedColumn", "*", serde_json::json!({ "output_column": "y", "expression": "id * 3" }))],
                },
            ],
        })
        .to_string(),
        "write a split pipeline with two branches",
    );

    let run = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args([
            "-p",
            "split.json",
            "--audit-receipt",
            "receipt.json",
            "--execution-timestamp",
            "2026-01-01T00:00:00Z",
        ])
        .output_or_abort("run a split pipeline with a receipt");
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );

    let receipt: serde_json::Value = must_ok(
        serde_json::from_str(&read_text(
            &dir.path().join("receipt.json"),
            "read the split receipt",
        )),
        "the split receipt should be valid JSON",
    );
    let node_ids: Vec<&str> = receipt["nodes"]
        .as_array()
        .expect("nodes array")
        .iter()
        .map(|node| node["node_id"].as_str().expect("node id"))
        .collect();
    assert_eq!(node_ids, ["s", "m", "u"]);
    for node in receipt["nodes"].as_array().expect("nodes array") {
        assert_eq!(node["execution_state"], "completed", "{node}");
    }
    assert!(
        receipt["output_digest"]["hex"]
            .as_str()
            .is_some_and(|hex| hex.len() == 64),
        "the receipt carries the published output digest: {receipt}"
    );
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the split output"),
        "id,amount,y\n2,-5,6\n"
    );
}

#[test]
fn lazy_eager_and_streaming_publish_the_same_bytes_for_each_transformation() {
    // A backend divergence between the lazy plan, the eager plan, and the chunked streaming path
    // would surface here first: every supported transformation must publish identical bytes.
    let dir = temp_dir();
    create_csv(
        dir.path(),
        "in.csv",
        "id,name,amount,cat,date\n3,Ada,10.5,x,2026-01-03\n1,bob,-2.5,y,2026-01-01\n2,Cyd,20,z,2026-02-01\n2,Cyd,20,z,2026-02-01\n",
    );
    let transformation = |kind: &str, column: &str, params: serde_json::Value| {
        serde_json::json!({
            "type": kind, "column": column, "description": "", "enabled": true,
            "params": params, "order": 0,
        })
    };
    let cases = [
        (
            "upper",
            transformation("UpperCase", "name", serde_json::json!({})),
        ),
        (
            "lower",
            transformation("LowerCase", "name", serde_json::json!({})),
        ),
        (
            "trim",
            transformation("Trim", "name", serde_json::json!({})),
        ),
        (
            "length",
            transformation("Length", "name", serde_json::json!({})),
        ),
        (
            "to_float",
            transformation("ToFloat", "amount", serde_json::json!({})),
        ),
        (
            "round",
            transformation("Round", "amount", serde_json::json!({ "decimals": "0" })),
        ),
        (
            "abs",
            transformation("Abs", "amount", serde_json::json!({})),
        ),
        (
            "fill_null",
            transformation("FillNull", "amount", serde_json::json!({ "value": "0" })),
        ),
        (
            "computed",
            transformation(
                "ComputedColumn",
                "*",
                serde_json::json!({ "output_column": "dbl", "expression": "id * 2" }),
            ),
        ),
        (
            "filter",
            transformation(
                "Filter",
                "*",
                serde_json::json!({ "condition": "amount > 0" }),
            ),
        ),
        (
            "to_date",
            transformation("ToDate", "date", serde_json::json!({})),
        ),
        (
            "split",
            transformation(
                "Split",
                "name",
                serde_json::json!({ "delimiter": "y", "index": "0" }),
            ),
        ),
    ];

    for (label, step) in cases {
        write_text(
            &dir.path().join("battery.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": [{ "id": "a", "name": "A", "input_source": "original", "transformations": [step] }],
            })
            .to_string(),
            "write the parity battery pipeline",
        );
        let mut published = Vec::new();
        for mode in ["lazy", "eager", "streaming"] {
            std::fs::remove_file(dir.path().join("out.csv")).ok();
            let mut command = cli();
            command
                .current_dir(dir.path())
                .env_remove("RUST_LOG")
                .args(["-p", "battery.json"]);
            match mode {
                "eager" => command.arg("--no-lazy"),
                "streaming" => command.args(["--enable-streaming", "--streaming-chunk-size", "2"]),
                _ => &mut command,
            };
            let out = command.output_or_abort("run the parity battery");
            let stderr = String::from_utf8_lossy(&out.stderr);
            assert!(out.status.success(), "{label} in {mode}: {stderr}");
            published.push((
                mode,
                read_text(&dir.path().join("out.csv"), "read the battery output"),
            ));
        }
        assert_eq!(
            published[0].1, published[1].1,
            "{label}: the eager plan must match the lazy plan"
        );
        assert_eq!(
            published[0].1, published[2].1,
            "{label}: streaming must match the lazy plan"
        );
    }
}

#[test]
fn dag_joins_and_splits_match_the_eager_plan() {
    // The parity battery covers single steps and a chain; joins and split branches change the
    // materialization plan, so they need the same lazy/eager comparison.
    let dir = temp_dir();
    create_csv(
        dir.path(),
        "in.csv",
        "id,side,v\n1,l,10\n1,r,20\n2,l,30\n3,r,40\n2,r,50\n",
    );
    let filter = |clause: &str| {
        serde_json::json!([{
            "type": "Filter", "column": "*", "description": "", "enabled": true,
            "params": { "where_clause": clause }, "order": 0,
        }])
    };
    write_text(
        &dir.path().join("join.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [
                { "id": "left", "name": "L", "input_source": "original",
                  "transformations": filter("side = 'l'") },
                { "id": "right", "name": "R", "input_source": "original",
                  "transformations": filter("side = 'r'") },
                { "id": "j", "name": "J", "input_source": "left", "join_source": "right",
                  "transformations": [{
                      "type": "Join", "column": "*", "description": "", "enabled": true,
                      "params": { "left_on": "[\"id\"]", "right_on": "[\"id\"]" }, "order": 0,
                  }] },
            ],
        })
        .to_string(),
        "write a filtered join pipeline",
    );
    write_text(
        &dir.path().join("split.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [
                { "id": "s", "name": "S", "input_source": "original",
                  "transformations": [{
                      "type": "ConditionalSplit", "column": "*", "description": "",
                      "enabled": true, "params": { "condition": "id > 1" }, "order": 0,
                  }] },
                { "id": "matched", "name": "M", "input_source": { "Node": "s" },
                  "transformations": [{
                      "type": "ComputedColumn", "column": "*", "description": "",
                      "enabled": true,
                      "params": { "output_column": "x", "expression": "id * 2" }, "order": 0,
                  }] },
                { "id": "unmatched", "name": "U", "input_source": { "NodeUnmatched": "s" },
                  "transformations": [{
                      "type": "UpperCase", "column": "side", "description": "",
                      "enabled": true, "params": {}, "order": 0,
                  }] },
            ],
        })
        .to_string(),
        "write a split pipeline with two branches",
    );

    for (pipeline_file, expected) in [
        (
            "join.json",
            "id,side,v,side_right,v_right\n1,l,10,r,20\n2,l,30,r,50\n",
        ),
        ("split.json", "id,side,v\n1,L,10\n1,R,20\n"),
    ] {
        let mut published = Vec::new();
        for mode in ["lazy", "eager"] {
            std::fs::remove_file(dir.path().join("out.csv")).ok();
            let mut command = cli();
            command
                .current_dir(dir.path())
                .env_remove("RUST_LOG")
                .args(["-p", pipeline_file]);
            if mode == "eager" {
                command.arg("--no-lazy");
            }
            let out = command.output_or_abort("run a DAG pipeline");
            let log = format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            assert!(out.status.success(), "{pipeline_file} in {mode}: {log}");
            published.push(read_text(
                &dir.path().join("out.csv"),
                "read the DAG output",
            ));
        }
        assert_eq!(published[0], expected, "{pipeline_file}: lazy output");
        assert_eq!(
            published[0], published[1],
            "{pipeline_file}: eager must match lazy"
        );
    }
}

#[test]
fn a_filter_reads_each_predicate_source_and_refuses_conflicts() {
    // `docs/transformations.md`: the predicate comes from exactly one of the top-level
    // `where_clause`, `params.where_clause`, or `params.condition`; conflicting sources fail
    // both `validate` and the run, and a Filter with none fails too.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "n\n1\n2\n3\n");
    let run = |top: Option<&str>, params: serde_json::Value| {
        let mut step = serde_json::json!({
            "type": "Filter", "column": "n", "description": "", "enabled": true,
            "params": params, "order": 0,
        });
        if let Some(top) = top {
            step["where_clause"] = serde_json::json!(top);
        }
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": [{ "id": "a", "name": "A", "input_source": "original",
                               "transformations": [step] }],
            })
            .to_string(),
            "write a Filter pipeline",
        );
        std::fs::remove_file(dir.path().join("out.csv")).ok();
        let out = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run a Filter pipeline");
        let rows = dir
            .path()
            .join("out.csv")
            .exists()
            .then(|| read_text(&dir.path().join("out.csv"), "read the filtered rows"));
        (
            out.status.code(),
            rows,
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    };

    let (code, rows, _) = run(None, serde_json::json!({ "condition": "n > 1" }));
    assert_eq!(code, Some(0));
    assert_eq!(
        rows.as_deref(),
        Some("n\n2\n3\n"),
        "params.condition is a predicate"
    );
    let (code, rows, _) = run(None, serde_json::json!({ "where_clause": "n > 2" }));
    assert_eq!(code, Some(0));
    assert_eq!(
        rows.as_deref(),
        Some("n\n3\n"),
        "params.where_clause is a predicate"
    );
    let (code, rows, stderr) = run(
        Some("n > 1"),
        serde_json::json!({ "where_clause": "n > 2" }),
    );
    assert_eq!(code, Some(3), "{stderr}");
    assert_eq!(rows, None);
    assert!(
        stderr.contains("cannot be combined with params.condition or params.where_clause"),
        "{stderr}"
    );

    let (code, rows, stderr) = run(
        None,
        serde_json::json!({ "condition": "n > 1", "where_clause": "n > 2" }),
    );
    assert_eq!(code, Some(3), "{stderr}");
    assert_eq!(rows, None);
    assert!(
        stderr.contains("where_clause': cannot be combined with 'condition'"),
        "{stderr}"
    );

    let (code, _, stderr) = run(None, serde_json::json!({}));
    assert_eq!(code, Some(3), "{stderr}");
    assert!(
        stderr.contains(
            "has no predicate; set its where_clause, params.where_clause, or params.condition"
        ),
        "{stderr}"
    );
    let validated = cli()
        .current_dir(dir.path())
        .args(["validate", "-p", "p.json"])
        .output_or_abort("validate a Filter with no predicate");
    assert_eq!(validated.status.code(), Some(3));
}

#[test]
fn a_multi_node_chain_publishes_the_same_bytes_in_every_plan() {
    // The parity battery uses one node per case, so it cannot see a difference in how the plans
    // checkpoint between nodes; this chain materializes between three of them.
    let dir = temp_dir();
    // Every step must be streaming-compatible: a whole-table step such as `Deduplicate` is
    // refused with `not compatible with streaming mode`, so it cannot appear in this chain.
    create_csv(dir.path(), "in.csv", "name,n\na,1\nb,1\na,2\nc,3\n");
    write_text(
        &dir.path().join("chain.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [
                {
                    "id": "n1", "name": "N1", "input_source": "original",
                    "transformations": [{
                        "type": "Filter", "column": "n", "description": "", "enabled": true,
                        "params": {}, "where_clause": "n > 1", "order": 0,
                    }],
                },
                {
                    "id": "n2", "name": "N2", "input_source": "n1",
                    "transformations": [{
                        "type": "UpperCase", "column": "name", "description": "",
                        "enabled": true, "params": {}, "order": 0,
                    }],
                },
                {
                    "id": "n3", "name": "N3", "input_source": "n2",
                    "transformations": [{
                        "type": "Trim", "column": "name", "description": "",
                        "enabled": true, "params": {}, "order": 0,
                    }],
                },
            ],
        })
        .to_string(),
        "write a three-node chain",
    );

    let mut published = Vec::new();
    for mode in ["lazy", "eager", "streaming"] {
        std::fs::remove_file(dir.path().join("out.csv")).ok();
        let mut command = cli();
        command
            .current_dir(dir.path())
            .env_remove("RUST_LOG")
            .args(["-p", "chain.json"]);
        match mode {
            "eager" => command.arg("--no-lazy"),
            "streaming" => command.args(["--enable-streaming", "--streaming-chunk-size", "2"]),
            _ => &mut command,
        };
        let out = command.output_or_abort("run the chain");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(out.status.success(), "{mode}: {log}");
        published.push((
            mode,
            read_text(&dir.path().join("out.csv"), "read the chain output"),
        ));
    }

    assert_eq!(published[0].1, "name,n\nA,2\nC,3\n", "{}", published[0].1);
    assert_eq!(published[0].1, published[1].1, "eager must match lazy");
    assert_eq!(published[0].1, published[2].1, "streaming must match lazy");
}

#[test]
fn streaming_refuses_overwrite_and_an_existing_destination() {
    // The streaming sink cannot replace a file, so `--overwrite` is refused before execution and an
    // existing destination stops the run; neither case may mutate the file.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "name,amount\nada,10\ngrace,20\n");
    let pipeline = dir.path().join("stream.json");
    write_text(
        &pipeline,
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "a", "name": "A", "input_source": "original", "transformations": [] }],
        })
        .to_string(),
        "write a streaming pipeline",
    );
    let run = |extra: &[&str]| {
        cli()
            .current_dir(dir.path())
            .env_remove("RUST_LOG")
            .args(["-p", "stream.json", "--enable-streaming"])
            .args(extra)
            .output_or_abort("run a streaming pipeline")
    };

    let created = run(&["--overwrite"]);
    let stderr = String::from_utf8_lossy(&created.stderr);
    assert_eq!(created.status.code(), Some(0), "{stderr}");
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the streamed output"),
        "name,amount\nada,10\ngrace,20\n"
    );

    write_text(
        &dir.path().join("out.csv"),
        "preserved\n",
        "seed an existing destination",
    );
    let refused_existing = run(&["--overwrite"]);
    let stderr = String::from_utf8_lossy(&refused_existing.stderr);
    assert_eq!(refused_existing.status.code(), Some(4), "{stderr}");
    assert!(
        stderr.contains("streaming overwrite is unsupported"),
        "{stderr}"
    );
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the preserved output"),
        "preserved\n"
    );

    let blocked = run(&[]);
    let stderr = String::from_utf8_lossy(&blocked.stderr);
    assert_eq!(blocked.status.code(), Some(4), "{stderr}");
    assert!(
        stderr.contains("a streaming sink cannot replace an existing output"),
        "{stderr}"
    );
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the preserved output"),
        "preserved\n"
    );

    std::fs::remove_file(dir.path().join("out.csv")).expect("remove streamed output");
    std::fs::create_dir(dir.path().join("out.csv")).expect("create output directory");
    let directory = run(&["--overwrite"]);
    let stderr = String::from_utf8_lossy(&directory.stderr);
    assert_eq!(directory.status.code(), Some(4), "{stderr}");
    assert!(
        stderr.contains("Output path rejected by policy: output path is a directory"),
        "{stderr}"
    );
}

#[test]
fn streaming_refuses_the_steps_and_sources_it_cannot_run() {
    // Only `Export` was pinned: a global `Sort`, an `Aggregate`, and an explicit XML selector
    // must each fail closed with a message that names the cause and no published output.
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,amount\nada,10\ngrace,20\n");
    let xml = dir.path().join("in.xml");
    write_text(
        &xml,
        "<dataset><data><row><name>ada</name></row></data></dataset>",
        "write an XML fixture",
    );
    let out_csv = dir.path().join("out.csv");
    let pipeline = dir.path().join("streaming.json");
    let transformation = |kind: &str, params: serde_json::Value| {
        serde_json::json!({
            "type": kind, "column": "*", "description": "", "enabled": true,
            "params": params, "order": 0,
        })
    };
    let cases = [
        (
            "sort",
            transformation("Sort", serde_json::json!({ "columns": "[\"amount\"]" })),
            "Transformation 'Sort' is not compatible with streaming mode",
        ),
        (
            "aggregate",
            transformation(
                "Aggregate",
                serde_json::json!({
                    "group_by": "[\"name\"]",
                    "aggregations": "[{\"column\":\"amount\",\"function\":\"sum\",\"alias\":\"t\"}]",
                }),
            ),
            "Transformation 'Aggregate' is not compatible with streaming mode",
        ),
    ];
    for (label, step, expected) in cases {
        write_text(
            &pipeline,
            &serde_json::json!({
                "version": "0.1.0",
                "io": {
                    "input_files": [csv.utf8_or_abort("convert test path to UTF-8")],
                    "output_file": out_csv.utf8_or_abort("convert test path to UTF-8"),
                },
                "pipeline": [{
                    "id": "a", "name": "A", "input_source": "original",
                    "transformations": [step],
                }],
            })
            .to_string(),
            "write a streaming pipeline with a blocking step",
        );
        let run = cli()
            .env_remove("RUST_LOG")
            .args([
                "-p",
                pipeline.utf8_or_abort("convert test path to UTF-8"),
                "--enable-streaming",
            ])
            .output_or_abort("run a blocking step with streaming");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        );
        assert_eq!(run.status.code(), Some(4), "{label}: {log}");
        assert!(log.contains(expected), "{label}: {log}");
        assert!(!out_csv.exists(), "{label}: no output may be published");
    }

    // Several blocked steps are named together in one message.
    write_text(
        &pipeline,
        &serde_json::json!({
            "version": "0.1.0",
            "io": {
                "input_files": [csv.utf8_or_abort("convert test path to UTF-8")],
                "output_file": out_csv.utf8_or_abort("convert test path to UTF-8"),
            },
            "pipeline": [{
                "id": "a", "name": "A", "input_source": "original",
                "transformations": [
                    transformation("Sort", serde_json::json!({ "columns": "[\"amount\"]" })),
                    transformation("Deduplicate", serde_json::json!({ "columns": "[\"name\"]" })),
                ],
            }],
        })
        .to_string(),
        "write a streaming pipeline with two blocking steps",
    );
    let run = cli()
        .env_remove("RUST_LOG")
        .args([
            "-p",
            pipeline.utf8_or_abort("convert test path to UTF-8"),
            "--enable-streaming",
        ])
        .output_or_abort("run two blocking steps with streaming");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(run.status.code(), Some(4), "{log}");
    assert!(
        log.contains("Transformations [Sort, Deduplicate] are not compatible with streaming mode"),
        "{log}"
    );
    assert!(!out_csv.exists(), "no output may be published");

    write_text(
        &pipeline,
        &serde_json::json!({
            "version": "0.1.0",
            "io": {
                "input_files": [xml.utf8_or_abort("convert test path to UTF-8")],
                "input_format": "xml",
                "xml_row_path": "/dataset/data/row",
                "xml_column_paths": { "name": "name" },
                "output_file": out_csv.utf8_or_abort("convert test path to UTF-8"),
            },
            "pipeline": [{
                "id": "a", "name": "A", "input_source": "original", "transformations": [],
            }],
        })
        .to_string(),
        "write an XML-selector streaming pipeline",
    );
    let run = cli()
        .env_remove("RUST_LOG")
        .args([
            "-p",
            pipeline.utf8_or_abort("convert test path to UTF-8"),
            "--enable-streaming",
        ])
        .output_or_abort("run an XML selector with streaming");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(run.status.code(), Some(4), "{log}");
    assert!(
        log.contains("explicit JSON/XML source selectors require bounded in-memory"),
        "{log}"
    );
}

#[test]
fn an_export_to_the_output_path_is_replaced_by_the_primary_sink() {
    // The export publishes the output path while the node runs, then the primary sink writes
    // the same path. Without replace authority the sink refused the file the export had just
    // created, so a pipeline the guide documents ("the exported copy is replaced") exited 4
    // after leaving the exported file behind.
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "id,s\n1,a\n2,b\n");
    let out_csv = dir.path().join("out.csv");
    let pipeline = dir.path().join("export.json");
    write_text(
        &pipeline,
        &serde_json::json!({
            "version": "0.1.0",
            "io": {
                "input_files": [csv.utf8_or_abort("convert test path to UTF-8")],
                "output_file": out_csv.utf8_or_abort("convert test path to UTF-8"),
            },
            "pipeline": [{
                "id": "n1", "name": "N", "input_source": "original",
                "transformations": [{
                    "type": "Export", "column": "*", "description": "", "enabled": true,
                    "params": {
                        "output_path": out_csv.utf8_or_abort("convert test path to UTF-8"),
                        "format": "csv",
                        "csv_delimiter": ",",
                    },
                    "order": 0,
                }],
            }],
        })
        .to_string(),
        "write a same-path exporting JSON pipeline",
    );

    let run = cli()
        .env_remove("RUST_LOG")
        .args(["-p", pipeline.utf8_or_abort("convert test path to UTF-8")])
        .output_or_abort("run a pipeline whose export names the output path");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );

    assert_eq!(run.status.code(), Some(0), "{log}");
    assert!(log.contains("writes to the pipeline output file"), "{log}");
    assert_eq!(
        std::fs::read_to_string(&out_csv).expect("primary output should exist"),
        "id,s\n1,a\n2,b\n",
        "{log}"
    );

    // A pre-existing file still stops the run: the export refuses it unless its own
    // `overwrite=true` asks for the replacement.
    std::fs::write(&out_csv, "seed\n").expect("seed existing output");
    let run = cli()
        .env_remove("RUST_LOG")
        .args(["-p", pipeline.utf8_or_abort("convert test path to UTF-8")])
        .output_or_abort("rerun over an existing output");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(run.status.code(), Some(4), "{log}");
    assert!(log.contains("pass overwrite=true to replace it"), "{log}");
    assert_eq!(
        std::fs::read_to_string(&out_csv).expect("existing output should remain"),
        "seed\n",
        "a refused export must not touch the existing file"
    );
}

#[test]
fn source_bounded_streaming_says_preview_and_profile_need_rows() {
    // Source-bounded streaming returns no table, so `--show-data-preview` printed an empty
    // "columns:" line and `--profile` printed an empty table. Chunked-output compatibility
    // also plans a streaming sink but keeps the result, so it must still print both.
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "id,s\n1,a\n2,b\n");
    let out_csv = dir.path().join("out.csv");
    let pipeline = dir.path().join("stream.json");
    write_text(
        &pipeline,
        &serde_json::json!({
            "version": "0.1.0",
            "io": {
                "input_files": [csv.utf8_or_abort("convert test path to UTF-8")],
                "output_file": out_csv.utf8_or_abort("convert test path to UTF-8"),
            },
            "pipeline": [{
                "id": "n1", "name": "N", "input_source": "original",
                "transformations": [{
                    "type": "UpperCase", "column": "s", "description": "", "enabled": true,
                    "params": {}, "order": 0,
                }],
            }],
        })
        .to_string(),
        "write a streamable JSON pipeline",
    );
    let pipeline = pipeline.utf8_or_abort("convert test path to UTF-8");

    let bounded = cli()
        .env_remove("RUST_LOG")
        .args([
            "-p",
            pipeline,
            "--enable-streaming",
            "--streaming-chunk-size",
            "1",
            "--show-data-preview",
            "--profile",
        ])
        .output_or_abort("run source-bounded streaming with preview and profile");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&bounded.stdout),
        String::from_utf8_lossy(&bounded.stderr)
    );
    assert!(bounded.status.success(), "{log}");
    assert!(
        log.contains("--show-data-preview needs executed rows; source-bounded streaming"),
        "{log}"
    );
    assert!(
        log.contains("--profile needs executed rows; source-bounded streaming"),
        "{log}"
    );
    assert!(!log.contains("Preview of transformed data"), "{log}");

    // A `.json` sink runs chunked-output compatibility, which materializes the result.
    let compat_output = dir.path().join("out.json");
    let compat = dir.path().join("compat.json");
    write_text(
        &compat,
        &serde_json::json!({
            "version": "0.1.0",
            "io": {
                "input_files": [csv.utf8_or_abort("convert test path to UTF-8")],
                "output_file": compat_output.utf8_or_abort("convert test path to UTF-8"),
                "output_format": "json",
            },
            "pipeline": [{
                "id": "n1", "name": "N", "input_source": "original",
                "transformations": [{
                    "type": "UpperCase", "column": "s", "description": "", "enabled": true,
                    "params": {}, "order": 0,
                }],
            }],
        })
        .to_string(),
        "write a chunked-output compatibility pipeline",
    );
    let compat = cli()
        .env_remove("RUST_LOG")
        .args([
            "-p",
            compat.utf8_or_abort("convert test path to UTF-8"),
            "--enable-streaming",
            "--show-data-preview",
        ])
        .output_or_abort("run chunked-output compatibility with a preview");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&compat.stdout),
        String::from_utf8_lossy(&compat.stderr)
    );
    assert!(compat.status.success(), "{log}");
    assert!(log.contains("Final rows: 2"), "{log}");
    assert!(log.contains("row 0: id=1, s=A"), "{log}");
}

#[test]
fn generate_data_refuses_to_replace_a_file_without_overwrite() {
    // `--out` and `--summary-json` replaced existing files silently, unlike every other writer.
    let dir = temp_dir();
    write_text(
        &dir.path().join("schema.json"),
        r#"{"name": "x", "columns": [{"name": "id", "primitive_type": "integer"}]}"#,
        "write a synthetic schema",
    );
    write_text(
        &dir.path().join("existing.csv"),
        "precious,data\n1,2\n",
        "seed a file the generator must not replace",
    );
    write_text(
        &dir.path().join("summary.json"),
        r#"{"keep": true}"#,
        "seed a summary the generator must not replace",
    );

    let refused = cli()
        .current_dir(dir.path())
        .args([
            "generate-data",
            "--schema",
            "schema.json",
            "--rows",
            "2",
            "--out",
            "existing.csv",
        ])
        .output_or_abort("generate over an existing file");
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert_eq!(refused.status.code(), Some(3), "{stderr}");
    assert!(
        stderr.contains("already exists; choose a different output path"),
        "{stderr}"
    );
    assert_eq!(
        read_text(&dir.path().join("existing.csv"), "read the preserved file"),
        "precious,data\n1,2\n"
    );

    let refused_summary = cli()
        .current_dir(dir.path())
        .args([
            "generate-data",
            "--schema",
            "schema.json",
            "--rows",
            "2",
            "--out",
            "fresh.csv",
            "--summary-json",
            "summary.json",
        ])
        .output_or_abort("write a summary over an existing file");
    let stderr = String::from_utf8_lossy(&refused_summary.stderr);
    assert_eq!(refused_summary.status.code(), Some(3), "{stderr}");
    assert!(
        stderr.contains("already exists; choose a different output path"),
        "{stderr}"
    );

    let replaced = cli()
        .current_dir(dir.path())
        .args([
            "generate-data",
            "--schema",
            "schema.json",
            "--rows",
            "2",
            "--out",
            "existing.csv",
            "--overwrite",
        ])
        .output_or_abort("generate over an existing file with --overwrite");
    assert!(
        replaced.status.success(),
        "generation failed: {}",
        String::from_utf8_lossy(&replaced.stderr)
    );
    assert_ne!(
        read_text(&dir.path().join("existing.csv"), "read the replaced file"),
        "precious,data\n1,2\n"
    );
}

#[test]
fn dry_run_reports_the_pipeline_warnings_it_would_report_on_a_run() {
    // The warnings come from `details()`, which runs before the dry-run branch; a refactor
    // that moved it later would leave a dry run silent about a stray `where_clause`, an
    // ignored `Count` column, and an ignored `output_mode`.
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,amount\nada,10\n");
    let pipeline = dir.path().join("warnings.json");
    write_text(
        &pipeline,
        &serde_json::json!({
            "version": "0.1.0",
            "io": {
                "input_files": [csv.utf8_or_abort("convert test path to UTF-8")],
                "output_file": dir.path().join("out.csv").utf8_or_abort("convert test path to UTF-8"),
            },
            "pipeline": [{
                "id": "a", "name": "A", "input_source": "original",
                "transformations": [
                    {
                        "type": "Replace", "column": "name", "description": "",
                        "enabled": true, "params": { "from": "ada", "to": "ADA" },
                        "where_clause": "amount > 5", "order": 0,
                    },
                    {
                        "type": "Count", "column": "amount", "description": "",
                        "enabled": true, "params": {}, "order": 1,
                    },
                    {
                        "type": "Sum", "column": "amount", "description": "",
                        "enabled": true, "params": {},
                        "output_mode": { "customcolumn": "total" }, "order": 2,
                    },
                ],
            }],
        })
        .to_string(),
        "write a pipeline with three ignored settings",
    );

    let run = cli()
        .env_remove("RUST_LOG")
        .args([
            "-p",
            pipeline.utf8_or_abort("convert test path to UTF-8"),
            "--dry-run",
        ])
        .output_or_abort("dry-run a pipeline with ignored settings");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );

    assert!(run.status.success(), "{log}");
    for expected in [
        "that only Filter reads",
        "names column 'amount' but counts rows",
        "which name their own output column",
    ] {
        assert!(log.contains(expected), "missing '{expected}': {log}");
    }
}

#[test]
fn source_bounded_streaming_does_not_report_the_first_chunk_as_the_input() {
    // `metadata.input_rows` is the first chunk in source-bounded streaming, so a 3,000-row
    // input reported `Original rows: 1000`.
    let dir = temp_dir();
    let rows: String = (1..=3000).fold(String::new(), |mut text, row| {
        std::fmt::Write::write_fmt(&mut text, format_args!("{row},{row}\n"))
            .expect("writing to a String cannot fail");
        text
    });
    let csv = create_csv(dir.path(), "in.csv", &format!("id,n\n{rows}"));
    let out_csv = dir.path().join("out.csv");
    let pipeline = dir.path().join("stream.json");
    write_text(
        &pipeline,
        &serde_json::json!({
            "version": "0.1.0",
            "io": {
                "input_files": [csv.utf8_or_abort("convert test path to UTF-8")],
                "output_file": out_csv.utf8_or_abort("convert test path to UTF-8"),
            },
            "pipeline": [{
                "id": "n1", "name": "N", "input_source": "original", "transformations": [],
            }],
        })
        .to_string(),
        "write a source-bounded streaming pipeline",
    );

    let run = cli()
        .env_remove("RUST_LOG")
        .args([
            "-p",
            pipeline.utf8_or_abort("convert test path to UTF-8"),
            "--enable-streaming",
            "--streaming-chunk-size",
            "1000",
        ])
        .output_or_abort("run source-bounded streaming");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );

    assert!(run.status.success(), "{log}");
    assert!(
        log.contains("Original rows: unknown (streaming reads the input in chunks)"),
        "{log}"
    );
    assert!(!log.contains("Original rows: 1000"), "{log}");
}

#[test]
fn streaming_runs_say_when_the_plan_could_not_stream() {
    // `--enable-streaming` printed its `[STREAMING] Processing in chunks` banner before the
    // plan existed, so a pipeline the planner could not stream (here: two file inputs, which
    // source-bounded streaming refuses) looked streamed while the whole input and result were
    // materialized in memory.
    let dir = temp_dir();
    let first = create_csv(dir.path(), "a.csv", "id,s\n1,x\n");
    let second = create_csv(dir.path(), "b.csv", "id,s\n2,y\n");
    let out_csv = dir.path().join("out.csv");
    let pipeline = dir.path().join("two_inputs.json");
    write_text(
        &pipeline,
        &serde_json::json!({
            "version": "0.1.0",
            "io": {
                "input_files": [
                    first.utf8_or_abort("convert test path to UTF-8"),
                    second.utf8_or_abort("convert test path to UTF-8"),
                ],
                "output_file": out_csv.utf8_or_abort("convert test path to UTF-8"),
            },
            "pipeline": [{
                "id": "n1", "name": "N", "input_source": "original",
                "transformations": [{
                    "type": "UpperCase", "column": "s", "description": "", "enabled": true,
                    "params": {}, "order": 0,
                }],
            }],
        })
        .to_string(),
        "write a two-input JSON pipeline",
    );
    let pipeline = pipeline.utf8_or_abort("convert test path to UTF-8");

    let run = cli()
        .env_remove("RUST_LOG")
        .args(["-p", pipeline, "--enable-streaming"])
        .output_or_abort("run a two-input pipeline with --enable-streaming");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(run.status.success(), "{log}");
    assert!(
        log.contains(
            "--enable-streaming did not stream this run: source-bounded streaming requires exactly one file input"
        ),
        "{log}"
    );

    // A pipeline that can stream says nothing. Streaming cannot replace an existing
    // output, so it publishes a second file.
    let streamable_output = dir.path().join("out2.csv");
    let streamable = dir.path().join("one_input.json");
    write_text(
        &streamable,
        &serde_json::json!({
            "version": "0.1.0",
            "io": {
                "input_files": [first.utf8_or_abort("convert test path to UTF-8")],
                "output_file": streamable_output.utf8_or_abort("convert test path to UTF-8"),
            },
            "pipeline": [{
                "id": "n1", "name": "N", "input_source": "original",
                "transformations": [{
                    "type": "UpperCase", "column": "s", "description": "", "enabled": true,
                    "params": {}, "order": 0,
                }],
            }],
        })
        .to_string(),
        "write a streamable JSON pipeline",
    );
    let run = cli()
        .env_remove("RUST_LOG")
        .args([
            "-p",
            streamable.utf8_or_abort("convert test path to UTF-8"),
            "--enable-streaming",
        ])
        .output_or_abort("run a streamable pipeline with --enable-streaming");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(run.status.success(), "{log}");
    assert!(!log.contains("did not stream this run"), "{log}");
}

#[test]
fn the_receipt_records_the_formula_policy_and_warning_counts() {
    // The matrix says the primary CSV sink records `Escape` in the receipt's
    // `plan.csv_formula_policy`, and `seaglass-run`'s report sums the per-node
    // `validation_warning_count`; neither field had an end-to-end assertion.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "s\n=1+1\nplain\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n1", "name": "N", "input_source": "original",
                           "transformations": [],
                           "validations": [{
                               "name": "small", "column": "s", "expression": "s == 'plain'",
                               "error_message": "not plain", "severity": "warning",
                               "enabled": true, "order": 0, "mode": "warn",
                           }] }],
        })
        .to_string(),
        "write a pipeline with a formula cell and a warn rule",
    );

    let run = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args([
            "-p",
            "p.json",
            "--audit-receipt",
            "receipt.json",
            "--execution-timestamp",
            "2026-05-05T00:00:00Z",
            "--overwrite",
        ])
        .output_or_abort("run a pipeline with a receipt");
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );

    let receipt: serde_json::Value = serde_json::from_str(&read_text(
        &dir.path().join("receipt.json"),
        "read the receipt",
    ))
    .expect("the receipt is JSON");
    assert_eq!(receipt["plan"]["csv_formula_policy"], "escape");
    assert_eq!(receipt["nodes"][0]["validation_error_count"], 0);
    assert_eq!(receipt["nodes"][0]["validation_warning_count"], 1);
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the escaped output"),
        "s\n'=1+1\nplain\n",
        "the escape policy the receipt records is the one applied"
    );
}

#[test]
fn validation_report_timestamp_follows_the_execution_timestamp() {
    // Replay determinism: the receipt used `--execution-timestamp` while the key-value report's
    // header read the wall clock, so two replays of the same run produced different evidence.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id\n1\n2\n");
    write_text(
        &dir.path().join("warn.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{
                "id": "n0", "name": "N", "input_source": "original", "transformations": [],
                "validations": [{
                    "name": "positive", "column": "id", "expression": "id > 5",
                    "error_message": "id must exceed 5", "severity": "warning",
                    "enabled": true, "order": 0, "mode": "warn", "where_clause": null,
                }],
            }],
        })
        .to_string(),
        "write a pipeline with a warning rule",
    );

    let run = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args([
            "-p",
            "warn.json",
            "--overwrite",
            "--execution-timestamp",
            "2026-05-05T12:34:56Z",
            "--validation-report",
            "v.txt",
        ])
        .output_or_abort("run a pipeline with a warning rule");

    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let report = read_text(&dir.path().join("v.txt"), "read the validation report");
    assert_eq!(
        report.lines().next(),
        Some("# Validation Warnings - 2026-05-05T12:34:56+00:00"),
        "the report header must use the execution timestamp: {report}"
    );
}

#[test]
fn a_quiet_rust_log_still_writes_the_file_mirrors() {
    // `docs/debug_mode.md`: the validation summary and the final `Error:` line are mirrored into
    // `--log-file` because the console leaves those targets out. They must survive a filter that
    // quiets ordinary events, or the log file omits the failure it was opened to capture.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id\n1\n2\n");
    write_text(
        &dir.path().join("strict.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{
                "id": "n0", "name": "N", "input_source": "original",
                "transformations": [],
                "validations": [{
                    "name": "r0", "column": "id", "expression": "id > 5",
                    "error_message": "too small", "severity": "error",
                    "enabled": true, "order": 0, "mode": "strict", "where_clause": null,
                }],
            }],
        })
        .to_string(),
        "write a strict pipeline",
    );

    let run = cli()
        .current_dir(dir.path())
        .env("RUST_LOG", "warn")
        .args(["-p", "strict.json", "--overwrite", "--log-file", "run.log"])
        .output_or_abort("run a strict pipeline with a quiet RUST_LOG");
    assert_eq!(run.status.code(), Some(4));
    let log = read_text(&dir.path().join("run.log"), "read the quiet log");
    assert!(
        log.contains("seaglass_cli::validation_summary: Validation Summary:"),
        "the summary mirror must survive RUST_LOG=warn: {log}"
    );
    assert!(
        log.contains("seaglass_cli::error: Pipeline execution failed: Validation failed"),
        "the error mirror must survive RUST_LOG=warn: {log}"
    );
    assert!(
        !log.contains("Pipeline loaded with"),
        "ordinary info events stay filtered: {log}"
    );
}

#[test]
fn an_execution_timestamp_is_normalized_to_utc_for_evidence() {
    // The receipt and report are replay evidence, so an offset timestamp must be stored in UTC
    // rather than as authored; a date without a time is refused with the RFC 3339 hint.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id\n1\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a timestamp pipeline",
    );

    let run = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args([
            "-p",
            "p.json",
            "--overwrite",
            "--audit-receipt",
            "receipt.json",
            "--validation-report",
            "report.txt",
            "--execution-timestamp",
            "2026-05-05T12:00:00+02:00",
        ])
        .output_or_abort("run with an offset execution timestamp");
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let receipt: serde_json::Value = serde_json::from_str(&read_text(
        &dir.path().join("receipt.json"),
        "read the offset receipt",
    ))
    .expect("the receipt is JSON");
    assert_eq!(receipt["execution_timestamp"], "2026-05-05T10:00:00+00:00");
    assert_eq!(
        read_text(&dir.path().join("report.txt"), "read the offset report")
            .lines()
            .next(),
        Some("# Validation Errors - 2026-05-05T10:00:00+00:00")
    );

    std::fs::remove_file(dir.path().join("receipt.json")).ok();
    let refused = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args([
            "-p",
            "p.json",
            "--audit-receipt",
            "receipt.json",
            "--execution-timestamp",
            "2026-05-05",
        ])
        .output_or_abort("run with a date-only timestamp");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&refused.stdout),
        String::from_utf8_lossy(&refused.stderr)
    );
    assert_eq!(refused.status.code(), Some(3), "{log}");
    assert!(
        log.contains("Use an RFC 3339 timestamp such as 2024-01-01T00:00:00Z"),
        "{log}"
    );
    assert!(!dir.path().join("receipt.json").exists());
}

#[test]
fn execution_timestamp_reaches_current_date_and_now() {
    // The deterministic-time boundary: a `ComputedColumn` that reads the clock must see the
    // `--execution-timestamp`, not the wall clock, or a replay cannot reproduce its output.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "n\n1\n");
    write_text(
        &dir.path().join("clock.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n1", "name": "N", "input_source": "original",
                           "transformations": [
                               { "type": "ComputedColumn", "column": "*", "description": "",
                                 "enabled": true,
                                 "params": { "output_column": "today", "expression": "CURRENT_DATE" },
                                 "order": 0 },
                               { "type": "ComputedColumn", "column": "*", "description": "",
                                 "enabled": true,
                                 "params": { "output_column": "stamp", "expression": "NOW()" },
                                 "order": 1 },
                           ] }],
        })
        .to_string(),
        "write a pipeline that reads the clock",
    );

    let run = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args([
            "-p",
            "clock.json",
            "--execution-timestamp",
            "2026-05-05T12:34:56Z",
            "--overwrite",
        ])
        .output_or_abort("run a clock-reading pipeline");
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the clock output"),
        "n,today,stamp\n1,2026-05-05,2026-05-05T12:34:56.000000000\n",
        "CURRENT_DATE and NOW() must follow the execution timestamp"
    );
}

#[test]
fn a_right_join_keeps_the_left_layout_and_the_custom_suffix() {
    // A right join runs as a swapped left join, so the result must be projected back to the
    // left layout: left columns first, keys under the `left_on` names, right non-key columns
    // with the suffix. The pipeline tests assert only the row count.
    let dir = temp_dir();
    create_csv(
        dir.path(),
        "both.csv",
        "side,id,amount\nleft,1,10\nleft,2,20\nleft,3,30\nright,2,200\nright,3,300\nright,4,400\n",
    );
    let run = |join_type: &str, suffix: Option<&str>| {
        let mut params = serde_json::json!({
            "join_type": join_type, "left_on": "[\"id\"]", "right_on": "[\"id\"]",
        });
        if let Some(suffix) = suffix {
            params["suffix"] = serde_json::json!(suffix);
        }
        write_text(
            &dir.path().join("join.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["both.csv"], "output_file": "out.csv" },
                "pipeline": [
                    { "id": "left", "name": "L", "input_source": "original",
                      "transformations": [{
                          "type": "Filter", "column": "*", "description": "", "enabled": true,
                          "params": { "where_clause": "side = 'left'" }, "order": 0,
                      }] },
                    { "id": "right", "name": "R", "input_source": "original",
                      "transformations": [{
                          "type": "Filter", "column": "*", "description": "", "enabled": true,
                          "params": { "where_clause": "side = 'right'" }, "order": 0,
                      }] },
                    { "id": "joined", "name": "J", "input_source": "left", "join_source": "right",
                      "transformations": [{
                          "type": "Join", "column": "*", "description": "j", "enabled": true,
                          "params": params, "order": 0,
                      }] },
                ],
            })
            .to_string(),
            "write a two-sided join pipeline",
        );
        std::fs::remove_file(dir.path().join("out.csv")).ok();
        let out = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "join.json", "--overwrite"])
            .output_or_abort("run a join pipeline");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(out.status.success(), "{join_type}: {log}");
        read_text(&dir.path().join("out.csv"), "read the join output")
    };

    assert_eq!(
        run("right", None),
        "side,id,amount,side_right,amount_right\nleft,2,20,right,200\nleft,3,30,right,300\n,4,,right,400\n",
        "the right join keeps the left layout and suffixes the right non-key columns"
    );
    assert_eq!(
        run("right", Some("_r")),
        "side,id,amount,side_r,amount_r\nleft,2,20,right,200\nleft,3,30,right,300\n,4,,right,400\n",
        "a custom suffix replaces the default on every right non-key column"
    );
    assert_eq!(
        run("full", None),
        "side,id,amount,side_right,amount_right\nleft,1,10,,\nleft,2,20,right,200\nleft,3,30,right,300\n,4,,right,400\n",
        "the full join keeps every left row and then the unmatched right row",
    );
}

#[test]
fn streaming_refuses_a_join_source_and_a_split_branch() {
    // Both refusals protect correctness: a streamed Join would join one chunk at a time and a
    // streamed ConditionalSplit would lose unmatched routing. Neither had a test.
    let dir = temp_dir();
    create_csv(dir.path(), "l.csv", "id,v\n1,a\n2,b\n");
    create_csv(dir.path(), "r.csv", "id,w\n1,x\n");

    write_text(
        &dir.path().join("join.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["l.csv"], "output_file": "out.csv" },
            "pipeline": [
                { "id": "right", "name": "R", "input_source": "original", "transformations": [] },
                {
                    "id": "j", "name": "J", "input_source": "original", "join_source": "right",
                    "transformations": [{
                        "type": "Join", "column": "*", "description": "j", "enabled": true,
                        "params": { "left_on": "[\"id\"]", "right_on": "[\"id\"]" },
                        "where_clause": null, "validate": null, "output_mode": "replace",
                        "order": 0,
                    }],
                },
            ],
        })
        .to_string(),
        "write a pipeline with a join source",
    );
    let join = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args([
            "-p",
            "join.json",
            "--enable-streaming",
            "--streaming-chunk-size",
            "1",
        ])
        .output_or_abort("stream a pipeline with a join source");
    let stderr = String::from_utf8_lossy(&join.stderr);
    assert_eq!(join.status.code(), Some(4), "{stderr}");
    assert!(
        stderr.contains("streaming execution does not yet preserve join_source semantics"),
        "{stderr}"
    );
    assert!(!dir.path().join("out.csv").exists());

    write_text(
        &dir.path().join("split.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["l.csv"], "output_file": "split.csv" },
            "pipeline": [
                {
                    "id": "s", "name": "S", "input_source": "original",
                    "transformations": [{
                        "type": "ConditionalSplit", "column": "*", "description": "",
                        "enabled": true, "params": { "condition": "v == 'b'" }, "order": 0,
                    }],
                },
                {
                    "id": "m", "name": "M", "input_source": { "NodeUnmatched": "s" },
                    "transformations": [{
                        "type": "UpperCase", "column": "v", "description": "",
                        "enabled": true, "params": {}, "order": 0,
                    }],
                },
            ],
        })
        .to_string(),
        "write a pipeline with an unmatched branch",
    );
    let split = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args([
            "-p",
            "split.json",
            "--enable-streaming",
            "--streaming-chunk-size",
            "1",
        ])
        .output_or_abort("stream a pipeline with a split branch");
    let stderr = String::from_utf8_lossy(&split.stderr);
    assert_eq!(split.status.code(), Some(4), "{stderr}");
    assert!(
        stderr.contains(
            "streaming execution does not yet preserve ConditionalSplit unmatched routing"
        ),
        "{stderr}"
    );
    assert!(!dir.path().join("split.csv").exists());

    let in_memory = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["-p", "split.json"])
        .output_or_abort("run the split branch in memory");
    assert!(
        in_memory.status.success(),
        "{}",
        String::from_utf8_lossy(&in_memory.stderr)
    );
    assert_eq!(
        read_text(
            &dir.path().join("split.csv"),
            "read the unmatched branch output"
        ),
        "id,v\n1,A\n",
        "the unmatched branch receives the rows that did not match"
    );
}

#[test]
fn a_sql_aggregate_under_streaming_says_it_kept_the_whole_table() {
    // A barrier node stops source-bounded streaming. The fallback must still aggregate over the
    // whole input (10) rather than per chunk (3 and 7), and the run must say why it fell back.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "n\n1\n2\n3\n4\n");
    write_text(
        &dir.path().join("sum.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "a", "name": "A", "input_source": "original",
                           "transformations": [{
                               "type": "SqlQuery", "column": "*", "description": "",
                               "enabled": true,
                               "params": { "query": "SELECT SUM(n) AS total FROM input" },
                               "order": 0,
                           }] }],
        })
        .to_string(),
        "write a pipeline with an aggregate SQL node",
    );

    let run = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args([
            "-p",
            "sum.json",
            "--enable-streaming",
            "--streaming-chunk-size",
            "2",
        ])
        .output_or_abort("stream an aggregate SQL pipeline");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(run.status.success(), "{log}");
    assert!(
        log.contains(
            "did not stream this run: source-bounded streaming does not yet support barrier transformations"
        ),
        "{log}"
    );
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the aggregate output"),
        "total\n10\n",
        "the aggregate covers the whole table, not one chunk"
    );
}

#[test]
fn run_summary_credits_filters_with_removed_rows_and_still_counts_violations() {
    // A node with a Filter and a rule logged "Validation filtered out 2 rows", although no
    // validation mode removes rows, and then skipped the rule's violation counts.
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "v\n3\n1\n3\n2\n5\n1\n");
    let out_csv = dir.path().join("out.csv");
    let ncl = dir.path().join("summary.ncl");
    write_text(
        &ncl,
        &format!(
            r#"let T = import "transforms.ncl" in
let V = import "validations.ncl" in
{{
  version = "0.1.0",
  io = {{ input_files = ["{input}"], output_file = "{output}" }},
  pipeline = [{{
    id = "n1", name = "N", input_source = "original",
    transformations = [ T.filter "v > 1" ],
    validations = V.with_indices [
      V.rule "big" "v > 2" "small" {{ mode = "collect", description = "d", active = false }},
    ],
  }}],
}}"#,
            input = csv.utf8_or_abort("convert test path to UTF-8"),
            output = out_csv.utf8_or_abort("convert test path to UTF-8"),
        ),
        "write pipeline with a filter and a rule",
    );

    let output = cli()
        .env_remove("RUST_LOG")
        .args(["-p", ncl.utf8_or_abort("convert test path to UTF-8")])
        .output_or_abort("run pipeline with a filter and a rule");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    assert!(output.status.success(), "{log}");
    assert!(log.contains("Transformations reduced rows by 2"), "{log}");
    assert!(
        log.contains("Validation reported 3 error(s) and 0 warning(s) without filtering rows"),
        "an enabled rule runs even when it is not `active`: {log}"
    );
}

#[test]
fn a_scoped_aggregate_rule_still_aggregates_the_whole_table() {
    // `docs/validations.md`: a whole-table aggregate expression ignores the rule's where_clause
    // for the aggregate itself; the clause only selects which rows record the violation.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "s,amount\nada,10\nbob,20\nada,30\n");
    write_text(
        &dir.path().join("scope.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{
                "id": "n0", "name": "N", "input_source": "original",
                "transformations": [],
                "validations": [{
                    "name": "r0", "column": "amount", "expression": "COUNT(*) = 2",
                    "error_message": "bad", "severity": "warning",
                    "enabled": true, "order": 0, "mode": "collect",
                    "where_clause": "s = 'ada'",
                }],
            }],
        })
        .to_string(),
        "write a scoped aggregate pipeline",
    );

    let run = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args([
            "-p",
            "scope.json",
            "--overwrite",
            "--validation-csv",
            "findings.csv",
        ])
        .output_or_abort("run a scoped aggregate rule");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(run.status.success(), "{log}");
    let findings = read_text(
        &dir.path().join("findings.csv"),
        "read the aggregate findings",
    );
    assert!(
        findings.contains("n0,N,amount,0,0,10,COUNT(*) = 2,bad")
            && findings.contains("n0,N,amount,2,2,30,COUNT(*) = 2,bad"),
        "both scoped rows record the whole-table count: {findings}"
    );
    assert!(
        !findings.contains(",1,1,"),
        "the bob row is outside the scope: {findings}"
    );
}

#[test]
fn type_inference_skips_nodes_downstream_of_a_join() {
    // A join output has no statically provable schema. `--enable-type-inference` used to fail a
    // join-then-add pipeline with `Cannot infer column ... after a schema-changing
    // transformation`, although the pipeline runs without the flag; it must skip, not fail.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id,name\n1,ada\n2,bob\n");
    write_text(
        &dir.path().join("join.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [
                { "id": "l", "name": "L", "input_source": "original",
                  "transformations": [] },
                { "id": "r", "name": "R", "input_source": "original",
                  "transformations": [{
                      "type": "UpperCase", "column": "name", "description": "",
                      "enabled": true, "params": {}, "order": 0,
                  }] },
                { "id": "j", "name": "J", "input_source": "l", "join_source": "r",
                  "transformations": [{
                      "type": "Join", "column": "*", "description": "", "enabled": true,
                      "params": { "left_on": "[\"id\"]", "right_on": "[\"id\"]" },
                      "order": 0,
                  }] },
                { "id": "a", "name": "A", "input_source": { "Node": "j" },
                  "transformations": [{
                      "type": "Add", "column": "id", "description": "", "enabled": true,
                      "params": { "value": "10" }, "order": 0,
                  }] },
            ],
        })
        .to_string(),
        "write a join-then-add pipeline",
    );

    let run = |extra: &[&str]| {
        std::fs::remove_file(dir.path().join("out.csv")).ok();
        let mut args = vec!["-p", "join.json", "--overwrite"];
        args.extend_from_slice(extra);
        let out = cli()
            .current_dir(dir.path())
            .env_remove("RUST_LOG")
            .args(&args)
            .output_or_abort("run a join-then-add pipeline");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(out.status.success(), "{args:?}: {log}");
        (
            read_text(&dir.path().join("out.csv"), "read the join output"),
            log,
        )
    };

    let (baseline, _) = run(&[]);
    let (inferred, _log) = run(&["--enable-type-inference"]);
    assert_eq!(inferred, baseline, "the flag must not change the output");
    let (_, verbose) = run(&["--enable-type-inference", "--verbose"]);
    assert!(
        verbose.contains("Skipping type inference for node 'a': its input schema is not statically provable (for example a join output)"),
        "{verbose}"
    );
}

#[test]
fn a_delimiter_between_non_csv_formats_warns_it_is_ignored() {
    // `docs/transformations.md`: `io.delimiter` is a CSV read/write setting. Parquet on both
    // sides warns; a CSV side on either end uses it silently.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "a,b\n1,2\n");
    write_text(
        &dir.path().join("make.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "in.parquet",
                    "output_format": "parquet" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a parquet fixture pipeline",
    );
    let make = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["-p", "make.json", "--overwrite"])
        .output_or_abort("write the parquet fixture");
    assert!(
        make.status.success(),
        "{}",
        String::from_utf8_lossy(&make.stderr)
    );

    let run = |io: serde_json::Value, file: &str| {
        write_text(
            &dir.path().join(file),
            &serde_json::json!({
                "version": "0.1.0",
                "io": io,
                "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                               "transformations": [] }],
            })
            .to_string(),
            "write a delimiter-scope pipeline",
        );
        for output in ["both.parquet", "out.csv", "csv.parquet"] {
            std::fs::remove_file(dir.path().join(output)).ok();
        }
        let out = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", file, "--overwrite"])
            .output_or_abort("run a delimiter-scope pipeline");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(
            out.status.success(),
            "{file}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        log
    };

    let both = run(
        serde_json::json!({
            "input_files": ["in.parquet"], "input_format": "parquet",
            "output_file": "both.parquet", "output_format": "parquet",
            "delimiter": "tab",
        }),
        "both.json",
    );
    assert!(
        both.contains(
            "io.delimiter 'tab' is ignored because neither the input nor the output format is CSV"
        ),
        "{both}"
    );

    let out = run(
        serde_json::json!({
            "input_files": ["in.parquet"], "input_format": "parquet",
            "output_file": "out.csv", "delimiter": "tab",
        }),
        "out.json",
    );
    assert!(!out.contains("delimiter 'tab' is ignored"), "{out}");
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the tab output"),
        "a\tb\n1\t2\n"
    );

    let source = run(
        serde_json::json!({
            "input_files": ["in.csv"], "input_format": "csv",
            "output_file": "csv.parquet", "output_format": "parquet",
            "delimiter": "tab",
        }),
        "source.json",
    );
    assert!(!source.contains("delimiter 'tab' is ignored"), "{source}");
}

#[test]
fn io_delimiter_applies_to_a_csv_load_and_save_on_each_side() {
    // `docs/transformations.md`: a non-default `io.delimiter` reaches a CSV load or save. With
    // CSV on both sides the same separator hides a broken side, so pin each direction against
    // a format where the delimiter cannot apply.
    let dir = temp_dir();
    create_csv(dir.path(), "semi.csv", "a;b\n1;2\n");
    write_text(
        &dir.path().join("in.json"),
        &serde_json::json!([{ "a": "x", "b": 2 }]).to_string(),
        "write a JSON input",
    );
    let run = |pipeline: &str, log_name: &str| {
        let out = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", pipeline])
            .output_or_abort("run a delimiter pipeline");
        assert!(
            out.status.success(),
            "{log_name}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    };

    // Load: CSV read with `;`, JSON out, so the separator only affects the read.
    write_text(
        &dir.path().join("load.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["semi.csv"], "delimiter": "semicolon",
                    "output_file": "load.json.out", "output_format": "json" },
            "pipeline": [{ "id": "n1", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write the load pipeline",
    );
    run("load.json", "load");
    let loaded = read_text(&dir.path().join("load.json.out"), "read the JSON output");
    assert!(
        loaded.contains("\"a\"") && loaded.contains("\"b\""),
        "a `;` load yields two columns: {loaded}"
    );

    // Save: JSON in, CSV out, so the separator only affects the write.
    for (sink, extra) in [
        ("semicolon", Vec::<&str>::new()),
        ("semicolon", vec!["--enable-streaming"]),
        ("tab", vec!["--enable-streaming"]),
    ] {
        let log_name = format!("save-{sink}-{}", extra.join("-"));
        let output = format!("{log_name}.csv");
        write_text(
            &dir.path().join("save.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.json"], "input_format": "json",
                        "delimiter": sink, "output_file": output },
                "pipeline": [{ "id": "n1", "name": "N", "input_source": "original",
                               "transformations": [] }],
            })
            .to_string(),
            "write the save pipeline",
        );
        std::fs::remove_file(dir.path().join(&output)).ok();
        let out = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "save.json", "--streaming-chunk-size", "1"])
            .args(&extra)
            .output_or_abort(&log_name);
        assert!(
            out.status.success(),
            "{log_name}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let body = read_text(&dir.path().join(&output), "read the CSV output");
        let separator = if sink == "tab" { '\t' } else { ';' };
        assert_eq!(
            body.lines().next(),
            Some(if separator == '\t' { "a\tb" } else { "a;b" }),
            "{log_name}: {body}"
        );
    }

    // A delimiter the parser does not know is refused before anything is read or written.
    write_text(
        &dir.path().join("bad.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["semi.csv"], "delimiter": "nope",
                    "output_file": "bad.csv" },
            "pipeline": [{ "id": "n1", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write the bad pipeline",
    );
    let out = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["-p", "bad.json"])
        .output_or_abort("run the bad delimiter pipeline");
    assert_eq!(
        out.status.code(),
        Some(3),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("Invalid delimiter: 'nope'"), "{stderr}");
    assert!(!dir.path().join("bad.csv").exists());
}

#[test]
fn validate_requires_a_value_map_expression() {
    // A missing `expression` failed only in the executor (exit 4); its absence is static.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "s\nabc\n");
    let run = |params: serde_json::Value| {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                               "transformations": [{ "type": "ValueMapExpr", "column": "s",
                                   "description": "", "enabled": true,
                                   "params": params, "order": 0 }] }],
            })
            .to_string(),
            "write a value-map pipeline",
        );
        std::fs::remove_file(dir.path().join("out.csv")).ok();
        let validated = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["validate", "-p", "p.json"])
            .output_or_abort("validate a value-map expression");
        let ran = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run a value-map expression");
        (validated, ran)
    };
    let (validated, ran) = run(serde_json::json!({}));
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&validated.stdout),
        String::from_utf8_lossy(&validated.stderr)
    );
    assert_eq!(validated.status.code(), Some(3), "{log}");
    assert!(
        log.contains("ValueMapExpr transformation on column s requires 'expression' parameter"),
        "{log}"
    );
    assert_eq!(ran.status.code(), Some(3));
    assert!(!dir.path().join("out.csv").exists(), "nothing is written");

    let (validated, ran) = run(serde_json::json!({ "expression": "UPPER(s)" }));
    assert!(
        validated.status.success(),
        "{}",
        String::from_utf8_lossy(&validated.stderr)
    );
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the mapped output"),
        "s\nABC\n"
    );
}

#[test]
fn a_json_or_xml_input_declared_as_csv_is_refused_at_load() {
    // Both are plain text, so the CSV reader accepted them as one column of raw document
    // text and the run failed on a missing column or published the document.
    let dir = temp_dir();
    write_text(
        &dir.path().join("data.json"),
        r#"[{"a":1}]"#,
        "write a JSON input",
    );
    write_text(
        &dir.path().join("data.jsonl"),
        "{\"a\":1}\n",
        "write a JSONL input",
    );
    write_text(
        &dir.path().join("data.xml"),
        "<dataset><data><row><a>1</a></row></data></dataset>",
        "write an XML input",
    );
    create_csv(dir.path(), "in.csv", "a\n1\n");
    let run = |input: &str, input_format: Option<&str>| {
        let mut io = serde_json::json!({ "input_files": [input], "output_file": "out.csv" });
        if let Some(format) = input_format {
            io["input_format"] = serde_json::Value::String(format.to_string());
        }
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": io,
                "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                               "transformations": [] }],
            })
            .to_string(),
            "write an input-format pipeline",
        );
        std::fs::remove_file(dir.path().join("out.csv")).ok();
        let validated = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["validate", "-p", "p.json"])
            .output_or_abort("validate an input format");
        let ran = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run an input format");
        let log = |output: &std::process::Output| {
            format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            )
        };
        (
            validated.status.code(),
            ran.status.code(),
            log(&validated),
            log(&ran),
        )
    };
    for (input, message) in [
        (
            "data.json",
            "is a JSON document; set input_format = \"json\"",
        ),
        (
            "data.jsonl",
            "is a JSON document; set input_format = \"json\"",
        ),
        ("data.xml", "is XML; set input_format = \"xml\""),
    ] {
        let (validated_code, ran_code, validated_log, ran_log) = run(input, None);
        assert_eq!(validated_code, Some(3), "{validated_log}");
        assert!(validated_log.contains(message), "{validated_log}");
        assert_eq!(ran_code, Some(3), "{ran_log}");
        assert!(ran_log.contains(message), "{ran_log}");
        assert!(!dir.path().join("out.csv").exists(), "nothing is written");
    }

    let (validated_code, ran_code, _, ran_log) = run("in.csv", None);
    assert_eq!(validated_code, Some(0));
    assert_eq!(ran_code, Some(0), "{ran_log}");

    let (validated_code, ran_code, _, ran_log) = run("data.json", Some("json"));
    assert_eq!(validated_code, Some(0));
    assert_eq!(ran_code, Some(0), "{ran_log}");
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the JSON output"),
        "a\n1\n"
    );
}

#[test]
fn convert_refuses_a_file_as_the_input_parent() {
    let dir = temp_dir();
    write_text(
        &dir.path().join("notdir"),
        "file, not a directory",
        "create input parent file",
    );

    let output = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["convert", "notdir/in.ncl", "out.json"])
        .output_or_abort("convert under a file input parent");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stderr}");
    assert!(
        stderr.contains("Input parent is not a directory: 'notdir/in.ncl'"),
        "{stderr}"
    );
}

#[test]
fn convert_refuses_a_file_as_the_output_parent() {
    let dir = temp_dir();
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [],
        })
        .to_string(),
        "write a convertible pipeline",
    );
    write_text(
        &dir.path().join("notdir"),
        "file, not a directory",
        "create output parent file",
    );

    for extra in [&[][..], &["--overwrite"][..]] {
        let output = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["convert", "p.json", "notdir/out.json"])
            .args(extra)
            .output_or_abort("convert under a file parent");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(3), "{stderr}");
        assert!(
            stderr.contains("Output parent is not a directory: 'notdir/out.json'"),
            "{stderr}"
        );
    }
}

#[test]
fn convert_refuses_a_directory_output() {
    let dir = temp_dir();
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [],
        })
        .to_string(),
        "write a convertible pipeline",
    );
    std::fs::create_dir(dir.path().join("out.json")).expect("create directory output");

    for extra in [&[][..], &["--overwrite"][..]] {
        let output = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["convert", "p.json", "out.json"])
            .args(extra)
            .output_or_abort("convert onto a directory output");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(3), "{stderr}");
        assert!(
            stderr.contains("must name a file, not a directory"),
            "{stderr}"
        );
    }
}

#[test]
fn convert_refuses_a_directory_input() {
    let dir = temp_dir();
    std::fs::create_dir(dir.path().join("in.ncl")).expect("create directory input");

    let output = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["convert", "in.ncl", "out.json"])
        .output_or_abort("convert a directory input");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stderr}");
    assert!(
        stderr.contains("is a directory, not a regular file"),
        "{stderr}"
    );
}

#[test]
fn convert_refuses_a_flag_that_contradicts_the_extension() {
    // The extension chooses a file's format; a contradicting `--from`/`--to` used to be
    // silently ignored, so the output held one format under another format's name.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "n\n1\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a convert pipeline",
    );
    for (flag, path, expected) in [
        (
            "--from",
            "p.json",
            "--from 'sg' contradicts the extension of 'p.json' (JSON)",
        ),
        (
            "--to",
            "out.json",
            "--to 'ncl' contradicts the extension of 'out.json' (JSON)",
        ),
    ] {
        if path != "p.json" {
            std::fs::remove_file(dir.path().join(path)).ok();
        }
        let output = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args([
                "convert",
                "p.json",
                path,
                flag,
                if flag == "--from" { "sg" } else { "ncl" },
            ])
            .output_or_abort("convert with a contradicting flag");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(output.status.code(), Some(3), "{log}");
        assert!(log.contains(expected), "{log}");
        if path == "out.json" {
            assert!(!dir.path().join(path).exists(), "nothing is written");
        }
    }
    let output = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["convert", "p.json", "out.json"])
        .output_or_abort("convert without a flag");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn an_input_override_keeps_the_declared_format() {
    // `--input` replaces the file list, not `io.input_format`, so a JSON override on a CSV
    // pipeline hits the CSV/JSON refusal instead of loading the document as one column.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "n\n1\n");
    write_text(
        &dir.path().join("other.json"),
        r#"[{"n":2}]"#,
        "write a JSON input",
    );
    create_csv(dir.path(), "other.csv", "n\n3\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write an input-override pipeline",
    );
    let run = |input: &str| {
        std::fs::remove_file(dir.path().join("out.csv")).ok();
        let output = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--overwrite", "--input", input])
            .output_or_abort("run with an input override");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        (output.status.code(), log)
    };
    let (code, log) = run("other.json");
    assert_eq!(code, Some(3), "{log}");
    assert!(
        log.contains("CSV input 'other.json' is a JSON document; set input_format = \"json\""),
        "{log}"
    );
    assert!(!dir.path().join("out.csv").exists(), "nothing is published");

    let (code, log) = run("other.csv");
    assert_eq!(code, Some(0), "{log}");
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the override output"),
        "n\n3\n"
    );

    // A Parquet-declared pipeline reads the override as Parquet too; a CSV override fails in the
    // reader and publishes nothing instead of being re-sniffed.
    write_text(
        &dir.path().join("pq.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "input_format": "parquet",
                    "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a Parquet-declared input-override pipeline",
    );
    std::fs::remove_file(dir.path().join("out.csv")).ok();
    let parquet = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["-p", "pq.json", "--overwrite", "--input", "other.csv"])
        .output_or_abort("run a Parquet pipeline with a CSV override");
    let parquet_log = format!(
        "{}{}",
        String::from_utf8_lossy(&parquet.stdout),
        String::from_utf8_lossy(&parquet.stderr)
    );
    assert_eq!(parquet.status.code(), Some(4), "{parquet_log}");
    assert!(
        !dir.path().join("out.csv").exists(),
        "a failed override publishes nothing"
    );
}

#[test]
fn a_headerless_csv_input_names_columns_in_file_order() {
    // `has_header = false` was documented nowhere; the source names the columns
    // `column_N`, and the sink always writes those names as the output header.
    let dir = temp_dir();
    write_text(
        &dir.path().join("in.csv"),
        "1,x\n2,y\n",
        "write a headerless CSV",
    );
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv", "has_header": false },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [{ "type": "ComputedColumn", "column": "",
                               "description": "", "enabled": true, "order": 0,
                               "params": { "expression": "column_1 * 10",
                                           "output_column": "ten" } }] }],
        })
        .to_string(),
        "write a headerless pipeline",
    );
    let output = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["-p", "p.json", "--overwrite"])
        .output_or_abort("run a headerless CSV");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the headerless output"),
        "column_1,column_2,ten\n1,x,10\n2,y,20\n"
    );
}

#[test]
fn a_header_only_csv_input_warns_that_its_columns_are_text() {
    // With no value to sample, Polars reads every column as text; a numeric aggregate then
    // fails with a dtype error that never names the empty input.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "g,n\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [{ "type": "Sort", "column": "",
                               "description": "", "enabled": true,
                               "params": { "columns": "n" }, "order": 0 }] }],
        })
        .to_string(),
        "write an empty-input pipeline",
    );
    let run = || {
        std::fs::remove_file(dir.path().join("out.csv")).ok();
        let output = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run a header-only CSV");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        (output.status.code(), log)
    };
    let (code, log) = run();
    assert_eq!(code, Some(0), "{log}");
    assert!(log.contains("CSV input 'in.csv' has no data rows"), "{log}");

    create_csv(dir.path(), "in.csv", "g,n\na,1\n");
    let (code, log) = run();
    assert_eq!(code, Some(0), "{log}");
    assert!(!log.contains("has no data rows"), "{log}");
}

#[test]
fn validate_requires_a_conditional_split_predicate() {
    // A split with neither `condition` nor its `where_clause` alias failed only in the
    // executor (exit 4); the predicate's absence is static.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id\n1\n");
    let run = |params: serde_json::Value| {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                               "transformations": [{ "type": "ConditionalSplit", "column": "*",
                                   "description": "", "enabled": true,
                                   "params": params, "order": 0 }] }],
            })
            .to_string(),
            "write a split pipeline",
        );
        std::fs::remove_file(dir.path().join("out.csv")).ok();
        let validated = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["validate", "-p", "p.json"])
            .output_or_abort("validate a split predicate");
        let ran = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run a split predicate");
        (validated, ran)
    };
    let (validated, ran) = run(serde_json::json!({ "columns": "id" }));
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&validated.stdout),
        String::from_utf8_lossy(&validated.stderr)
    );
    assert_eq!(validated.status.code(), Some(3), "{log}");
    assert!(
        log.contains(
            "ConditionalSplit parameter 'condition': is required (params.condition, or params.where_clause from T.conditional_split)"
        ),
        "{log}"
    );
    assert_eq!(ran.status.code(), Some(3));
    assert!(!dir.path().join("out.csv").exists(), "nothing is written");

    let (validated, ran) = run(serde_json::json!({ "where_clause": "id > 0" }));
    assert!(
        validated.status.success(),
        "{}",
        String::from_utf8_lossy(&validated.stderr)
    );
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the split output"),
        "id\n1\n"
    );
}

#[test]
fn contracts_accept_a_split_that_names_its_predicate_where_clause() {
    // `ConditionalSplit` reads `params.condition` or `params.where_clause`; the printed helper
    // contract required `condition`, so applying it to a valid `where_clause` split failed.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id\n1\n2\n");
    let contracts = cli()
        .args(["contracts", "ConditionalSplit"])
        .output_or_abort("print the split contract");
    assert!(
        contracts.status.success(),
        "{}",
        String::from_utf8_lossy(&contracts.stderr)
    );
    let contract_text = String::from_utf8_lossy(&contracts.stdout).into_owned();
    write_text(
        &dir.path().join("c.ncl"),
        &contract_text,
        "write the split contract",
    );

    let write = |name: &str, params: &str| {
        write_text(
            &dir.path().join(name),
            &format!(
                r#"let C = import "c.ncl" in
{{
  version = "0.1.0",
  io = {{ input_files = ["in.csv"], output_file = "out.csv" }},
  pipeline = [{{
    id = "n0", name = "N", input_source = "original",
    transformations = [({{
      type = "ConditionalSplit", column = "*", description = "", enabled = true, index = 0,
      params = {{ {params} }},
    }} | C)],
  }}],
}}
"#
            ),
            "write a contract-checked split",
        );
    };

    write("split.ncl", r#"where_clause = "id > 0""#);
    let validated = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["validate", "-p", "split.ncl"])
        .output_or_abort("validate the where_clause split");
    let validated_log = format!(
        "{}{}",
        String::from_utf8_lossy(&validated.stdout),
        String::from_utf8_lossy(&validated.stderr)
    );
    assert_eq!(validated.status.code(), Some(0), "{validated_log}");
    let ran = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["-p", "split.ncl", "--overwrite"])
        .output_or_abort("run the where_clause split");
    assert_eq!(
        ran.status.code(),
        Some(0),
        "{}{}",
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr)
    );

    // The helper marks both predicate fields optional; `validate` still refuses a split with
    // neither, so the contract cannot be the only check.
    write("empty.ncl", "");
    let validated = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["validate", "-p", "empty.ncl"])
        .output_or_abort("validate a split without a predicate");
    let validated_log = format!(
        "{}{}",
        String::from_utf8_lossy(&validated.stdout),
        String::from_utf8_lossy(&validated.stderr)
    );
    assert_eq!(validated.status.code(), Some(3), "{validated_log}");
}

#[test]
fn validate_refuses_a_malformed_group_by_and_count_nulls() {
    // The window aggregates read `group_by` with the shared column-list parser, and `Count`
    // reads `count_nulls` as a boolean; both were run-time errors.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "g,n\na,10\na,\nb,30\n");
    let run = |transformation: serde_json::Value| {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                               "transformations": [transformation] }],
            })
            .to_string(),
            "write an aggregate pipeline",
        );
        std::fs::remove_file(dir.path().join("out.csv")).ok();
        let validated = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["validate", "-p", "p.json"])
            .output_or_abort("validate an aggregate parameter");
        let ran = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run an aggregate parameter");
        (validated, ran)
    };
    let step = |type_name: &str, params: serde_json::Value| {
        serde_json::json!({
            "type": type_name, "column": "n", "description": "", "enabled": true,
            "params": params, "order": 0,
        })
    };
    for (type_name, params, expected) in [
        (
            "Count",
            serde_json::json!({ "count_nulls": "bogus" }),
            "Count parameter 'count_nulls': must be true or false",
        ),
        (
            "Count",
            serde_json::json!({ "group_by": "[" }),
            "Count parameter 'group_by': must be a valid JSON array",
        ),
        (
            "Sum",
            serde_json::json!({ "group_by": "[" }),
            "Sum parameter 'group_by': must be a valid JSON array",
        ),
    ] {
        let (validated, ran) = run(step(type_name, params));
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&validated.stdout),
            String::from_utf8_lossy(&validated.stderr)
        );
        assert_eq!(validated.status.code(), Some(3), "{type_name}: {log}");
        assert!(log.contains(expected), "{type_name}: {log}");
        assert_eq!(ran.status.code(), Some(3), "{type_name}");
    }

    let (validated, ran) = run(step(
        "Average",
        serde_json::json!({ "group_by": "[\"g\"]" }),
    ));
    assert!(
        validated.status.success(),
        "{}",
        String::from_utf8_lossy(&validated.stderr)
    );
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the grouped average"),
        "g,n,n_avg\na,10,10.0\na,,10.0\nb,30,30.0\n"
    );
}

#[test]
fn validate_refuses_an_empty_replace_search_text() {
    // An empty `from` matches between every pair of characters; the run refused it only while
    // building the expression.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "s\nab\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [{ "type": "Replace", "column": "s",
                               "description": "", "enabled": true,
                               "params": { "from": "", "to": "X" }, "order": 0 }] }],
        })
        .to_string(),
        "write an empty-search pipeline",
    );
    let validated = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["validate", "-p", "p.json"])
        .output_or_abort("validate an empty search text");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&validated.stdout),
        String::from_utf8_lossy(&validated.stderr)
    );
    assert_eq!(validated.status.code(), Some(3), "{log}");
    assert!(
        log.contains("Replace parameter 'from': must not be empty; an empty search text"),
        "{log}"
    );
    let ran = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["-p", "p.json", "--overwrite"])
        .output_or_abort("run an empty search text");
    assert_eq!(ran.status.code(), Some(3));
    assert!(!dir.path().join("out.csv").exists(), "nothing is written");
}

#[test]
fn validate_refuses_a_pad_width_past_the_cap() {
    // The width cap and the one-character fill were run-time errors; both values are static.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id\nx\n");
    for (type_name, params, expected) in [
        (
            "PadLeft",
            serde_json::json!({ "length": "1000001" }),
            "PadLeft parameter 'length': must be at most 1000000 characters",
        ),
        (
            "PadRight",
            serde_json::json!({ "length": "5", "fill_char": "" }),
            "PadRight parameter 'fill_char': must contain exactly one Unicode character",
        ),
    ] {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                               "transformations": [{ "type": type_name, "column": "id",
                                   "description": "", "enabled": true,
                                   "params": params, "order": 0 }] }],
            })
            .to_string(),
            "write a pad pipeline",
        );
        std::fs::remove_file(dir.path().join("out.csv")).ok();
        let validated = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["validate", "-p", "p.json"])
            .output_or_abort("validate a pad parameter");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&validated.stdout),
            String::from_utf8_lossy(&validated.stderr)
        );
        assert_eq!(validated.status.code(), Some(3), "{type_name}: {log}");
        assert!(log.contains(expected), "{type_name}: {log}");
        let ran = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run a pad parameter");
        assert_eq!(ran.status.code(), Some(3), "{type_name}");
        assert!(!dir.path().join("out.csv").exists(), "{type_name}");
    }

    // A valid pad still runs.
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [{ "type": "PadLeft", "column": "id",
                               "description": "", "enabled": true,
                               "params": { "length": "3", "fill_char": "0" }, "order": 0 }] }],
        })
        .to_string(),
        "write a valid pad pipeline",
    );
    let ran = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["-p", "p.json", "--overwrite"])
        .output_or_abort("run a valid pad");
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the padded output"),
        "id\n00x\n"
    );
}

#[test]
fn validate_refuses_a_regex_group_the_pattern_does_not_define() {
    // The executor refused an out-of-range group while building the expression; the group
    // and pattern are static, and `:name` shortcuts change the group count.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "s\nabc123\n");
    let run = |pattern: &str, group: &str| {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                               "transformations": [{ "type": "RegexExtract", "column": "s",
                                   "description": "", "enabled": true,
                                   "params": { "pattern": pattern, "group": group },
                                   "order": 0 }] }],
            })
            .to_string(),
            "write a regex pipeline",
        );
        std::fs::remove_file(dir.path().join("out.csv")).ok();
        let validated = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["validate", "-p", "p.json"])
            .output_or_abort("validate a regex group");
        let ran = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run a regex group");
        (validated, ran)
    };
    for (pattern, group, reason) in [
        ("([a-z]+)", "2", "the pattern has 1 capture group"),
        ("([a-z])([0-9]+)", "3", "the pattern has 2 capture groups"),
        ("[a-z]+", "2", "the pattern has no capture groups"),
        (":email", "1", "the pattern has no capture groups"),
    ] {
        let (validated, ran) = run(pattern, group);
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&validated.stdout),
            String::from_utf8_lossy(&validated.stderr)
        );
        assert_eq!(validated.status.code(), Some(3), "{pattern} {group}: {log}");
        assert!(
            log.contains("RegexExtract parameter 'group'") && log.contains(reason),
            "{pattern} {group}: {log}"
        );
        assert_eq!(ran.status.code(), Some(3), "{pattern} {group}");
    }

    let (validated, ran) = run("([a-z])([0-9]+)", "2");
    assert!(
        validated.status.success(),
        "{}",
        String::from_utf8_lossy(&validated.stderr)
    );
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the extracted group"),
        "s\n123\n"
    );
}

#[test]
fn validate_parses_every_conditional_and_value_map_expression() {
    // These parameters are parsed by the shared SQL engine at run time; `validate` parsed
    // only ComputedColumn, Filter, ConditionalReplace, and ConditionalSplit.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "s,n\nb,2\n");
    let run = |transformation: serde_json::Value| {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                               "transformations": [transformation] }],
            })
            .to_string(),
            "write a conditional pipeline",
        );
        std::fs::remove_file(dir.path().join("out.csv")).ok();
        let validated = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["validate", "-p", "p.json"])
            .output_or_abort("validate a conditional expression");
        let ran = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run a conditional expression");
        (validated, ran)
    };
    let step = |type_name: &str, column: &str, params: serde_json::Value| {
        serde_json::json!({
            "type": type_name, "column": column, "description": "", "enabled": true,
            "params": params, "order": 0,
        })
    };
    for (type_name, column, params, expected) in [
        (
            "ValueMapExpr",
            "s",
            serde_json::json!({ "expression": "CASE WHEN" }),
            "expression",
        ),
        (
            "ConditionalNull",
            "s",
            serde_json::json!({ "condition": "n >" }),
            "condition",
        ),
        (
            "ConditionalCast",
            "n",
            serde_json::json!({ "condition": "n >", "to_type": "String" }),
            "condition",
        ),
        (
            "ConditionalTransform",
            "s",
            serde_json::json!({ "condition": "n >", "transformation": "UpperCase" }),
            "condition",
        ),
        (
            "ConditionalTransform",
            "s",
            serde_json::json!({ "condition": "n > 0", "transformation": "UpperCase",
                                "transform_params": "{" }),
            "transform_params",
        ),
        (
            "ConditionalTransform",
            "s",
            serde_json::json!({ "condition": "n > 0", "transformation": "Nope" }),
            "transformation",
        ),
    ] {
        let (validated, ran) = run(step(type_name, column, params));
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&validated.stdout),
            String::from_utf8_lossy(&validated.stderr)
        );
        assert_eq!(
            validated.status.code(),
            Some(3),
            "{type_name} {expected}: {log}"
        );
        assert!(
            log.contains(&format!("{type_name} parameter '{expected}'")),
            "{type_name} {expected}: {log}"
        );
        assert_eq!(ran.status.code(), Some(3), "{type_name} {expected}");
    }

    let (validated, ran) = run(step(
        "ValueMapExpr",
        "s",
        serde_json::json!({ "expression": "UPPER(s)" }),
    ));
    assert!(
        validated.status.success(),
        "{}",
        String::from_utf8_lossy(&validated.stderr)
    );
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the mapped output"),
        "s,n\nB,2\n"
    );
}

#[test]
fn validate_refuses_a_log_base_that_cannot_log() {
    // `Log` refused `base = 1`, `0`, and negatives only when the expression was built.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "n\n10\n");
    let run = |base: Option<&str>| {
        let params = base.map_or_else(serde_json::Map::new, |base| {
            let mut params = serde_json::Map::new();
            params.insert("base".to_string(), serde_json::Value::from(base));
            params
        });
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                               "transformations": [{ "type": "Log", "column": "n",
                                   "description": "", "enabled": true,
                                   "params": params, "order": 0 }] }],
            })
            .to_string(),
            "write a log pipeline",
        );
        std::fs::remove_file(dir.path().join("out.csv")).ok();
        let validated = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["validate", "-p", "p.json"])
            .output_or_abort("validate a log base");
        let ran = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run a log base");
        (validated, ran)
    };
    for base in ["1", "0", "-2"] {
        let (validated, ran) = run(Some(base));
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&validated.stdout),
            String::from_utf8_lossy(&validated.stderr)
        );
        assert_eq!(validated.status.code(), Some(3), "{base}: {log}");
        assert!(
            log.contains("Log parameter 'base': must be positive and not equal to 1"),
            "{base}: {log}"
        );
        assert_eq!(ran.status.code(), Some(3), "{base}");
    }
    // The default is the natural logarithm, and a usable base runs.
    for (base, expected) in [(None, "2.302585092994046"), (Some("10"), "1.0")] {
        let (validated, ran) = run(base);
        assert!(validated.status.success(), "{base:?}");
        assert!(ran.status.success(), "{base:?}");
        assert_eq!(
            read_text(&dir.path().join("out.csv"), "read the logarithm"),
            format!("n\n{expected}\n"),
            "{base:?}"
        );
    }
}

#[test]
fn blank_column_is_the_normal_shape_for_column_management() {
    // `RemoveColumn`/`ReorderColumns` read their lists from params and act on the whole
    // dataset, but a blank `column` was refused while `*` was accepted.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "a,b,c\n1,2,3\n");
    let run = |transformation: serde_json::Value| {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                               "transformations": [transformation] }],
            })
            .to_string(),
            "write a column-management pipeline",
        );
        std::fs::remove_file(dir.path().join("out.csv")).ok();
        let validated = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["validate", "-p", "p.json"])
            .output_or_abort("validate a blank column");
        let ran = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run a blank column");
        let body = dir
            .path()
            .join("out.csv")
            .exists()
            .then(|| read_text(&dir.path().join("out.csv"), "read the output"));
        (validated, ran, body)
    };
    let (validated, ran, body) = run(serde_json::json!({
        "type": "RemoveColumn", "column": "", "description": "", "enabled": true,
        "params": { "columns": "b" }, "order": 0,
    }));
    assert!(
        validated.status.success(),
        "{}",
        String::from_utf8_lossy(&validated.stderr)
    );
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(body.as_deref(), Some("a,c\n1,3\n"));

    let (validated, ran, body) = run(serde_json::json!({
        "type": "ReorderColumns", "column": "", "description": "", "enabled": true,
        "params": { "column_order": "c,a,b" }, "order": 0,
    }));
    assert!(
        validated.status.success(),
        "{}",
        String::from_utf8_lossy(&validated.stderr)
    );
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(body.as_deref(), Some("c,a,b\n3,1,2\n"));

    // A rename still needs the column it renames.
    let (validated, _, _) = run(serde_json::json!({
        "type": "RenameColumn", "column": "", "description": "", "enabled": true,
        "params": { "new_name": "x" }, "order": 0,
    }));
    let log = String::from_utf8_lossy(&validated.stderr).to_string();
    assert_eq!(validated.status.code(), Some(3), "{log}");
    assert!(log.contains("requires a non-empty column"), "{log}");
}

#[test]
fn validate_refuses_an_empty_split_delimiter() {
    // An empty delimiter left every value unchanged and exited 0.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "s\nada\nbob\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [{ "type": "Split", "column": "s",
                               "description": "", "enabled": true,
                               "params": { "delimiter": "", "index": "0" }, "order": 0 }] }],
        })
        .to_string(),
        "write an empty-delimiter pipeline",
    );
    let validated = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["validate", "-p", "p.json"])
        .output_or_abort("validate an empty delimiter");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&validated.stdout),
        String::from_utf8_lossy(&validated.stderr)
    );
    assert_eq!(validated.status.code(), Some(3), "{log}");
    assert!(
        log.contains("Split parameter 'delimiter': must not be empty"),
        "{log}"
    );

    let ran = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["-p", "p.json", "--overwrite"])
        .output_or_abort("run an empty delimiter");
    let log = String::from_utf8_lossy(&ran.stderr).to_string();
    assert_eq!(ran.status.code(), Some(3), "{log}");
    assert!(
        log.contains("Split parameter 'delimiter': must not be empty"),
        "{log}"
    );
    assert!(!dir.path().join("out.csv").exists(), "nothing is written");
}

#[test]
fn validate_refuses_a_date_format_chrono_cannot_read() {
    // `FormatDate` with an empty format wrote an empty string for every value with exit 0,
    // and `%Q` failed only when the frame was collected. Both are static mistakes.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "d\n2024-01-02\n");
    let run = |transformations: serde_json::Value| {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                               "transformations": transformations }],
            })
            .to_string(),
            "write a date-format pipeline",
        );
        std::fs::remove_file(dir.path().join("out.csv")).ok();
        let validated = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["validate", "-p", "p.json"])
            .output_or_abort("validate a date format");
        let ran = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run a date format");
        (validated, ran, dir.path().join("out.csv"))
    };
    let step = |type_name: &str, format: &str, order: u32| {
        serde_json::json!({
            "type": type_name, "column": "d", "description": "", "enabled": true,
            "params": { "format": format }, "order": order,
        })
    };
    for (type_name, format, reason) in [
        ("FormatDate", "", "must not be empty"),
        (
            "FormatDate",
            "%Q",
            "chrono does not understand one of its specifiers",
        ),
        ("ParseDate", "", "must not be empty"),
        (
            "ToDate",
            "%Q",
            "chrono does not understand one of its specifiers",
        ),
        (
            "ToDateTime",
            "%Q",
            "chrono does not understand one of its specifiers",
        ),
    ] {
        let (validated, ran, out_path) = run(serde_json::json!([step(type_name, format, 0)]));
        let validate_log = format!(
            "{}{}",
            String::from_utf8_lossy(&validated.stdout),
            String::from_utf8_lossy(&validated.stderr)
        );
        assert_eq!(
            validated.status.code(),
            Some(3),
            "{type_name} {format:?}: {validate_log}"
        );
        assert!(
            validate_log.contains(&format!("{type_name} parameter 'format'"))
                && validate_log.contains(reason),
            "{type_name} {format:?}: {validate_log}"
        );
        assert_eq!(ran.status.code(), Some(3), "{type_name} {format:?}");
        assert!(!out_path.exists(), "{type_name} {format:?} wrote output");
    }

    let (validated, ran, out_path) = run(serde_json::json!([
        step("ParseDate", "%Y-%m-%d", 0),
        step("FormatDate", "%d/%m/%Y", 1),
    ]));
    assert!(
        validated.status.success(),
        "{}",
        String::from_utf8_lossy(&validated.stderr)
    );
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(
        read_text(&out_path, "read the formatted dates"),
        "d\n02/01/2024\n"
    );
}

#[test]
fn validate_refuses_a_zero_divisor_that_can_never_run() {
    // `Divide`/`Mod` read the operand as text, so every spelling that parses to zero is the
    // same invalid operand; the run already refused it, and `validate` said OK.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "n\n10\n");
    for (type_name, parameter, spelling) in [
        ("Divide", "value", "0"),
        ("Divide", "value", "0.0"),
        ("Divide", "value", "0e0"),
        ("Divide", "value", "1e-400"),
        ("Mod", "divisor", "0"),
    ] {
        let mut params = serde_json::Map::new();
        params.insert(parameter.to_string(), serde_json::Value::from(spelling));
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                               "transformations": [{
                                   "type": type_name, "column": "n", "description": "",
                                   "enabled": true, "params": params, "order": 0,
                               }] }],
            })
            .to_string(),
            "write a zero-divisor pipeline",
        );
        let validated = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["validate", "-p", "p.json"])
            .output_or_abort("validate a zero divisor");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&validated.stdout),
            String::from_utf8_lossy(&validated.stderr)
        );
        assert_eq!(
            validated.status.code(),
            Some(3),
            "{type_name} {spelling}: {log}"
        );
        assert!(
            log.contains(&format!(
                "{type_name} parameter '{parameter}': must not be zero"
            )),
            "{type_name} {spelling}: {log}"
        );

        let ran = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run a zero divisor");
        assert_eq!(ran.status.code(), Some(3), "{type_name} {spelling}");
        assert!(!dir.path().join("out.csv").exists(), "nothing is written");
    }

    // A valid divisor still runs.
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [{ "type": "Divide", "column": "n",
                               "description": "", "enabled": true,
                               "params": { "value": "3" }, "order": 0 }] }],
        })
        .to_string(),
        "write a valid divisor pipeline",
    );
    let ran = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["-p", "p.json", "--overwrite"])
        .output_or_abort("run a valid divisor");
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the divided output"),
        "n\n3.3333333333333335\n"
    );
}

#[test]
fn dry_run_says_track_memory_cannot_report() {
    // `--dry-run` executes no rows, so the memory report cannot be built; `--profile` and the
    // validation reports already say so instead of disappearing silently.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "s\nada\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n1", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a dry-run pipeline",
    );
    let out = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["-p", "p.json", "--dry-run", "--track-memory"])
        .output_or_abort("dry-run with --track-memory");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.status.code(), Some(0), "{log}");
    assert!(
        log.contains("--track-memory needs executed rows; --dry-run only plans"),
        "{log}"
    );
    assert!(!log.contains("=== Pipeline Memory Report ==="), "{log}");
    assert!(
        !dir.path().join("out.csv").exists(),
        "a dry run publishes nothing"
    );
}

#[test]
fn the_streaming_threshold_starts_an_automatic_stream() {
    // `--streaming-threshold-mb` starts an automatic stream without `--enable-streaming`; only
    // its invalid-value rejection was tested, so the threshold path could stop selecting the
    // streaming sink unnoticed.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "n\n1\n2\n3\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n1", "name": "N", "input_source": "original",
                "transformations": [{ "type": "Filter", "column": "",
                    "where_clause": "n > 0", "description": "",
                    "enabled": true, "order": 0 }] }],
        })
        .to_string(),
        "write an auto-stream pipeline",
    );
    let output = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["-p", "p.json", "--streaming-threshold-mb", "0"])
        .output_or_abort("run an automatic stream");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.status.code(), Some(0), "{log}");
    assert!(log.contains("sink=StreamingFile"), "{log}");
    assert!(
        log.contains("Original rows: unknown (streaming reads the input in chunks)"),
        "{log}"
    );
    assert!(
        log.contains("--streaming-threshold-mb starts an automatic stream"),
        "the flag still explains itself without --enable-streaming: {log}"
    );
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the streamed output"),
        "n\n1\n2\n3\n"
    );
}

#[test]
fn a_sink_failure_still_prints_the_memory_report() {
    // `docs/debug_mode.md`: a run that fails after execution still printed the memory report,
    // because the executor builds it. The executor finalizes the tracker before the sink check,
    // so a row-limit refusal must not swallow the report.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "n\n1\n2\n3\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n1", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a sink-limit pipeline",
    );
    let output = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args([
            "-p",
            "p.json",
            "--overwrite",
            "--track-memory",
            "--max-output-rows",
            "1",
        ])
        .output_or_abort("run a pipeline past its row limit");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.status.code(), Some(4), "{log}");
    assert!(
        log.contains("Output row limit exceeded"),
        "the sink refuses the output: {log}"
    );
    assert!(
        log.contains("=== Pipeline Memory Report ==="),
        "the executor's report still prints: {log}"
    );
    assert!(!dir.path().join("out.csv").exists(), "nothing is published");
}

#[test]
fn dry_run_says_profile_and_the_preview_need_rows() {
    // The `--track-memory` dry-run warning is tested above; `--profile` warns the same way,
    // while `--show-data-preview` is refused because a preview without executed rows would
    // print no sample.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "s\nada\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n1", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a dry-run reporting pipeline",
    );
    let run = |flags: &[&str]| {
        let output = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .arg("-p")
            .arg("p.json")
            .arg("--dry-run")
            .args(flags)
            .output_or_abort("dry-run with a reporting flag");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        (output.status.code(), log)
    };

    let (code, log) = run(&["--profile"]);
    assert_eq!(code, Some(0), "{log}");
    assert!(
        log.contains("--profile needs executed rows; --dry-run only plans"),
        "{log}"
    );
    assert!(!log.contains("Column  Type"), "no statistics table: {log}");

    let (code, log) = run(&["--show-data-preview"]);
    assert_eq!(code, Some(3), "{log}");
    assert!(
        log.contains("--show-data-preview needs executed rows; --dry-run only plans"),
        "{log}"
    );
    assert!(
        !dir.path().join("out.csv").exists(),
        "a dry run publishes nothing"
    );
}

#[test]
fn a_streamed_xml_sink_omits_the_count_elements() {
    // `docs/tabular-file-io-support-matrix.md`: a streamed XML sink writes
    // `<metadata><schema>…</schema></metadata>` without the `<column_count>` and `<row_count>`
    // elements the in-memory sink adds.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "n\n1\n2\n");
    let run = |pipeline: &str, output: &str| {
        std::fs::remove_file(dir.path().join(output)).ok();
        let out = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args([
                "-p",
                pipeline,
                "--enable-streaming",
                "--streaming-chunk-size",
                "1",
            ])
            .output_or_abort("run an XML pipeline");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(out.status.success(), "{pipeline}: {log}");
        read_text(&dir.path().join(output), "read the XML output")
    };

    write_text(
        &dir.path().join("in_memory.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "memory.xml",
                    "output_format": "xml" },
            "pipeline": [{ "id": "n1", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write an in-memory XML pipeline",
    );
    let memory = {
        std::fs::remove_file(dir.path().join("memory.xml")).ok();
        let out = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "in_memory.json", "--overwrite"])
            .output_or_abort("run the in-memory XML pipeline");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        read_text(&dir.path().join("memory.xml"), "read the in-memory XML")
    };
    assert!(
        memory.contains("<column_count>1</column_count>")
            && memory.contains("<row_count>2</row_count>"),
        "{memory}"
    );

    write_text(
        &dir.path().join("streamed.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["memory.xml"], "input_format": "xml",
                    "output_file": "streamed.xml", "output_format": "xml" },
            "pipeline": [{ "id": "n1", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a streamed XML pipeline",
    );
    let streamed = run("streamed.json", "streamed.xml");
    assert!(streamed.contains("<schema>"), "{streamed}");
    assert!(
        !streamed.contains("<column_count>") && !streamed.contains("<row_count>"),
        "a streamed XML sink omits the counts: {streamed}"
    );
    assert!(
        streamed.contains("<row><n>1</n></row>") && streamed.contains("<row><n>2</n></row>"),
        "{streamed}"
    );
}

#[test]
fn a_streamed_csv_source_writes_a_string_typed_xml_sink() {
    // `docs/tabular-file-io-support-matrix.md`: a CSV source to a generated XML sink supports
    // source-bounded streaming, and the XML sink declares every column as `String` with numbers
    // in display form.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "n,s\n1,ada\n2.5,bob\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "input_format": "csv",
                    "output_file": "out.xml", "output_format": "xml" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a CSV-to-XML streaming pipeline",
    );

    let run = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["-p", "p.json", "--enable-streaming"])
        .output_or_abort("stream CSV into an XML sink");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(run.status.success(), "{log}");
    assert!(
        !log.contains("did not stream"),
        "a CSV source and XML sink must stream: {log}"
    );
    let xml = read_text(&dir.path().join("out.xml"), "read the streamed XML");
    assert!(
        xml.contains("<column name=\"n\" type=\"String\"/>")
            && xml.contains("<column name=\"s\" type=\"String\"/>"),
        "every generated column is String: {xml}"
    );
    assert!(
        xml.contains("<row><n>1</n><s>ada</s></row>")
            && xml.contains("<row><n>2.5</n><s>bob</s></row>"),
        "{xml}"
    );
}

#[test]
fn parquet_options_apply_only_to_a_parquet_run() {
    // `docs/transformations.md`: `io.parquet_options` is read only when a side is Parquet and
    // otherwise warned about, and an unknown compression variant is refused by the loader.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "n\n1\n");
    let run = |io: serde_json::Value, pipeline: &str| {
        write_text(
            &dir.path().join(pipeline),
            &serde_json::json!({
                "version": "0.1.0",
                "io": io,
                "pipeline": [{ "id": "n1", "name": "N", "input_source": "original",
                               "transformations": [] }],
            })
            .to_string(),
            "write a parquet-options pipeline",
        );
        let out = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", pipeline, "--overwrite"])
            .output_or_abort("run a parquet-options pipeline");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        (out.status.code(), log)
    };

    let (code, log) = run(
        serde_json::json!({
            "input_files": ["in.csv"], "output_file": "out.csv",
            "parquet_options": { "compression": "snappy" },
        }),
        "csv.json",
    );
    assert_eq!(code, Some(0), "{log}");
    assert!(
        log.contains(
            "io.parquet_options is ignored because neither the input nor the output format is Parquet"
        ),
        "{log}"
    );

    let (code, log) = run(
        serde_json::json!({
            "input_files": ["in.csv"], "output_file": "out.parquet",
            "output_format": "parquet",
            "parquet_options": { "compression": "snappy" },
        }),
        "pq.json",
    );
    assert_eq!(code, Some(0), "{log}");
    assert!(dir.path().join("out.parquet").exists(), "{log}");
    assert!(!log.contains("parquet_options is ignored"), "{log}");

    let (code, log) = run(
        serde_json::json!({
            "input_files": ["in.csv"], "output_file": "bad.parquet",
            "output_format": "parquet",
            "parquet_options": { "compression": "nope" },
        }),
        "bad.json",
    );
    assert_eq!(code, Some(3), "{log}");
    assert!(
        log.contains("unknown variant `nope`, expected `snappy` or `uncompressed`"),
        "{log}"
    );
    assert!(!dir.path().join("bad.parquet").exists());
}

#[test]
fn a_legacy_xls_streaming_sink_names_the_replacement() {
    // `docs/tabular-file-io-support-matrix.md`: `.xlsx` supports source-bounded streaming, while
    // a `.xls` sink rejects it. The shared sink admission used to answer with the generic
    // `sink target does not support requested format`.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "n\n1\n");
    let run = |format: &str, file: &str| {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": file,
                        "output_format": format },
                "pipeline": [{ "id": "n1", "name": "N", "input_source": "original",
                               "transformations": [] }],
            })
            .to_string(),
            "write a streaming Excel-sink pipeline",
        );
        std::fs::remove_file(dir.path().join(file)).ok();
        let out = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--enable-streaming"])
            .output_or_abort("stream to an Excel sink");
        (
            out.status.code(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ),
        )
    };

    let (code, log) = run("xls", "out.xls");
    assert_eq!(code, Some(4), "{log}");
    assert!(
        log.contains("Legacy .xls streaming sinks are not supported; use .xlsx"),
        "{log}"
    );
    assert!(!dir.path().join("out.xls").exists());

    let (code, log) = run("xlsx", "out.xlsx");
    assert_eq!(code, Some(0), "{log}");
    assert!(dir.path().join("out.xlsx").exists());
}

#[test]
fn excel_sheet_names_follow_the_matrix_in_both_directions() {
    // `docs/tabular-file-io-support-matrix.md`: `.xlsx` defaults to `Sheet1`, BIFF8 `.xls`
    // defaults to `Data`, `io.excel_sheet_name` names the written sheet in both directions, and
    // an unknown sheet is an error rather than a silent first-sheet read.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "n\n1\n2\n");
    let run = |io: serde_json::Value| {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": io,
                "pipeline": [{ "id": "n1", "name": "N", "input_source": "original",
                               "transformations": [] }],
            })
            .to_string(),
            "write a sheet-name pipeline",
        );
        let out = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run a sheet-name pipeline");
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    };
    let write = |file: &str, format: &str, sheet: Option<&str>| {
        let mut io = serde_json::json!({
            "input_files": ["in.csv"], "output_file": file, "output_format": format,
        });
        if let Some(sheet) = sheet {
            io["excel_sheet_name"] = serde_json::json!(sheet);
        }
        std::fs::remove_file(dir.path().join(file)).ok();
        run(io)
    };
    let read = |file: &str, sheet: &str| {
        std::fs::remove_file(dir.path().join("back.csv")).ok();
        run(serde_json::json!({
            "input_files": [file], "input_format": "excel",
            "output_file": "back.csv", "excel_sheet_name": sheet,
        }))
    };

    for (file, format, sheet, probe) in [
        ("a.xlsx", "xlsx", None, "Sheet1"),
        ("b.xlsx", "xlsx", Some("Data"), "Data"),
        ("c.xls", "xls", None, "Data"),
        ("d.xls", "xls", Some("Named"), "Named"),
    ] {
        let (code, stderr) = write(file, format, sheet);
        assert_eq!(code, Some(0), "{file}: {stderr}");
        let (code, stderr) = read(file, probe);
        assert_eq!(code, Some(0), "{file} as {probe}: {stderr}");
        assert_eq!(
            read_text(&dir.path().join("back.csv"), "read the sheet rows"),
            "n\n1\n2\n",
            "{file} as {probe}"
        );
    }

    for (file, wrong) in [("a.xlsx", "Nope"), ("d.xls", "Data")] {
        let (code, stderr) = read(file, wrong);
        assert_eq!(code, Some(4), "{file} as {wrong}: {stderr}");
        assert!(
            stderr.contains(&format!("'{wrong}'")),
            "{file}: the error names the sheet: {stderr}"
        );
    }
}

#[test]
fn the_row_summary_claims_a_reduction_only_when_rows_dropped() {
    // A pass-through run and a cross join both leave more rows than they started with, so the
    // summary must not print "Transformations reduced rows by …"; only the filter case does.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id\n1\n2\n3\n");
    let run = |nodes: serde_json::Value, out: &str| {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": out },
                "pipeline": nodes,
            })
            .to_string(),
            "write a row-count pipeline",
        );
        std::fs::remove_file(dir.path().join(out)).ok();
        let out = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run a row-count pipeline");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(out.status.success(), "{log}");
        log
    };

    let passthrough = run(
        serde_json::json!([{ "id": "n", "name": "N", "input_source": "original",
                             "transformations": [] }]),
        "pass.csv",
    );
    assert!(
        !passthrough.contains("Transformations reduced rows by"),
        "{passthrough}"
    );

    let cross = run(
        serde_json::json!([
            { "id": "r", "name": "R", "input_source": "original", "transformations": [] },
            { "id": "j", "name": "J", "input_source": "original", "join_source": "r",
              "transformations": [{
                  "type": "Join", "column": "*", "description": "", "enabled": true,
                  "params": { "join_type": "cross" }, "order": 0,
              }] },
        ]),
        "cross.csv",
    );
    assert!(cross.contains("Final rows: 9"), "{cross}");
    assert!(
        !cross.contains("Transformations reduced rows by"),
        "a row-increasing join is not a reduction: {cross}"
    );
}

#[test]
fn remove_column_refuses_only_names_the_input_lacks() {
    // A default run reads only the columns a pipeline keeps, so `RemoveColumn` saw every
    // column it removed as missing: it warned about each one, and renaming a column before
    // removing it failed. A misspelled name only warned and left its column in the output.
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "id,notes,score\n1,a,2\n");
    let run = |removed: &str| {
        let out_csv = dir.path().join("out.csv");
        if out_csv.exists() {
            must_ok(std::fs::remove_file(&out_csv), "remove previous output");
        }
        let ncl = dir.path().join("remove.ncl");
        write_text(
            &ncl,
            &format!(
                r#"{{
  version = "0.1.0",
  io = {{ input_files = ["{input}"], output_file = "{output}" }},
  pipeline = [{{
    id = "n1", name = "N", input_source = "original",
    transformations = [
      {{ type = "RenameColumn", column = "notes", params = {{ new_name = "memo" }}, index = 0 }},
      {{ type = "RemoveColumn", column = "*", params = {{ columns = "{removed}" }}, index = 1 }},
    ],
  }}],
}}"#,
                input = csv.utf8_or_abort("convert test path to UTF-8"),
                output = out_csv.utf8_or_abort("convert test path to UTF-8"),
            ),
            "write pipeline that renames and removes columns",
        );
        let output = cli()
            .env_remove("RUST_LOG")
            .args(["-p", ncl.utf8_or_abort("convert test path to UTF-8")])
            .output_or_abort("run pipeline that renames and removes columns");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let published = out_csv.exists().then(|| read_text(&out_csv, "read output"));
        (output.status.code(), log, published)
    };

    let (code, log, published) = run("memo, score");
    assert_eq!(code, Some(0), "{log}");
    assert_eq!(published.as_deref(), Some("id\n1\n"));
    assert!(!log.contains("does not exist"), "{log}");

    let (code, log, published) = run("memo, scroe");
    assert_eq!(code, Some(4), "{log}");
    assert!(
        log.contains("RemoveColumn: column 'scroe' does not exist; columns: id, score"),
        "{log}"
    );
    assert_eq!(published, None, "a refused removal publishes nothing");
}

#[test]
fn column_type_failures_name_the_conversion_to_run_first() {
    // The CSV reader loads dates as text and digit-only IDs as integers, so `ExtractYear` on a
    // date column and `PadLeft` on an ID column failed with only the engine's dtype message.
    // ExtractYear names the conversion itself; the others are covered by the CLI's Hint line.
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "id,day\n7,2024-01-15\n");
    let out_csv = dir.path().join("out.csv");
    for (transformation, expected) in [
        (
            r#"{ "type" = "ExtractYear", column = "day", description = "year", enabled = true, index = 0 }"#,
            "ExtractYear needs a date or datetime column, but column 'day' holds String; convert it first with ParseDate",
        ),
        (
            r#"{ "type" = "AddDays", column = "day", description = "later", enabled = true, index = 0, params = { days = "5" } }"#,
            "AddDays needs a date or datetime column, but column 'day' holds String; convert it first with ParseDate",
        ),
        (
            r#"{ "type" = "SubtractDays", column = "day", description = "earlier", enabled = true, index = 0, params = { days = "5" } }"#,
            "SubtractDays needs a date or datetime column, but column 'day' holds String; convert it first with ParseDate",
        ),
        (
            r#"{ "type" = "PadLeft", column = "id", description = "pad", enabled = true, index = 0, params = { length = "5", fill_char = "0" } }"#,
            "Hint: the column is not text; convert it first with ToString",
        ),
    ] {
        let ncl = dir.path().join("typed.ncl");
        write_text(
            &ncl,
            &format!(
                r#"{{
  version = "0.1.0",
  io = {{ input_files = ["{input}"], output_file = "{output}" }},
  pipeline = [{{ id = "n1", name = "N", input_source = "original", transformations = [{transformation}] }}],
}}"#,
                input = csv.utf8_or_abort("convert test path to UTF-8"),
                output = out_csv.utf8_or_abort("convert test path to UTF-8"),
            ),
            "write pipeline with a column-type mismatch",
        );
        let output = cli()
            .args(["-p", ncl.utf8_or_abort("convert test path to UTF-8")])
            .output_or_abort("run a pipeline with a column-type mismatch");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(4), "{stderr}");
        assert!(stderr.contains(expected), "{stderr}");
        assert!(!out_csv.exists(), "a failed run publishes nothing");
    }
}

#[test]
fn a_parquet_row_group_above_the_chunk_budget_is_refused_until_the_chunk_grows() {
    // `docs/polars-engine-policy.md`: source-bounded Parquet rejects a row group above the
    // configured chunk-row budget (default 10,000) and names the flag that raises it.
    let dir = temp_dir();
    let mut csv = String::from("n\n");
    for row in 0..20_000 {
        csv.push_str(&format!("{row}\n"));
    }
    create_csv(dir.path(), "big.csv", &csv);
    write_text(
        &dir.path().join("to_parquet.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": {
                "input_files": ["big.csv"],
                "output_file": "big.parquet",
                "output_format": "parquet",
            },
            "pipeline": [{ "id": "a", "name": "A", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a pipeline that materializes one large row group",
    );
    let written = cli()
        .current_dir(dir.path())
        .args(["-p", "to_parquet.json", "--overwrite"])
        .output_or_abort("write the large parquet fixture");
    assert!(
        written.status.success(),
        "{}",
        String::from_utf8_lossy(&written.stderr)
    );

    write_text(
        &dir.path().join("parquet_to_parquet.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": {
                "input_files": ["big.parquet"],
                "input_format": "parquet",
                "output_file": "out.parquet",
                "output_format": "parquet",
            },
            "pipeline": [{ "id": "a", "name": "A", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a parquet-to-parquet pipeline",
    );

    let refused = cli()
        .current_dir(dir.path())
        .args(["-p", "parquet_to_parquet.json", "--enable-streaming"])
        .output_or_abort("stream a row group above the chunk budget");
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert_eq!(refused.status.code(), Some(4), "{stderr}");
    assert!(
        stderr.contains(
            "Parquet row group 0 has 20000 rows, exceeding the streaming chunk size 10000"
        ) && stderr.contains("--streaming-chunk-size"),
        "{stderr}"
    );
    assert!(
        !dir.path().join("out.parquet").exists(),
        "a refused stream publishes nothing"
    );

    let raised = cli()
        .current_dir(dir.path())
        .args([
            "-p",
            "parquet_to_parquet.json",
            "--enable-streaming",
            "--streaming-chunk-size",
            "25000",
        ])
        .output_or_abort("stream with a chunk size that admits the group");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&raised.stdout),
        String::from_utf8_lossy(&raised.stderr)
    );
    assert!(raised.status.success(), "{log}");
    assert!(
        dir.path().join("out.parquet").exists(),
        "the raised chunk size admits the group"
    );
}

#[test]
fn type_inference_nulls_unparseable_text_and_to_date_stays_strict() {
    // `docs/transformations.md` promises both: `--enable-type-inference` turns text that is not
    // numeric into empty cells and the run succeeds, while `ToDate` fails and names the values.
    let dir = temp_dir();
    create_csv(dir.path(), "mixed.csv", "n\n1\ntwo\n3\n");
    write_text(
        &dir.path().join("mixed.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["mixed.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "a", "name": "A", "input_source": "original",
                           "transformations": [{
                               "type": "Add", "column": "n", "description": "",
                               "enabled": true, "params": { "value": "10" }, "order": 0,
                           }] }],
        })
        .to_string(),
        "write an arithmetic pipeline over mixed text",
    );

    let strict = cli()
        .current_dir(dir.path())
        .args(["-p", "mixed.json", "--overwrite"])
        .output_or_abort("run arithmetic over mixed text");
    let stderr = String::from_utf8_lossy(&strict.stderr);
    assert_eq!(strict.status.code(), Some(4), "{stderr}");
    assert!(
        stderr.contains("conversion from `str` to `f64` failed") && stderr.contains("\"two\""),
        "{stderr}"
    );

    let inferred = cli()
        .current_dir(dir.path())
        .args(["-p", "mixed.json", "--enable-type-inference", "--overwrite"])
        .output_or_abort("run arithmetic with type inference");
    assert!(
        inferred.status.success(),
        "{}",
        String::from_utf8_lossy(&inferred.stderr)
    );
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the inferred output"),
        "n\n11.0\n\n13.0\n",
        "text that is not numeric becomes an empty cell"
    );

    create_csv(dir.path(), "dates.csv", "d\n2026-01-02\nnot-a-date\n");
    write_text(
        &dir.path().join("dates.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["dates.csv"], "output_file": "dates_out.csv" },
            "pipeline": [{ "id": "a", "name": "A", "input_source": "original",
                           "transformations": [{
                               "type": "ToDate", "column": "d", "description": "",
                               "enabled": true, "params": { "format": "%Y-%m-%d" }, "order": 0,
                           }] }],
        })
        .to_string(),
        "write a strict date pipeline",
    );
    let dates = cli()
        .current_dir(dir.path())
        .args(["-p", "dates.json", "--overwrite"])
        .output_or_abort("run the strict date pipeline");
    let stderr = String::from_utf8_lossy(&dates.stderr);
    assert_eq!(dates.status.code(), Some(4), "{stderr}");
    assert!(
        stderr.contains("conversion from `str` to `date` failed") && stderr.contains("not-a-date"),
        "{stderr}"
    );
    assert!(
        !dir.path().join("dates_out.csv").exists(),
        "a strict conversion failure publishes nothing"
    );
}

#[test]
fn a_streamed_run_applies_the_memory_budget_per_chunk() {
    // The budget bounds the largest materialized frame; a streamed run holds one chunk at a
    // time, so a budget that fails in memory succeeds over the same input.
    let dir = temp_dir();
    let mut csv = String::from("n,s\n");
    for row in 0..20_000 {
        csv.push_str(&format!("{row},payload-{row}-{}\n", "x".repeat(40)));
    }
    create_csv(dir.path(), "in.csv", &csv);
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "a", "name": "A", "input_source": "original",
                           "transformations": [{
                               "type": "UpperCase", "column": "s", "description": "",
                               "enabled": true, "params": {}, "order": 0,
                           }] }],
        })
        .to_string(),
        "write a pipeline larger than the budget",
    );

    let in_memory = cli()
        .current_dir(dir.path())
        .args([
            "-p",
            "p.json",
            "--enable-memory-budget",
            "--memory-budget-mb",
            "1",
        ])
        .output_or_abort("run over budget in memory");
    let stderr = String::from_utf8_lossy(&in_memory.stderr);
    assert_eq!(in_memory.status.code(), Some(4), "{stderr}");
    assert!(stderr.contains("Memory budget exceeded:"), "{stderr}");
    assert!(
        !dir.path().join("out.csv").exists(),
        "an over-budget run publishes nothing"
    );

    let streamed = cli()
        .current_dir(dir.path())
        .args([
            "-p",
            "p.json",
            "--enable-streaming",
            "--streaming-chunk-size",
            "2000",
            "--enable-memory-budget",
            "--memory-budget-mb",
            "1",
        ])
        .output_or_abort("run over budget with streaming");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&streamed.stdout),
        String::from_utf8_lossy(&streamed.stderr)
    );
    assert!(streamed.status.success(), "{log}");
    let published = read_text(&dir.path().join("out.csv"), "read the streamed output");
    assert_eq!(
        published.lines().count(),
        20_001,
        "every row is published chunk by chunk"
    );

    // The same budget applies to each chunk: a chunk over the budget fails the streamed run
    // before the sink publishes.
    std::fs::remove_file(dir.path().join("out.csv")).ok();
    let over_budget_chunk = cli()
        .current_dir(dir.path())
        .args([
            "-p",
            "p.json",
            "--enable-streaming",
            "--streaming-chunk-size",
            "20000",
            "--enable-memory-budget",
            "--memory-budget-mb",
            "1",
        ])
        .output_or_abort("stream a chunk over the budget");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&over_budget_chunk.stdout),
        String::from_utf8_lossy(&over_budget_chunk.stderr)
    );
    assert_eq!(over_budget_chunk.status.code(), Some(4), "{log}");
    assert!(log.contains("Memory budget exceeded:"), "{log}");
    assert!(
        !dir.path().join("out.csv").exists(),
        "an over-budget chunk publishes nothing"
    );
}

#[test]
fn a_streamed_parallel_request_runs_its_chunks_sequentially() {
    // `docs/PARALLEL_EXECUTION.md`: a streaming request runs sequentially, and the outer plan is
    // downgraded. The per-chunk plan kept the parallel config, so the orchestrator line said
    // `scheduler=Parallel` while the plan line promised sequential scheduling.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "a,b,c\nx,y,z\n");
    let step = |id: &str, column: &str| {
        serde_json::json!({
            "id": id, "name": id, "input_source": "original",
            "transformations": [{
                "type": "UpperCase", "column": column, "description": "",
                "enabled": true, "params": {}, "order": 0,
            }],
        })
    };
    write_text(
        &dir.path().join("branches.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [step("n1", "a"), step("n2", "b"), step("n3", "c")],
        })
        .to_string(),
        "write three parallel branches",
    );

    let run = |extra: &[&str]| {
        std::fs::remove_file(dir.path().join("out.csv")).ok();
        let mut args = vec!["-p", "branches.json"];
        args.extend_from_slice(extra);
        let out = cli()
            .current_dir(dir.path())
            .env_remove("RUST_LOG")
            .args(&args)
            .output_or_abort("run three branches");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(out.status.success(), "{args:?}: {log}");
        log
    };

    let streamed = run(&[
        "--enable-streaming",
        "--enable-parallel",
        "--parallel-threads",
        "4",
    ]);
    assert!(
        streamed.contains(
            "Execution plan downgraded to scheduler=Sequential, sink=StreamingFile: \
             streaming requests run with sequential scheduling"
        ),
        "{streamed}"
    );
    assert!(
        streamed.contains("scheduler=Sequential"),
        "the chunk plan must be sequential too: {streamed}"
    );
    assert!(
        !streamed.contains("scheduler=Parallel"),
        "no plan may run parallel for a streaming request: {streamed}"
    );

    let parallel = run(&[
        "--overwrite",
        "--enable-parallel",
        "--parallel-threads",
        "4",
    ]);
    assert!(
        parallel.contains("scheduler=Parallel"),
        "the control run must select the parallel scheduler: {parallel}"
    );
}

#[test]
fn audit_receipt_plan_records_the_effective_scheduler_and_streaming_mode() {
    // `docs/operator-audit-receipts.md`: the receipt's plan block describes the run. The streamed
    // parallel request is downgraded to sequential, and its chunk plans must match.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "a,b,c\nx,y,z\n");
    let step = |id: &str, column: &str| {
        serde_json::json!({
            "id": id, "name": id, "input_source": "original",
            "transformations": [{
                "type": "UpperCase", "column": column, "description": "",
                "enabled": true, "params": {}, "order": 0,
            }],
        })
    };
    write_text(
        &dir.path().join("branches.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [step("n1", "a"), step("n2", "b"), step("n3", "c")],
        })
        .to_string(),
        "write three parallel branches",
    );
    let run = |receipt: &str, extra: &[&str]| {
        std::fs::remove_file(dir.path().join("out.csv")).ok();
        std::fs::remove_file(dir.path().join(receipt)).ok();
        let mut args = vec![
            "-p",
            "branches.json",
            "--audit-receipt",
            receipt,
            "--execution-timestamp",
            "2026-05-05T00:00:00Z",
        ];
        args.extend_from_slice(extra);
        let out = cli()
            .current_dir(dir.path())
            .env_remove("RUST_LOG")
            .args(&args)
            .output_or_abort("run three branches");
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let document: serde_json::Value = serde_json::from_str(&read_text(
            &dir.path().join(receipt),
            "read the execution receipt",
        ))
        .expect("the receipt is JSON");
        document["plan"].clone()
    };

    let streamed = run(
        "streamed.json",
        &[
            "--enable-streaming",
            "--enable-parallel",
            "--parallel-threads",
            "4",
        ],
    );
    assert_eq!(streamed["scheduler"], "sequential", "{streamed}");
    assert_eq!(streamed["streaming_mode"], "source_bounded", "{streamed}");

    let parallel = run("parallel.json", &["--overwrite", "--enable-parallel"]);
    assert_eq!(parallel["scheduler"], "parallel", "{parallel}");
    assert_eq!(parallel["streaming_mode"], "memory", "{parallel}");
}

#[test]
fn the_parallel_scheduler_publishes_the_sequential_bytes() {
    // `--enable-parallel` changes the scheduler only; nothing compared its output with a
    // sequential run, and the plan line is the only visible signal that it was selected.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "a,b,c\nx,y,z\np,q,r\n");
    let step = |id: &str, source: &str, column: &str| {
        serde_json::json!({
            "id": id, "name": id, "input_source": source,
            "transformations": [{
                "type": "UpperCase", "column": column, "description": "",
                "enabled": true, "params": {}, "order": 0,
            }],
        })
    };
    write_text(
        &dir.path().join("chain.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [
                step("n1", "original", "a"),
                step("n2", "n1", "b"),
                step("n3", "n2", "c"),
            ],
        })
        .to_string(),
        "write a three-node chain",
    );

    let run = |extra: &[&str]| {
        std::fs::remove_file(dir.path().join("out.csv")).ok();
        let mut args = vec!["-p", "chain.json", "--overwrite"];
        args.extend_from_slice(extra);
        let out = cli()
            .current_dir(dir.path())
            .args(&args)
            .output_or_abort("run the chain");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(out.status.success(), "{args:?}: {log}");
        (
            log,
            read_text(&dir.path().join("out.csv"), "read the chain output"),
        )
    };

    let (sequential_log, sequential) = run(&[]);
    assert!(
        sequential_log.contains("scheduler=Sequential"),
        "{sequential_log}"
    );
    let (parallel_log, parallel) = run(&["--enable-parallel"]);
    assert!(
        parallel_log.contains("scheduler=Parallel"),
        "{parallel_log}"
    );
    let (_, threads) = run(&["--enable-parallel", "--parallel-threads", "2"]);
    assert_eq!(
        parallel, sequential,
        "a parallel run publishes the same bytes"
    );
    assert_eq!(
        threads, sequential,
        "the thread count does not change the bytes"
    );

    let refused = cli()
        .current_dir(dir.path())
        .args([
            "-p",
            "chain.json",
            "--enable-parallel",
            "--parallel-threads",
            "0",
        ])
        .output_or_abort("run with zero threads");
    assert_eq!(refused.status.code(), Some(3));
    assert!(
        String::from_utf8_lossy(&refused.stderr)
            .contains("parallel max_threads must be greater than zero"),
        "{}",
        String::from_utf8_lossy(&refused.stderr)
    );
}

#[test]
fn option_values_that_do_not_parse_are_refused_instead_of_ignored() {
    // Each of these used to print a warning and run without the option: no output limit, no
    // memory budget, the wall clock instead of the requested replay time, and a chunk size
    // truncated to its low 32 bits.
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name\na\n");
    let out_csv = dir.path().join("out.csv");
    let ncl = create_pipeline(dir.path(), &csv, &out_csv);
    let cases: [(&[&str], &str); 9] = [
        (
            &["--max-output-rows", "abc"],
            "Invalid --max-output-rows value 'abc'",
        ),
        (
            &["--max-output-rows", "0"],
            "Invalid --max-output-rows value '0': must be greater than zero",
        ),
        (
            &["--enable-memory-budget", "--memory-budget-mb", "1.5"],
            "Invalid --memory-budget-mb value '1.5'",
        ),
        (
            &["--parallel-threads", "two"],
            "Invalid --parallel-threads value 'two'",
        ),
        (
            &["--streaming-threshold-mb", "big"],
            "Invalid --streaming-threshold-mb value 'big'",
        ),
        (
            &["--enable-streaming", "--streaming-chunk-size", "many"],
            "Invalid --streaming-chunk-size value 'many'",
        ),
        (
            &["--enable-streaming", "--streaming-chunk-size", "4294967297"],
            "Invalid --streaming-chunk-size value '4294967297': at most 4294967295 rows",
        ),
        (
            &[
                "--enable-memory-budget",
                "--memory-budget-mb",
                "18446744073709551615",
            ],
            "cannot be represented as bytes",
        ),
        (
            &["--execution-timestamp", "yesterday"],
            "Invalid --execution-timestamp value 'yesterday'",
        ),
    ];

    for (args, expected) in cases {
        let output = cli()
            .args([
                "-p",
                ncl.utf8_or_abort("convert test path to UTF-8"),
                "-i",
                csv.utf8_or_abort("convert test path to UTF-8"),
                "-o",
                out_csv.utf8_or_abort("convert test path to UTF-8"),
            ])
            .args(args)
            .output_or_abort("run pipeline with an unparsable option value");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(3), "{args:?}: {stderr}");
        assert!(stderr.contains(expected), "{args:?}: {stderr}");
        assert!(
            !out_csv.exists(),
            "{args:?}: a refused run publishes nothing"
        );
    }

    let valid = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out_csv.utf8_or_abort("convert test path to UTF-8"),
            "--max-output-rows",
            "1",
            "--execution-timestamp",
            "2024-01-01T00:00:00Z",
        ])
        .output_or_abort("run pipeline with valid option values");
    assert!(
        valid.status.success(),
        "valid option values still run: {}",
        String::from_utf8_lossy(&valid.stderr)
    );
}

#[test]
fn a_rust_log_value_that_does_not_parse_is_ignored() {
    // `docs/debug_mode.md`: "A `RUST_LOG` value that does not parse is ignored." The run must
    // still publish and keep its default console level instead of failing on the filter.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "s\nab\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n1", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a pass-through pipeline",
    );

    // These fail `EnvFilter` parsing outright. A value such as `not a filter` parses as a target
    // directive (and may silence unrelated targets), so it is not part of this rule.
    for value in ["debug=x", "=foo", "trace,,", "info,garbage=???"] {
        std::fs::remove_file(dir.path().join("out.csv")).ok();
        let run = cli()
            .current_dir(dir.path())
            .env("RUST_LOG", value)
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run with a malformed RUST_LOG");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        );
        assert!(run.status.success(), "{value:?}: {log}");
        assert!(
            dir.path().join("out.csv").exists(),
            "{value:?}: the run publishes its output"
        );
        assert!(
            log.contains("[FAST]"),
            "{value:?}: the direct banner still prints: {log}"
        );
        // The fallback level is `info`, so the pipeline summary still reaches the console.
        assert!(
            log.contains("Pipeline loaded with 1 nodes"),
            "{value:?}: the default console level applies: {log}"
        );
    }
}

#[test]
fn rust_log_filters_the_console_log_when_no_log_file_is_requested() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name\na\nb\n");
    let out_csv = dir.path().join("out.csv");
    let ncl = create_pipeline(dir.path(), &csv, &out_csv);
    let run = |rust_log: Option<&str>| {
        let mut command = cli();
        command.args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out_csv.utf8_or_abort("convert test path to UTF-8"),
            "--overwrite",
        ]);
        match rust_log {
            Some(directives) => command.env("RUST_LOG", directives),
            None => command.env_remove("RUST_LOG"),
        };
        let output = command.output_or_abort("run pipeline with a console log filter");
        assert!(
            output.status.success(),
            "the run succeeds: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    };

    let default = run(None);
    assert!(
        default.contains("Pipeline loaded with"),
        "without RUST_LOG the console shows info events: {default}"
    );

    let quiet = run(Some("warn"));
    assert!(
        !quiet.contains("Pipeline loaded with"),
        "RUST_LOG=warn hides info events on the console: {quiet}"
    );
    assert!(
        quiet.contains("Pipeline executed successfully"),
        "the result line is not a log event, so the filter keeps it: {quiet}"
    );
}

#[test]
fn help_examples_and_hints_name_the_installed_binary() {
    // `cli` is not an installed binary, so an example or hint that starts with it cannot be pasted.
    for subcommand in [
        "list-transformations",
        "contracts",
        "schema-discovery",
        "new",
        "convert",
    ] {
        let help = cli()
            .args([subcommand, "--help"])
            .output_or_abort("print subcommand help");
        let text = String::from_utf8_lossy(&help.stdout);
        let bare = text
            .lines()
            .find(|line| line.trim_start().starts_with("cli ") || line.contains("| cli "));
        assert!(
            bare.is_none(),
            "{subcommand} help gives an example for the nonexistent `cli` binary: {bare:?}"
        );
    }

    let unknown = cli()
        .args(["contracts", "NoSuchTransformation"])
        .output_or_abort("ask for an unknown contract");
    let stderr = String::from_utf8_lossy(&unknown.stderr);
    assert!(
        stderr.contains("'seaglass-cli list-transformations'"),
        "the unknown-contract hint names the real command: {stderr}"
    );

    // A JSON pipeline reaches the shared registry's message, not the Nickel contract one.
    let dir = temp_dir();
    let ncl = dir.path().join("p.ncl");
    let json = dir.path().join("p.json");
    let created = cli()
        .args([
            "new",
            "--output",
            ncl.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("create a starter pipeline");
    assert!(
        created.status.success(),
        "new succeeds: {}",
        String::from_utf8_lossy(&created.stderr)
    );
    let converted = cli()
        .args([
            "convert",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            json.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("convert the starter pipeline to JSON");
    assert!(
        converted.status.success(),
        "convert succeeds: {}",
        String::from_utf8_lossy(&converted.stderr)
    );
    let mistyped =
        read_text(&json, "read converted pipeline").replace("\"Trim\"", "\"NoSuchType\"");
    write_text(
        &json,
        &mistyped,
        "write pipeline with an unknown transformation type",
    );
    let validated = cli()
        .args([
            "validate",
            "-p",
            json.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("validate the pipeline with an unknown transformation type");
    let stderr = String::from_utf8_lossy(&validated.stderr);
    assert!(
        stderr.contains("Unknown transformation type 'NoSuchType'"),
        "the JSON path reports the unknown type: {stderr}"
    );
    assert!(
        stderr.contains("'seaglass-cli list-transformations'"),
        "the registry hint names the real command: {stderr}"
    );
}

#[test]
fn oversized_json_input_reports_its_size_limit_instead_of_a_withheld_diagnostic() {
    let dir = temp_dir();
    // One row whose value alone passes the 64 MiB whole-file read limit.
    let json = format!("[{{\"note\":\"{}\"}}]", "x".repeat(65 * 1024 * 1024));
    must_ok(
        std::fs::write(dir.path().join("big.json"), json),
        "write oversized JSON fixture",
    );
    let ncl = dir.path().join("pass.ncl");
    write_text(
        &ncl,
        r#"{
            version = "0.1.0",
            io = { input_files = ["big.json"], output_file = "out.csv", input_format = "json", output_format = "csv" },
            pipeline = [{ id = "n1", name = "Pass", input_source = "original", transformations = [] }],
        }"#,
        "write pass-through pipeline",
    );
    let big = dir.path().join("big.json");
    let out = dir.path().join("out.csv");

    let refused = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            big.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("read an oversized JSON file");

    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(
        stderr.contains("Whole-file read limit exceeded for 'big.json': "),
        "{stderr}"
    );
    assert!(stderr.contains("> 67108864 bytes"), "{stderr}");
    assert!(stderr.contains("convert a large input to CSV"), "{stderr}");
    assert!(!stderr.contains("withheld"), "{stderr}");
    assert!(!out.exists(), "a refused read must not publish output");
}

#[test]
fn missing_column_error_names_the_valid_columns_without_the_polars_plan_dump() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "id,name\n1,a\n");
    let out_csv = dir.path().join("out.csv");
    let ncl = dir.path().join("typo.ncl");
    write_text(
        &ncl,
        r#"{
            version = "0.1.0",
            io = { input_files = ["in.csv"], output_file = "out.csv", input_format = "csv", output_format = "csv" },
            pipeline = [{ id = "n1", name = "Typo", input_source = "original", transformations = [
                { "type" = "Trim", column = "nope", description = "t", enabled = true, index = 0 },
            ] }],
        }"#,
        "write pipeline naming a missing column",
    );

    let refused = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out_csv.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run a pipeline that names a missing column");

    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(
        stderr.contains("unable to find column \"nope\"; valid columns: [\"id\", \"name\"]"),
        "{stderr}"
    );
    assert!(!stderr.contains("Resolved plan"), "{stderr}");
    assert!(!stderr.contains("with_columns"), "{stderr}");
}

#[test]
fn validation_on_a_missing_column_reports_the_cause_without_the_polars_plan_dump() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "id,name\n1,a\n");
    let out_csv = dir.path().join("out.csv");
    let report = dir.path().join("report.txt");
    let ncl = dir.path().join("rule.ncl");
    write_text(
        &ncl,
        r#"let V = import "validations.ncl" in
        {
            version = "0.1.0",
            io = { input_files = ["in.csv"], output_file = "out.csv", input_format = "csv", output_format = "csv" },
            pipeline = [{ id = "n1", name = "Rule", input_source = "original",
                transformations = [{ "type" = "Trim", column = "name", description = "t", enabled = true, index = 0 }],
                validations = V.with_indices [V.in_range "missing_col" 0 10 "range"] }],
        }"#,
        "write pipeline with a rule on a missing column",
    );

    let run = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out_csv.utf8_or_abort("convert test path to UTF-8"),
            "--validation-report",
            report.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run a pipeline whose rule names a missing column");

    assert!(
        run.status.success(),
        "a collect-mode rule failure does not fail the run: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    let findings = read_text(&report, "read validation report");
    assert!(
        findings.contains("unable to find column \\\"missing_col\\\""),
        "{findings}"
    );
    assert!(!findings.contains("Resolved plan"), "{findings}");
    assert!(!findings.contains("with_columns"), "{findings}");
}

#[test]
fn csv_value_after_the_type_sample_widens_its_column_instead_of_failing_the_load() {
    let dir = temp_dir();
    let rows: Vec<String> = (0..150).map(|row| format!("{row},{row}")).collect();
    let text = format!("id,reading\n{}\n150,n/a\n151,?\n", rows.join("\n"));
    let csv = dir.path().join("in.csv");
    write_text(&csv, &text, "write CSV fixture");
    let ncl = dir.path().join("pass.ncl");
    write_text(
        &ncl,
        r#"{
            version = "0.1.0",
            io = { input_files = ["in.csv"], output_file = "out.csv", input_format = "csv", output_format = "csv" },
            pipeline = [{ id = "n1", name = "Pass", input_source = "original", transformations = [] }],
        }"#,
        "write pass-through pipeline",
    );
    let out = dir.path().join("out.csv");
    let args = [
        "-p",
        ncl.utf8_or_abort("convert test path to UTF-8"),
        "-i",
        csv.utf8_or_abort("convert test path to UTF-8"),
        "-o",
        out.utf8_or_abort("convert test path to UTF-8"),
    ];

    let loaded = cli()
        .args(args)
        .output_or_abort("load a CSV with text after the type sample");
    assert!(
        loaded.status.success(),
        "a late text value must widen its column, not fail the load: {}",
        String::from_utf8_lossy(&loaded.stderr)
    );
    assert_eq!(read_text(&out, "read the pass-through output"), text);

    must_ok(std::fs::remove_file(&out), "clear the published output");
    let streamed = cli()
        .args(args)
        .arg("--enable-streaming")
        .output_or_abort("stream the same CSV");
    let stderr = String::from_utf8_lossy(&streamed.stderr);
    assert!(
        !streamed.status.success(),
        "source-bounded streaming pins the sampled types: {stderr}"
    );
    assert!(
        stderr.contains("rerun without --enable-streaming"),
        "the failure names the remedy: {stderr}"
    );
    assert!(!out.exists(), "a failed stream must not publish output");
}

#[test]
fn zero_padded_identifiers_keep_their_leading_zeros_through_a_pass_through() {
    let dir = temp_dir();
    let text = "zip,qty\n01234,5\n90210,10\n00501,0\n";
    let csv = dir.path().join("in.csv");
    write_text(&csv, text, "write CSV fixture");
    let ncl = dir.path().join("pass.ncl");
    write_text(
        &ncl,
        r#"{
            version = "0.1.0",
            io = { input_files = ["in.csv"], output_file = "out.csv", input_format = "csv", output_format = "csv" },
            pipeline = [{ id = "n1", name = "Pass", input_source = "original", transformations = [] }],
        }"#,
        "write pass-through pipeline",
    );
    let out = dir.path().join("out.csv");
    let args = [
        "-p",
        ncl.utf8_or_abort("convert test path to UTF-8"),
        "-i",
        csv.utf8_or_abort("convert test path to UTF-8"),
        "-o",
        out.utf8_or_abort("convert test path to UTF-8"),
    ];

    for extra in [&[][..], &["--enable-streaming"][..]] {
        let run = cli()
            .args(args)
            .args(extra)
            .output_or_abort("pass zero-padded identifiers through");

        assert!(
            run.status.success(),
            "{extra:?}: {}",
            String::from_utf8_lossy(&run.stderr)
        );
        assert_eq!(
            read_text(&out, "read the pass-through output"),
            text,
            "leading zeros must survive ({extra:?})"
        );
        must_ok(std::fs::remove_file(&out), "clear the published output");
    }
}

#[test]
fn non_finite_floats_become_json_nulls() {
    // `docs/tabular-file-io-support-matrix.md`: JSON has no `NaN`/`inf` number, so the sink
    // writes `null`; the CSV sink keeps the literal.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "f\nNaN\ninf\n-inf\n1.5\n");
    write_text(
        &dir.path().join("floats.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "floats.ndjson",
                    "output_format": "json" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a non-finite float pipeline",
    );
    let run = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["-p", "floats.json", "--overwrite"])
        .output_or_abort("write non-finite floats as JSON");
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(
        read_text(&dir.path().join("floats.ndjson"), "read the JSON output"),
        "{\"f\":null}\n{\"f\":null}\n{\"f\":null}\n{\"f\":1.5}\n"
    );

    write_text(
        &dir.path().join("csv.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "floats.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a CSV float pipeline",
    );
    let csv = cli()
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["-p", "csv.json", "--overwrite"])
        .output_or_abort("write non-finite floats as CSV");
    assert!(
        csv.status.success(),
        "{}",
        String::from_utf8_lossy(&csv.stderr)
    );
    assert_eq!(
        read_text(&dir.path().join("floats.csv"), "read the CSV output"),
        "f\nNaN\ninf\n-inf\n1.5\n"
    );
}

#[test]
fn json_values_after_the_first_records_are_neither_dropped_nor_truncated() {
    let dir = temp_dir();
    let first_rows = vec![r#"{"a":1}"#; 150].join("\n");
    let json = dir.path().join("in.ndjson");
    write_text(
        &json,
        &format!("{first_rows}\n{{\"a\":2.5,\"late\":\"x\"}}\n"),
        "write NDJSON fixture",
    );
    let ncl = dir.path().join("pass.ncl");
    write_text(
        &ncl,
        r#"{
            version = "0.1.0",
            io = { input_files = ["in.ndjson"], output_file = "out.csv", input_format = "json", output_format = "csv" },
            pipeline = [{ id = "n1", name = "Pass", input_source = "original", transformations = [] }],
        }"#,
        "write pass-through pipeline",
    );
    let out = dir.path().join("out.csv");

    let run = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            json.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("read NDJSON with late values");

    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let csv = read_text(&out, "read the pass-through output");
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(
        lines.first(),
        Some(&"a,late"),
        "the late key keeps its column"
    );
    assert_eq!(
        lines.last(),
        Some(&"2.5,x"),
        "the late fraction is not truncated"
    );
    assert_eq!(lines.len(), 152, "header plus every record");
}

#[test]
fn a_run_verb_or_bare_pipeline_file_points_at_dash_p() {
    for (args, expected) in [
        (vec!["run", "pipeline.ncl"], "-p <PIPELINE>"),
        (vec!["pipeline.ncl"], "-p pipeline.ncl"),
    ] {
        let out = cli()
            .args(&args)
            .output_or_abort("run with a misplaced pipeline argument");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(3), "{stderr}");
        assert!(
            stderr.contains(&format!(
                "tip: run a pipeline by passing its file with -p: seaglass-cli {expected}"
            )),
            "{stderr}"
        );
    }
    let typo = cli()
        .args(["valdate"])
        .output_or_abort("run with a mistyped subcommand");
    assert!(!String::from_utf8_lossy(&typo.stderr).contains("tip: run a pipeline"));
}

#[test]
fn contracts_for_one_transformation_describe_it_with_examples() {
    let output = cli()
        .env_remove("RUST_LOG")
        .args(["contracts", "Round"])
        .output_or_abort("print the Round contract");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(stdout.starts_with("# Round: "), "{stdout}");
    assert!(
        stdout.contains("# Example with { decimals = \"2\" }: \"3.14159\" -> \"3.14\""),
        "{stdout}"
    );
    // Every added line is a Nickel comment, so the contract still evaluates.
    let body: Vec<&str> = stdout
        .lines()
        .skip_while(|line| line.starts_with('#'))
        .collect();
    assert!(
        body.first().is_some_and(|line| line.starts_with('{')),
        "{stdout}"
    );
}
