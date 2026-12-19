#[test]
fn new_basic_template() {
    let dir = temp_dir();
    let output_path = dir.path().join("new_pipe.ncl");

    let out = cli()
        .args([
            "new",
            "--output",
            output_path.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");

    assert!(
        out.status.success(),
        "new should succeed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(output_path.exists(), "template file should be created");

    let content = read_text(&output_path, "read generated template");
    assert!(
        content.contains("pipeline"),
        "template should contain pipeline definition"
    );
}

#[test]
fn new_rejects_non_nickel_pipeline_extensions_without_writing() {
    let dir = temp_dir();
    for name in [
        "template.json",
        "template.sg",
        "template.pr",
        "template.prb",
        "template.txt",
        "template",
    ] {
        let output_path = dir.path().join(name);
        let output = cli()
            .args([
                "new",
                "--output",
                output_path.utf8_or_abort("template output path"),
            ])
            .output_or_abort("reject non-Nickel template output");

        assert_eq!(
            output.status.code(),
            Some(3),
            "{name}: stdout={}, stderr={}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            !output_path.exists(),
            "new must not publish a Nickel template the loader cannot read: {name}"
        );
    }
}

#[test]
fn new_accepts_a_case_variant_nickel_extension() {
    // `new` detects formats case-insensitively and the loader now accepts `.NCL`, so the
    // generated file must load under that spelling.
    let dir = temp_dir();
    let output_path = dir.path().join("upper.NCL");
    let created = cli()
        .args([
            "new",
            "--output",
            output_path.utf8_or_abort("template output path"),
        ])
        .output_or_abort("write a case-variant template");
    assert!(
        created.status.success(),
        "{}",
        String::from_utf8_lossy(&created.stderr)
    );
    let validated = cli()
        .current_dir(dir.path())
        .args(["validate", "-p", "upper.NCL"])
        .output_or_abort("validate the case-variant template");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&validated.stdout),
        String::from_utf8_lossy(&validated.stderr)
    );
    // The template names input.csv, so a load that passes the extension check reaches the
    // missing-input report instead of "Unsupported pipeline file extension".
    assert!(
        !log.contains("Unsupported pipeline file extension"),
        "the case-variant extension must load: {log}"
    );
    assert!(log.contains("Input file not found"), "{log}");
}

#[test]
fn contracts_accept_a_cross_join_without_keys() {
    // The generated `Join` contract required `left_on`/`right_on` unconditionally, so applying
    // the documented helper to a valid cross join failed with `missing definition for left_on`.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "a\n1\n2\n");
    let contracts = cli()
        .args(["contracts", "--nickel"])
        .output_or_abort("generate the Nickel contracts");
    assert!(
        contracts.status.success(),
        "{}",
        String::from_utf8_lossy(&contracts.stderr)
    );
    let contracts_text = String::from_utf8_lossy(&contracts.stdout).into_owned();
    write_text(
        &dir.path().join("c.ncl"),
        &contracts_text,
        "write the generated contracts",
    );
    let pipeline = |params: &str| {
        format!(
            r#"let C = import "c.ncl" in
{{
  version = "0.1.0",
  io = {{ input_files = ["in.csv"], output_file = "out.csv" }},
  pipeline = [
    {{ id = "r", name = "R", input_source = "original", transformations = [] }},
    {{ id = "j", name = "J", input_source = "original", join_source = "r",
      transformations = [{{
        type = "Join", column = "*", description = "", enabled = true, index = 0,
        params = {{ {params} }},
      }} | C.Join] }},
  ],
}}
"#
        )
    };

    write_text(
        &dir.path().join("cross.ncl"),
        &pipeline(r#"join_type = "cross", suffix = "_r""#),
        "write a cross join",
    );
    let cross = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["validate", "-p", "cross.ncl"])
        .output_or_abort("validate a cross join with its contract");
    let cross_log = format!(
        "{}{}",
        String::from_utf8_lossy(&cross.stdout),
        String::from_utf8_lossy(&cross.stderr)
    );
    assert_eq!(cross.status.code(), Some(0), "{cross_log}");

    write_text(
        &dir.path().join("inner.ncl"),
        &pipeline(r#"join_type = "inner""#),
        "write a keyless inner join",
    );
    let inner = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["validate", "-p", "inner.ncl"])
        .output_or_abort("validate a keyless inner join");
    let inner_log = format!(
        "{}{}",
        String::from_utf8_lossy(&inner.stdout),
        String::from_utf8_lossy(&inner.stderr)
    );
    assert_eq!(inner.status.code(), Some(3), "{inner_log}");
    assert!(
        inner_log.contains("is required unless join_type is cross"),
        "{inner_log}"
    );
}

#[test]
fn new_names_templates_as_the_help_does() {
    // The help documents `basic`, `composed`, and `parameterized`; the unknown-template error
    // listed the catalog's `Basic`/`Composed` display names instead.
    let dir = temp_dir();
    let output = cli()
        .current_dir(dir.path())
        .args(["new", "--template", "bogus", "--output", "x.ncl"])
        .output_or_abort("reject an unknown template");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.status.code(), Some(3), "{log}");
    assert!(
        log.contains("Available templates: basic, composed, parameterized"),
        "{log}"
    );
}

#[test]
fn new_requires_an_existing_parent_directory() {
    // `new` is the exception that does not create a missing parent (unlike `--log-file` and
    // `generate-data`); the publication guide now lists it with the other strict destinations.
    let dir = temp_dir();
    let output = cli()
        .current_dir(dir.path())
        .args(["new", "--output", "missing/pipe.ncl"])
        .output_or_abort("write a template under a missing parent");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.status.code(), Some(1), "{log}");
    assert!(log.contains("cannot open output parent directory"), "{log}");
    assert!(!dir.path().join("missing").exists(), "{log}");
}

#[test]
fn log_file_creates_a_missing_parent_directory() {
    // `docs/cli-output-publication.md`: `--log-file` (like `generate-data`) creates a missing
    // parent, while every other destination requires it.
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name\nada\n");
    let pipeline = create_pipeline(dir.path(), &csv, std::path::Path::new("out.csv"));
    // `temp_dir()` is relative; the run's working directory is the temp directory, so the flag
    // names the log relative to it.
    let log_path = dir.path().join("logs").join("run.log");

    let out = cli()
        .current_dir(dir.path())
        .args([
            "-p",
            pipeline
                .file_name()
                .and_then(std::ffi::OsStr::to_str)
                .unwrap_or("pipeline.ncl"),
            "-l",
            "logs/run.log",
        ])
        .output_or_abort("run with a log file under a missing parent");

    assert!(
        out.status.success(),
        "the run should succeed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        log_path.exists(),
        "the log file should create its parent directory"
    );
    assert!(
        read_text(&log_path, "read the log file").contains("Pipeline loaded"),
        "the log file should hold the run's log lines"
    );
}

#[test]
fn new_composed_template() {
    let dir = temp_dir();
    let output_path = dir.path().join("composed.ncl");

    let out = cli()
        .args([
            "new",
            "--template",
            "composed",
            "--output",
            output_path.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");

    assert!(out.status.success(), "composed template should succeed");
    assert!(output_path.exists());
}

#[test]
fn new_parameterized_template() {
    let dir = temp_dir();
    let output_path = dir.path().join("param.ncl");

    let out = cli()
        .args([
            "new",
            "--template",
            "parameterized",
            "--output",
            output_path.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");

    assert!(
        out.status.success(),
        "parameterized template should succeed"
    );
    assert!(output_path.exists());
}

#[test]
fn every_new_template_runs_on_its_documented_columns() {
    // The template tests only assert that a file appears; a template whose stdlib import or
    // column list stopped working would still pass. Each template cleans the columns its own
    // source names, so run all three and compare the published rows.
    let dir = temp_dir();
    write_text(
        &dir.path().join("input.csv"),
        "name,email,address\n Alice ,a@x, 1 Main \nBob,b@y,2 Side\n",
        "write the template input",
    );
    let cases = [
        (
            "basic",
            "name,email,address\nAlice,a@x, 1 Main \nBob,b@y,2 Side\n",
        ),
        (
            "composed",
            "name,email,address\nALICE,a@x,1 MAIN\nBOB,b@y,2 SIDE\n",
        ),
        (
            "parameterized",
            "name,email,address\nALICE,A@X,1 MAIN\nBOB,B@Y,2 SIDE\n",
        ),
    ];
    for (template, expected) in cases {
        let file = format!("{template}.ncl");
        let out = cli()
            .current_dir(dir.path())
            .args(["new", "--template", template, "--output", &file])
            .output_or_abort("generate a template pipeline");
        assert!(
            out.status.success(),
            "{template} should generate: {}",
            String::from_utf8_lossy(&out.stderr)
        );

        let out = cli()
            .current_dir(dir.path())
            .args(["-p", &file, "--overwrite"])
            .output_or_abort("run a generated template");
        assert!(
            out.status.success(),
            "{template} should run: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(
            read_text(&dir.path().join("output.csv"), "read the template output"),
            expected,
            "{template} should clean the columns its source names"
        );
    }
}

#[test]
fn new_reports_a_file_output_parent() {
    let dir = temp_dir();
    let parent = dir.path().join("notdir");
    write_text(&parent, "file, not a directory", "create parent file");
    let output_path = parent.join("out.ncl");

    let out = cli()
        .args([
            "new",
            "--output",
            output_path.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");

    assert_eq!(out.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("Output parent is not a directory"),
        "{stderr}"
    );
}

#[test]
fn new_reports_a_directory_output() {
    let dir = temp_dir();
    let output_path = dir.path().join("out.ncl");
    std::fs::create_dir(&output_path).expect("create directory output");

    let out = cli()
        .args([
            "new",
            "--output",
            output_path.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");

    assert_eq!(out.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("must name a file, not a directory"),
        "{stderr}"
    );
}

#[test]
fn new_existing_file_error() {
    let dir = temp_dir();
    let output_path = dir.path().join("exists.ncl");
    write_text(&output_path, "already here", "seed existing output file");

    let out = cli()
        .args([
            "new",
            "--output",
            output_path.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");

    assert_eq!(out.status.code(), Some(3), "existing files are output conflicts");
    assert_eq!(read_text(&output_path, "read preserved output"), "already here");
}

#[cfg(any(target_os = "linux", target_os = "android"))]
#[test]
fn new_preserves_an_existing_dangling_symlink() {
    let dir = temp_dir();
    let output_path = dir.path().join("existing.ncl");
    let target = dir.path().join("not-created.ncl");
    must_ok(
        std::os::unix::fs::symlink(&target, &output_path),
        "create dangling template destination",
    );

    let output = cli()
        .args([
            "new",
            "--output",
            output_path.utf8_or_abort("template destination path"),
        ])
        .output_or_abort("create template over dangling symlink");

    assert_eq!(
        output.status.code(),
        Some(3),
        "existing symlinks must use the output-conflict exit code: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        must_ok(std::fs::read_link(&output_path), "read preserved symlink"),
        target
    );
    assert!(!target.exists(), "new must not create the symlink's target");
}

#[test]
fn new_unknown_template_error() {
    let dir = temp_dir();
    let output_path = dir.path().join("x.ncl");
    debug_assert!(
        output_path.parent().is_some(),
        "template output should have parent directory"
    );

    let out = cli()
        .args([
            "new",
            "--template",
            "nonexistent",
            "--output",
            output_path.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");

    assert!(!out.status.success(), "unknown template should fail");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_contains_any(
        &stderr,
        &["nonexistent", "Unknown template"],
        "should mention bad template",
    );
}

// ---------------------------------------------------------------------------
// validate subcommand
// ---------------------------------------------------------------------------

#[test]
fn validate_valid_pipeline() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\n");
    // `validate` applies the sink's output path policy, so the fixture names a relative
    // output like a runnable pipeline does.
    let pipeline = create_pipeline(dir.path(), &csv, std::path::Path::new("out.csv"));
    debug_assert!(
        pipeline.exists(),
        "pipeline fixture should exist before validate run"
    );

    let out = cli()
        .args([
            "validate",
            "-p",
            pipeline.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");

    assert!(
        out.status.success(),
        "validate should succeed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_contains_any(&stdout, &["OK", "valid"], "should indicate success");
}

#[test]
fn validate_verbose() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\n");
    let pipeline = create_pipeline(dir.path(), &csv, std::path::Path::new("out.csv"));
    debug_assert!(
        pipeline.exists(),
        "pipeline fixture should exist before verbose validate run"
    );

    let out = cli()
        .args([
            "validate",
            "-p",
            pipeline.utf8_or_abort("convert test path to UTF-8"),
            "-v",
        ])
        .output_or_abort("run cli command");

    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_contains_any(
        &stdout,
        &["Node", "node"],
        "verbose output should include node details",
    );
}

#[test]
fn validate_missing_file_exit_2() {
    let out = cli()
        .args(["validate", "-p", "/tmp/nonexistent_seaglass_pipeline.ncl"])
        .output_or_abort("run cli command");

    assert!(!out.status.success());
    // Exit code 2 = missing file (but platform differences may map to other codes)
    let code = out.status.code().unwrap_or(-1);
    assert_eq!(code, 2, "missing file should exit with code 2, got {code}");
}

#[test]
fn validate_invalid_syntax_exit_3() {
    let dir = temp_dir();
    let bad_pipeline = create_invalid_pipeline(dir.path());

    let out = cli()
        .args([
            "validate",
            "-p",
            bad_pipeline.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");

    assert!(!out.status.success());
    let code = out.status.code().unwrap_or(-1);
    assert_eq!(code, 3, "syntax error should exit with code 3, got {code}");
}

// ---------------------------------------------------------------------------
// list-transformations subcommand
// ---------------------------------------------------------------------------

#[test]
fn list_transformations() {
    let out = cli()
        .arg("list-transformations")
        .output_or_abort("run cli command");

    assert!(
        out.status.success(),
        "list-transformations should succeed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("UpperCase"),
        "should list UpperCase: {stdout}"
    );
    assert!(stdout.contains("Trim"), "should list Trim: {stdout}");
    assert!(
        stdout.contains("Total:"),
        "should show total count: {stdout}"
    );
}

#[test]
fn list_transformations_names_the_split_predicate_alias() {
    // `ConditionalSplit` accepts `params.where_clause`; a list that only names `condition`
    // sends an author looking for a parameter that is not required.
    let out = cli()
        .arg("list-transformations")
        .output_or_abort("list transformations");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("required: condition (or where_clause)"),
        "{stdout}"
    );
}

#[test]
fn contracts_names_every_transformation_list_transformations_reports() {
    // A registry or executor-managed transformation that one command lists and the other
    // omits would leave an author with no contract for it (or a stale contract for none).
    let listed = cli()
        .arg("list-transformations")
        .output_or_abort("list transformations");
    assert!(
        listed.status.success(),
        "{}",
        String::from_utf8_lossy(&listed.stderr)
    );
    let contracts = cli()
        .arg("contracts")
        .output_or_abort("list contracts");
    assert!(
        contracts.status.success(),
        "{}",
        String::from_utf8_lossy(&contracts.stderr)
    );
    let contracts_text = String::from_utf8_lossy(&contracts.stdout);
    let listed_text = String::from_utf8_lossy(&listed.stdout);

    let mut names = 0usize;
    let mut total = None;
    for line in listed_text.lines() {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("Total:") {
            // "Total: 68 registry transformations across 7 categories, plus 5 executor-managed":
            // the first number counts the registry, the last the executor-managed names.
            let numbers: Vec<usize> = rest
                .split(|character: char| !character.is_ascii_digit())
                .filter_map(|text| (!text.is_empty()).then(|| text.parse::<usize>().ok()).flatten())
                .collect();
            total = numbers
                .first()
                .zip(numbers.last())
                .map(|(registry, executor_managed)| registry + executor_managed);
            continue;
        }
        let Some((name, rest)) = trimmed.split_once(char::is_whitespace) else {
            continue;
        };
        if !name.chars().all(|character| character.is_ascii_alphanumeric())
            || !rest.trim_start().starts_with("- ")
        {
            continue;
        }
        names += 1;
        assert!(
            contracts_text.contains(&format!("\n{name}:")),
            "{name} is listed but has no contract: {contracts_text}"
        );
    }
    assert_eq!(Some(names), total, "the reported total matches the listed names");
    assert!(names > 10, "parsed {names} names");
}

#[test]
fn validate_reports_a_step_that_reads_a_column_the_input_lacks() {
    // Such a pipeline used to pass `validate` and fail the run (exit 4).
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id,name\n1,a\n");
    let pipeline = |steps: &str| {
        format!(
            r#"{{ version = "0.1.0", io = {{ input_files = ["in.csv"], output_file = "out.csv" }},
  pipeline = [ {{ id = "n1", name = "N", input_source = "original", transformations = [ {steps} ] }} ] }}"#
        )
    };
    let validate = |file: &str, steps: &str| {
        write_text(&dir.path().join(file), &pipeline(steps), "write a pipeline");
        let output = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["validate", "-p", file])
            .output_or_abort("validate the pipeline");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        (output.status.code(), log)
    };

    let (code, log) = validate(
        "missing.ncl",
        r#"{ type = "UpperCase", column = "nosuch", enabled = true, index = 0 }"#,
    );
    assert_eq!(code, Some(3), "{log}");
    assert!(
        log.contains("node 'n1' transformation 1 reads column 'nosuch', which is not among its columns at that step (id, name)"),
        "{log}"
    );

    // A computed column's expression is checked, and its output is available later.
    let (code, log) = validate(
        "computed_missing.ncl",
        r#"{ type = "ComputedColumn", column = "x", params = { expression = "nosuch + 1", output_column = "x" }, enabled = true, index = 0 }"#,
    );
    assert_eq!(code, Some(3), "{log}");
    assert!(log.contains("reads column 'nosuch'"), "{log}");
    let (code, log) = validate(
        "computed.ncl",
        r#"{ type = "ComputedColumn", column = "x", params = { expression = "id + 1", output_column = "x" }, enabled = true, index = 0 },
           { type = "UpperCase", column = "x", enabled = true, index = 1 }"#,
    );
    assert_eq!(code, Some(0), "{log}");

    // A column an earlier step creates is not missing.
    let (code, log) = validate(
        "renamed.ncl",
        r#"{ type = "RenameColumn", column = "name", params = { new_name = "nm" }, enabled = true, index = 0 },
           { type = "UpperCase", column = "nm", enabled = true, index = 1 }"#,
    );
    assert_eq!(code, Some(0), "{log}");

    // A validation rule that names a missing column cannot run; the default `warn` mode
    // lets the run succeed, so `validate` warns instead of refusing.
    write_text(
        &dir.path().join("rule.ncl"),
        r#"{ version = "0.1.0", io = { input_files = ["in.csv"], output_file = "out.csv" },
  pipeline = [ { id = "n1", name = "N", input_source = "original", transformations = [],
    validations = [ { name = "r", expression = "nosuch > 1", severity = "error", error_message = "m", enabled = true } ] } ] }"#,
        "write a pipeline with a rule",
    );
    let output = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["validate", "-p", "rule.ncl"])
        .output_or_abort("validate the rule pipeline");
    let log = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{log}");
    assert!(
        log.contains("validation 'r' in node 'n1' names column 'nosuch', which the input does not have"),
        "{log}"
    );
}

#[test]
fn validate_reads_parquet_column_names_for_the_missing_column_check() {
    let dir = temp_dir();
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../examples/data/hf-sources/pii-finance/english-train-200.parquet");
    std::fs::copy(&source, dir.path().join("in.parquet")).unwrap_or_else(|error| panic!("copy fixture: {error}"));
    write_text(
        &dir.path().join("p.ncl"),
        r#"{ version = "0.1.0", io = { input_files = ["in.parquet"], input_format = "parquet", output_file = "out.csv", output_format = "csv" },
  pipeline = [ { id = "n1", name = "N", input_source = "original", transformations = [
    { type = "UpperCase", column = "language", enabled = true, index = 0 },
    { type = "UpperCase", column = "nosuch", enabled = true, index = 1 } ] } ] }"#,
        "write a Parquet pipeline",
    );
    let output = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["validate", "-p", "p.ncl"])
        .output_or_abort("validate the Parquet pipeline");
    let log = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{log}");
    assert!(log.contains("node 'n1' transformation 2 reads column 'nosuch'"), "{log}");
}

#[test]
fn validate_names_a_likely_wrong_delimiter_when_a_column_is_missing() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id;name\n1;a\n");
    write_text(
        &dir.path().join("p.ncl"),
        r#"{ version = "0.1.0", io = { input_files = ["in.csv"], output_file = "out.csv" },
  pipeline = [ { id = "n1", name = "N", input_source = "original", transformations = [ { type = "UpperCase", column = "name", enabled = true, index = 0 } ] } ] }"#,
        "write a pipeline",
    );
    let output = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["validate", "-p", "p.ncl"])
        .output_or_abort("validate the pipeline");
    let log = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{log}");
    assert!(log.contains("reads column 'name'"), "{log}");
    assert!(log.contains("set io.delimiter = \"semicolon\""), "{log}");
}

#[test]
fn an_unclosed_csv_quote_names_its_line_in_both_readers() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id,name\n1,a\n2,\"unterminated\n3,c\n");
    write_text(
        &dir.path().join("p.ncl"),
        r#"{ version = "0.1.0", io = { input_files = ["in.csv"], output_file = "out.csv" },
  pipeline = [ { id = "n1", name = "N", input_source = "original", transformations = [ { type = "UpperCase", column = "name", enabled = true, index = 0 } ] } ] }"#,
        "write a pipeline",
    );
    for extra in [None, Some("--enable-streaming")] {
        let output = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["--pipeline", "p.ncl"])
            .args(extra)
            .output_or_abort("run the pipeline");
        let log = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(4), "{extra:?}: {log}");
        assert!(log.contains("line 3 opens a quoted field (\") that is never closed"), "{extra:?}: {log}");
    }
}

#[test]
fn validate_follows_columns_into_downstream_nodes() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id,name\n1,a\n");
    let downstream = |column: &str| {
        format!(
            r#"{{ version = "0.1.0", io = {{ input_files = ["in.csv"], output_file = "out.csv" }}, pipeline = [
  {{ id = "b", name = "B", input_source = "a", transformations = [ {{ type = "UpperCase", column = "{column}", enabled = true, index = 0 }} ] }},
  {{ id = "a", name = "A", input_source = "original", transformations = [
    {{ type = "RenameColumn", column = "name", params = {{ new_name = "nm" }}, enabled = true, index = 0 }} ] }} ] }}"#
        )
    };
    let validate = |column: &str| {
        write_text(&dir.path().join("p.ncl"), &downstream(column), "write a two-node pipeline");
        let output = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["validate", "-p", "p.ncl"])
            .output_or_abort("validate the two-node pipeline");
        (output.status.code(), String::from_utf8_lossy(&output.stderr).into_owned())
    };
    // `b` is listed first but reads `a`'s output, where `name` became `nm`.
    let (code, log) = validate("name");
    assert_eq!(code, Some(3), "{log}");
    assert!(
        log.contains("node 'b' transformation 1 reads column 'name', which is not among its columns at that step (id, nm)"),
        "{log}"
    );
    let (code, log) = validate("nm");
    assert_eq!(code, Some(0), "{log}");
}

#[test]
fn validate_checks_split_conditions_and_unmatched_branches() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id,name\n1,a\n2,b\n");
    let validate = |condition: &str, downstream_column: &str| {
        let pipeline = format!(
            r#"{{ version = "0.1.0", io = {{ input_files = ["in.csv"], output_file = "out.csv" }}, pipeline = [
 {{ id = "a", name = "A", input_source = "original", transformations = [ {{ type = "ConditionalSplit", column = "id", params = {{ condition = "{condition}" }}, enabled = true, index = 0 }} ] }},
 {{ id = "b", name = "B", input_source = "a:unmatched", transformations = [ {{ type = "UpperCase", column = "{downstream_column}", enabled = true, index = 0 }} ] }} ] }}"#
        );
        write_text(&dir.path().join("p.ncl"), &pipeline, "write a split pipeline");
        let output = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["validate", "-p", "p.ncl"])
            .output_or_abort("validate the split pipeline");
        (output.status.code(), String::from_utf8_lossy(&output.stderr).into_owned())
    };
    let (code, log) = validate("nosuch > 1", "name");
    assert_eq!(code, Some(3), "{log}");
    assert!(log.contains("node 'a' transformation 1 reads column 'nosuch'"), "{log}");
    let (code, log) = validate("id > 1", "zz");
    assert_eq!(code, Some(3), "{log}");
    assert!(log.contains("node 'b' transformation 1 reads column 'zz'"), "{log}");
    let (code, log) = validate("id > 1", "name");
    assert_eq!(code, Some(0), "{log}");
}

#[test]
fn dry_run_refuses_a_step_that_reads_a_column_the_input_lacks() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id,name\n1,a\n");
    create_csv(dir.path(), "other.csv", "nosuch\nx\n");
    write_text(
        &dir.path().join("p.ncl"),
        r#"{ version = "0.1.0", io = { input_files = ["in.csv"], output_file = "out.csv" },
  pipeline = [ { id = "n1", name = "N", input_source = "original", transformations = [ { type = "UpperCase", column = "nosuch", enabled = true, index = 0 } ] } ] }"#,
        "write a pipeline",
    );
    let run = |extra: &[&str]| {
        let output = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.ncl", "--dry-run"])
            .args(extra)
            .output_or_abort("dry-run the pipeline");
        (output.status.code(), String::from_utf8_lossy(&output.stderr).into_owned())
    };
    let (code, log) = run(&[]);
    assert_eq!(code, Some(3), "{log}");
    assert!(log.contains("reads column 'nosuch'"), "{log}");
    // The check reads the input the run would read, including an override.
    let (code, log) = run(&["--input", "other.csv"]);
    assert_eq!(code, Some(0), "{log}");

    // A rule naming a missing column is a warning, as in `validate`.
    write_text(
        &dir.path().join("p.ncl"),
        r#"{ version = "0.1.0", io = { input_files = ["in.csv"], output_file = "out.csv" },
  pipeline = [ { id = "n1", name = "N", input_source = "original", transformations = [],
    validations = [ { name = "r", expression = "nosuch > 1", severity = "error", error_message = "m", enabled = true } ] } ] }"#,
        "write a pipeline with a rule",
    );
    let (code, log) = run(&[]);
    assert_eq!(code, Some(0), "{log}");
    assert!(log.contains("validation 'r' in node 'n1' names column 'nosuch'"), "{log}");
}

#[test]
fn validate_follows_columns_through_sql_queries() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id,name\n1,a\n");
    let validate = |query: &str, later_column: &str| {
        let pipeline = format!(
            r#"{{ version = "0.1.0", io = {{ input_files = ["in.csv"], output_file = "out.csv" }}, pipeline = [
 {{ id = "a", name = "A", input_source = "original", transformations = [
   {{ type = "SqlQuery", column = "*", params = {{ query = "{query}" }}, enabled = true, index = 0 }},
   {{ type = "UpperCase", column = "{later_column}", enabled = true, index = 1 }} ] }} ] }}"#
        );
        write_text(&dir.path().join("p.ncl"), &pipeline, "write a SQL pipeline");
        let output = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["validate", "-p", "p.ncl"])
            .output_or_abort("validate the SQL pipeline");
        (output.status.code(), String::from_utf8_lossy(&output.stderr).into_owned())
    };
    let (code, log) = validate("SELECT nosuch FROM input", "nosuch");
    assert_eq!(code, Some(3), "{log}");
    assert!(log.contains("transformation 1 reads column 'nosuch'"), "{log}");
    // The query renames `name`, so the next step must use the new name.
    let (code, log) = validate("SELECT id, name AS n FROM input", "name");
    assert_eq!(code, Some(3), "{log}");
    assert!(log.contains("transformation 2 reads column 'name', which is not among its columns at that step (id, n)"), "{log}");
    let (code, log) = validate("SELECT t.id, name AS n FROM input t", "n");
    assert_eq!(code, Some(0), "{log}");
}

#[test]
fn validate_follows_columns_through_joins() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id,name\n1,a\n");
    let validate = |right_key: &str, later_column: &str| {
        let pipeline = format!(
            r#"{{ version = "0.1.0", io = {{ input_files = ["in.csv"], output_file = "out.csv" }}, pipeline = [
 {{ id = "r", name = "R", input_source = "original", transformations = [ {{ type = "RenameColumn", column = "name", params = {{ new_name = "label" }}, enabled = true, index = 0 }} ] }},
 {{ id = "j", name = "J", input_source = "original", join_source = "r", transformations = [
   {{ type = "Join", column = "*", params = {{ join_type = "inner", left_on = "[\"id\"]", right_on = "[\"{right_key}\"]" }}, enabled = true, index = 0 }} ] }},
 {{ id = "k", name = "K", input_source = "j", transformations = [ {{ type = "UpperCase", column = "{later_column}", enabled = true, index = 0 }} ] }} ] }}"#
        );
        write_text(&dir.path().join("p.ncl"), &pipeline, "write a join pipeline");
        let output = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["validate", "-p", "p.ncl"])
            .output_or_abort("validate the join pipeline");
        (output.status.code(), String::from_utf8_lossy(&output.stderr).into_owned())
    };
    // `r` renamed `name` to `label`, so the right side has no `name` key.
    let (code, log) = validate("name", "label");
    assert_eq!(code, Some(3), "{log}");
    assert!(log.contains("node 'j' transformation 1 reads column 'name'"), "{log}");
    let (code, log) = validate("id", "zz");
    assert_eq!(code, Some(3), "{log}");
    assert!(log.contains("node 'k' transformation 1 reads column 'zz', which is not among its columns at that step (id, name, label)"), "{log}");
    let (code, log) = validate("id", "label");
    assert_eq!(code, Some(0), "{log}");
}

#[test]
fn validate_and_run_accept_the_engine_sql_forms() {
    // `validate` checks SqlQuery bodies statically, separately from the engine; each of these
    // runs natively, so neither command may refuse it.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id,g,d,v\n1,a,1,10\n2,a,2,\n3,b,1,30\n4,b,2,40\n");
    let queries = [
        "WITH RECURSIVE r(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM r WHERE n < 3) SELECT n FROM r",
        "SELECT g FROM input INTERSECT ALL SELECT g FROM input",
        "SELECT id, LAST_VALUE(v) IGNORE NULLS OVER (PARTITION BY g ORDER BY d) AS l FROM input",
        "SELECT id, SUM(v) OVER (ORDER BY id ROWS BETWEEN 1 FOLLOWING AND 2 FOLLOWING) AS s FROM input",
        "SELECT i.id, j.v FROM input i LEFT JOIN input j ON i.id = j.id AND i.v > j.d",
        "SELECT id, MAX(v) OVER (ORDER BY id ROWS BETWEEN 1 PRECEDING AND 1 FOLLOWING) AS m FROM input",
        "SELECT g, d, SUM(v) AS s, GROUPING(g) AS t FROM input GROUP BY CUBE (g, d)",
        "SELECT id FROM input i WHERE v > (SELECT AVG(v) FROM input j WHERE j.g = i.g)",
        "SELECT TOP 50 PERCENT id FROM input ORDER BY id",
        "SELECT id FROM input ORDER BY g FETCH FIRST 1 ROWS WITH TIES",
    ];
    for (index, query) in queries.iter().enumerate() {
        let file = format!("q{index}.ncl");
        write_text(
            &dir.path().join(&file),
            &format!(
                r#"{{ version = "0.1.0", io = {{ input_files = ["in.csv"], output_file = "out{index}.csv" }},
  pipeline = [ {{ id = "n1", name = "N", input_source = "original", transformations = [
    {{ type = "SqlQuery", column = "*", params = {{ query = "{query}" }}, enabled = true, index = 0 }} ] }} ] }}"#
            ),
            "write a SQL pipeline",
        );
        for args in [vec!["validate", "-p", file.as_str()], vec!["-p", file.as_str()]] {
            let output = cli()
                .env_remove("RUST_LOG")
                .current_dir(dir.path())
                .args(&args)
                .output_or_abort("run the SQL pipeline");
            assert_eq!(
                output.status.code(),
                Some(0),
                "{args:?} {query}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
    }
}

#[test]
fn validate_reports_sql_that_fails_whatever_the_column_types() {
    // These used to pass `validate` and fail the run (exit 4).
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id,amount,name\n1,10,a\n");
    let validate = |query: &str| {
        let text = format!(
            r#"{{ version = "0.1.0", io = {{ input_files = ["in.csv"], output_file = "out.csv" }},
  pipeline = [ {{ id = "n1", name = "N", input_source = "original", transformations = [
    {{ type = "SqlQuery", params = {{ query = "{query}" }}, enabled = true, index = 0 }} ] }} ] }}"#
        );
        write_text(&dir.path().join("p.ncl"), &text, "write a pipeline");
        let output = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["validate", "-p", "p.ncl"])
            .output_or_abort("validate the pipeline");
        let log = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
        (output.status.code(), log)
    };
    for (query, expected) in [
        ("SELECT id, SUMM(amount) AS s FROM input", "SQL query will fail: Unknown function: SUMM; did you mean SUM?"),
        ("SELECT id FROM inptu", "SQL query will fail: Evaluation error: table 'inptu' not found"),
        ("SELECT id, SUM(amount) FROM input", "select item 'id' needs a GROUP BY"),
    ] {
        let (code, log) = validate(query);
        assert_eq!(code, Some(3), "{log}");
        assert!(log.contains(expected), "{query}: {log}");
    }
    // Planned against text stand-ins, SUM over a numeric column would fail; it must not be reported.
    let (code, log) = validate("SELECT SUM(amount) AS s FROM input");
    assert_eq!(code, Some(0), "{log}");
    assert!(!log.contains("[WARN]"), "{log}");
    // With the sampled types, SUM over a text column warns; the run would fail (exit 4).
    let (code, log) = validate("SELECT SUM(name) AS s FROM input");
    assert_eq!(code, Some(0), "{log}");
    assert!(
        log.contains("[WARN] node 'n1' transformation 1: SQL query is likely to fail with the input's column types:")
            && log.contains("`sum` operation not supported for dtype `str`"),
        "{log}"
    );
}

#[test]
fn validate_names_the_rule_whose_expression_is_invalid() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id,name\n1,a\n");
    let text = r#"{ version = "0.1.0", io = { input_files = ["in.csv"], output_file = "out.csv" },
  pipeline = [ { id = "n1", name = "N", input_source = "original", transformations = [],
    validations = [ { name = "named_rule", expression = "LENGHT(name) > 0", mode = "fail", error_message = "bad", enabled = true } ] } ] }"#;
    write_text(&dir.path().join("p.ncl"), text, "write a pipeline");
    let output = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["validate", "-p", "p.ncl"])
        .output_or_abort("validate the pipeline");
    let log = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{log}");
    assert!(
        log.contains("validation 'named_rule' in node 'n1': Unknown function: LENGHT; did you mean LENGTH?; expression: LENGHT(name) > 0"),
        "{log}"
    );
}
