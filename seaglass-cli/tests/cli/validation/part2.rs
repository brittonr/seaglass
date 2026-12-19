// ---------------------------------------------------------------------------
// Validation helpers: not_null detects missing values
// ---------------------------------------------------------------------------

#[test]
fn validation_not_null_detects_missing() {
    let dir = temp_dir();
    // Row 3 has empty email — should fail not_null
    let csv = create_csv(
        dir.path(),
        "in.csv",
        "name,email\nAlice,alice@example.com\nBob,bob@test.com\nCharlie,\n",
    );
    let out = dir.path().join("out.csv");
    let failures = dir.path().join("failures.csv");

    let node = NodeConfig {
        id: "v1".to_string(),
        name: "Validate".to_string(),
        input_source: "original".to_string(),
        transformations: vec![],
        validations: vec![ValidationBlock::warn(
            "email_required",
            "email IS NOT NULL AND email != ''",
            "Email is required",
        )],
    };
    let config = PipelineConfig::csv_nodes(&csv, &out, vec![node]);
    let ncl = create_pipeline(dir.path(), &config);

    let result = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out.utf8_or_abort("convert test path to UTF-8"),
            "--validation-csv",
            failures.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");
    assert!(
        result.status.success(),
        "validation run: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    // std::process::Output should still exist — warn mode doesn't stop execution
    assert!(
        out.exists(),
        "output should exist even with validation warnings"
    );
    // Validation CSV should contain the violation
    assert!(failures.exists(), "failures CSV should be written");
    let content = read_text(&failures, "read validation CSV");
    assert!(
        content.contains("Email is required"),
        "failures CSV should contain the error message: {content}"
    );
    assert_eq!(
        content.lines().count(),
        2,
        "one missing email should produce exactly one CSV finding"
    );
}

// ---------------------------------------------------------------------------
// Validation helpers: in_range detects out-of-bounds values
// ---------------------------------------------------------------------------

#[test]
fn validation_in_range_detects_violations() {
    let dir = temp_dir();
    // Row 3 has age=-5, row 4 has age=200
    let csv = create_csv(
        dir.path(),
        "in.csv",
        "name,age\nAlice,30\nBob,25\nCharlie,-5\nDiana,200\n",
    );
    let out = dir.path().join("out.csv");
    let failures = dir.path().join("failures.csv");

    let node = NodeConfig {
        id: "v1".to_string(),
        name: "Validate".to_string(),
        input_source: "original".to_string(),
        transformations: vec![],
        validations: vec![ValidationBlock::warn(
            "age_range",
            "age BETWEEN 0 AND 150",
            "Age out of range",
        )],
    };
    let config = PipelineConfig::csv_nodes(&csv, &out, vec![node]);
    let ncl = create_pipeline(dir.path(), &config);

    let result = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out.utf8_or_abort("convert test path to UTF-8"),
            "--validation-csv",
            failures.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");
    assert!(
        result.status.success(),
        "range validation: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(failures.exists(), "failures CSV should be written");
    let content = read_text(&failures, "read validation CSV");
    assert!(
        content.contains("Age out of range"),
        "failures CSV should contain the error message: {content}"
    );
    assert_eq!(
        content.lines().count(),
        3,
        "both out-of-range ages should appear in the CSV"
    );
}

// ---------------------------------------------------------------------------
// Validation helpers: one_of detects invalid values
// ---------------------------------------------------------------------------

#[test]
fn validation_one_of_detects_invalid_values() {
    let dir = temp_dir();
    // Row 3 has status=unknown
    let csv = create_csv(
        dir.path(),
        "in.csv",
        "name,status\nAlice,active\nBob,inactive\nCharlie,unknown\n",
    );
    let out = dir.path().join("out.csv");
    let failures = dir.path().join("failures.csv");

    let node = NodeConfig {
        id: "v1".to_string(),
        name: "Validate".to_string(),
        input_source: "original".to_string(),
        transformations: vec![],
        validations: vec![ValidationBlock::warn(
            "valid_status",
            "status IN ('active', 'inactive')",
            "Unknown status",
        )],
    };
    let config = PipelineConfig::csv_nodes(&csv, &out, vec![node]);
    let ncl = create_pipeline(dir.path(), &config);

    let result = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out.utf8_or_abort("convert test path to UTF-8"),
            "--validation-csv",
            failures.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");
    assert!(
        result.status.success(),
        "one_of validation: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(failures.exists(), "failures CSV should be written");
    let content = read_text(&failures, "read validation CSV");
    assert!(
        content.contains("Unknown status"),
        "failures CSV should contain the error message: {content}"
    );
    assert_eq!(
        content.lines().count(),
        2,
        "one invalid status should produce exactly one CSV finding"
    );
}

// ---------------------------------------------------------------------------
// Aggregate validations: uniqueness of a numeric key
// ---------------------------------------------------------------------------

#[test]
fn unique_validation_reports_duplicate_integer_ids() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id,name\n1,a\n1,b\n2,c\n3,d\n");
    create_file(
        dir.path(),
        "rules.ncl",
        r#"let V = import "validations.ncl" in
{
  io = {
    input_files = ["in.csv"],
    output_file = "out.csv",
    input_format = "csv",
    output_format = "csv",
  },
  pipeline = [{
    id = "check",
    name = "Check",
    input_source = "original",
    validations = [(V.unique "id" "ids must be unique") & { mode = "collect" }],
  }],
  version = "1.0.0",
}"#,
    );

    let completed = cli()
        .args([
            "-p",
            "rules.ncl",
            "-i",
            "in.csv",
            "-o",
            "out.csv",
            "--validation-report",
            "report.kv",
        ])
        .current_dir(dir.path())
        .output_or_abort("run a uniqueness validation over integer ids");

    assert_eq!(
        completed.status.code(),
        Some(0),
        "collect mode keeps the run alive: {}",
        String::from_utf8_lossy(&completed.stderr)
    );
    let kv = read_text(&dir.path().join("report.kv"), "read validation KV");
    let groups: Vec<_> = kv
        .lines()
        .filter(|line| line.starts_with("type=\"aggregate\""))
        .collect();
    assert_eq!(
        groups.len(),
        1,
        "the repeated id 1 is one failed group: {kv}"
    );
    assert!(groups[0].contains("affected_rows=2"), "{kv}");
    assert!(
        groups[0].contains(r#"group="{id: 1}""#)
            && groups[0].contains(r#"aggregate_values="{count_result: 2}""#),
        "aggregate fields are sorted text without nested quotes: {kv}"
    );
    assert!(
        !kv.contains("failed to execute"),
        "the uniqueness rule must run on integer ids instead of failing to execute: {kv}"
    );
}

// ---------------------------------------------------------------------------
// Key-value report: hostile cell values stay inside their record
// ---------------------------------------------------------------------------

#[test]
fn validation_report_keeps_one_record_per_line_for_hostile_values() {
    let dir = temp_dir();
    create_csv(
        dir.path(),
        "in.csv",
        "id,note\n1,ok\n2,\"line1\nline2\"\n3,\"back\\slash \"\"quoted\"\"\"\n",
    );
    create_file(
        dir.path(),
        "rules.ncl",
        r#"let V = import "validations.ncl" in
{
  io = {
    input_files = ["in.csv"],
    output_file = "out.csv",
    input_format = "csv",
    output_format = "csv",
  },
  pipeline = [{
    id = "check",
    name = "Check",
    input_source = "original",
    validations = [
      V.rule "note_is_ok" "note = 'ok'" "bad note" { mode = "collect", description = "d" },
    ],
  }],
  version = "1.0.0",
}"#,
    );

    let completed = cli()
        .args([
            "-p",
            "rules.ncl",
            "-i",
            "in.csv",
            "-o",
            "out.csv",
            "--validation-report",
            "report.kv",
        ])
        .current_dir(dir.path())
        .output_or_abort("run a validation over cells with newlines and backslashes");

    assert_eq!(
        completed.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&completed.stderr)
    );
    let kv = read_text(&dir.path().join("report.kv"), "read validation KV");
    assert!(
        kv.lines()
            .all(|line| line.starts_with("# ") || line.starts_with("type=\"row\" ")),
        "every line is the header or one whole record: {kv:?}"
    );
    assert_eq!(
        kv.lines()
            .filter(|line| line.starts_with("type=\"row\""))
            .count(),
        2,
        "{kv:?}"
    );
    assert!(kv.contains(r#"value="line1\nline2""#), "{kv:?}");
    assert!(kv.contains(r#"value="back\\slash \"quoted\"""#), "{kv:?}");
}

#[test]
fn text_helpers_check_the_text_form_of_numeric_columns() {
    let dir = temp_dir();
    // CSV type inference makes `zip` and `score` numeric; row 2 has no zip.
    create_csv(
        dir.path(),
        "in.csv",
        "id,zip,score\n1,90210,1.5\n2,12345678,2.5\n3,,3.5\n",
    );
    let pipeline = r#"let V = import "validations.ncl" in
{
  version = "0.1.0",
  io = { input_files = ["in.csv"], output_file = "out.csv", output_format = "csv" },
  pipeline = [{
    id = "check",
    name = "Check",
    input_source = "original",
    transformations = [],
    validations = V.with_indices [
      (V.not_null "zip" "zip required") & { mode = "collect" },
      (V.max_length "zip" 5 "zip too long") & { mode = "collect" },
      (V.matches "zip" "^[0-9]{5}$" "zip format") & { mode = "collect" },
      (V.one_of "zip" ["90210"] "zip allowed") & { mode = "collect" },
      (V.not_null "score" "score required") & { mode = "collect" },
      (V.length_between "score" 3 3 "score width") & { mode = "collect" },
    ],
  }],
}"#;
    create_file(dir.path(), "rules.ncl", pipeline);

    let completed = cli()
        .args([
            "-p",
            "rules.ncl",
            "-i",
            "in.csv",
            "-o",
            "out.csv",
            "--validation-csv",
            "findings.csv",
            "--no-lazy",
        ])
        .current_dir(dir.path())
        .output_or_abort("run helper rules over numeric columns");

    assert_eq!(
        completed.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&completed.stderr)
    );
    let findings = read_text(&dir.path().join("findings.csv"), "read validation CSV");
    assert!(
        !findings.contains("execution error"),
        "every helper rule must run on a numeric column: {findings}"
    );
    // not_null: 1 finding; max_length, matches, one_of: 2 each (an oversized and a missing zip).
    assert_eq!(findings.lines().count(), 1 + 1 + 2 + 2 + 2, "{findings}");
    assert!(
        findings.contains(",zip,1,1,12345678,LENGTH(CAST(zip AS STRING)) <= 5,zip too long"),
        "a finding through a cast still names its column and cell: {findings}"
    );
}

#[test]
fn is_type_flags_values_that_do_not_parse_instead_of_failing_the_rule() {
    let dir = temp_dir();
    // Row 1 holds an impossible date, a datetime with a `T`, and a word that is no boolean.
    create_csv(
        dir.path(),
        "in.csv",
        "id,born,seen,active\n1,2024-01-05,2024-01-05 10:30:00,true\n2,2024-02-30,2024-01-05T10:30:00,maybe\n3,not a date,never,no\n",
    );
    let pipeline = r#"let V = import "validations.ncl" in
{
  version = "0.1.0",
  io = { input_files = ["in.csv"], output_file = "out.csv", output_format = "csv" },
  pipeline = [{
    id = "check",
    name = "Check",
    input_source = "original",
    transformations = [],
    validations = V.with_indices [
      (V.is_type "born" "date" "born must be a date") & { mode = "collect" },
      (V.is_type "seen" "datetime" "seen must be a datetime") & { mode = "collect" },
      (V.is_type "active" "boolean" "active must be a boolean") & { mode = "collect" },
    ],
  }],
}"#;
    create_file(dir.path(), "rules.ncl", pipeline);

    let completed = cli()
        .args([
            "-p",
            "rules.ncl",
            "-i",
            "in.csv",
            "-o",
            "out.csv",
            "--validation-csv",
            "findings.csv",
            "--no-lazy",
        ])
        .current_dir(dir.path())
        .output_or_abort("run type-check rules over text columns");

    assert_eq!(
        completed.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&completed.stderr)
    );
    let findings = read_text(&dir.path().join("findings.csv"), "read validation CSV");
    assert!(
        !findings.contains("execution error"),
        "a bad value must be flagged, not fail the rule: {findings}"
    );
    // born: 2 findings; seen: 2 (the `T` form and `never`); active: 1 (`maybe`).
    assert_eq!(findings.lines().count(), 1 + 2 + 2 + 1, "{findings}");
    for expected in [
        ",born,1,1,2024-02-30,IS_DATE(born),born must be a date",
        ",seen,1,1,2024-01-05T10:30:00,IS_DATETIME(seen),seen must be a datetime",
        ",active,1,1,maybe,IS_BOOLEAN(active),active must be a boolean",
    ] {
        assert!(findings.contains(expected), "{expected}: {findings}");
    }
}

#[test]
fn streaming_applies_the_collection_limit_across_the_run() {
    // The guide promises a streamed run records one detail for `max_errors_count = 1`, not one
    // per chunk, and the merged report gives the full total.
    let dir = temp_dir();
    let mut csv = String::from("n\n");
    for value in 1..=10 {
        csv.push_str(&format!("{value}\n"));
    }
    write_text(&dir.path().join("in.csv"), &csv, "write the streamed input");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "validation": { "max_errors_count": 1 },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                "transformations": [{ "type": "Filter", "column": "",
                    "where_clause": "n > 0", "description": "",
                    "enabled": true, "order": 0 }],
                "validations": [{ "name": "high", "column": "n",
                    "expression": "n > 100", "error_message": "high",
                    "severity": "error", "enabled": true, "order": 0,
                    "mode": "collect" }] }],
        })
        .to_string(),
        "write the streamed validation pipeline",
    );
    let run = |args: &[&str]| {
        std::fs::remove_file(dir.path().join("out.csv")).ok();
        std::fs::remove_file(dir.path().join("rep.csv")).ok();
        let output = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .arg("-p")
            .arg("p.json")
            .arg("--validation-csv")
            .arg("rep.csv")
            .args(args)
            .output_or_abort("run the streamed validation pipeline");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(output.status.code(), Some(0), "{log}");
        (read_text(&dir.path().join("rep.csv"), "read the validation report"), log)
    };

    let (in_memory_report, _) = run(&[]);
    let (streamed_report, streamed_log) = run(&["--enable-streaming", "--streaming-chunk-size", "2"]);
    assert!(
        streamed_log.contains("Processing in chunks"),
        "the run must stream: {streamed_log}"
    );
    assert_eq!(streamed_report, in_memory_report);
    assert_eq!(
        in_memory_report.lines().count(),
        2,
        "header plus one recorded detail: {in_memory_report}"
    );
    assert!(
        streamed_log.contains("of 10 and 0 total"),
        "the notice names the full total: {streamed_log}"
    );
}

#[test]
fn a_category_toggle_switched_off_fails_validate_and_the_run() {
    // `docs/validations.md` promises the load fails; only the run refused it, so `validate`
    // answered OK for a pipeline that could not execute.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "n\n1\n");
    for (field, value) in [
        ("validate_types", false),
        ("validate_ranges", false),
        ("validate_formats", false),
        ("validate_business_rules", false),
        ("validate_references", false),
    ] {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "validation": { field: value },
                "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                               "transformations": [] }],
            })
            .to_string(),
            "write a toggle pipeline",
        );
        std::fs::remove_file(dir.path().join("out.csv")).ok();
        let validated = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["validate", "-p", "p.json"])
            .output_or_abort("validate a category toggle");
        let ran = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run a category toggle");
        let message = format!(
            "Unsupported validation policy field '{field}': category-specific validation toggles are not mapped to node rules"
        );
        let validated_log = format!(
            "{}{}",
            String::from_utf8_lossy(&validated.stdout),
            String::from_utf8_lossy(&validated.stderr)
        );
        let ran_log = format!(
            "{}{}",
            String::from_utf8_lossy(&ran.stdout),
            String::from_utf8_lossy(&ran.stderr)
        );
        assert_eq!(validated.status.code(), Some(3), "{field}: {validated_log}");
        assert!(validated_log.contains(&message), "{field}: {validated_log}");
        assert_eq!(ran.status.code(), Some(3), "{field}: {ran_log}");
        assert!(ran_log.contains(&message), "{field}: {ran_log}");
        assert!(!dir.path().join("out.csv").exists(), "nothing is published");
    }

    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "validation": { "validate_types": true },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a default-toggle pipeline",
    );
    let validated = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["validate", "-p", "p.json"])
        .output_or_abort("validate the default toggle");
    assert!(validated.status.success(), "{}", String::from_utf8_lossy(&validated.stderr));
}

#[test]
fn fail_mode_keeps_the_true_total_when_details_are_truncated() {
    // `docs/validations.md`: a limit bounds the recorded details but every violation is
    // counted, and the fail-mode error names the total. The failure message used the number
    // of recorded details only.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "n\n0\n1\n2\n3\n");
    let run = |limit: u32| {
        let pipeline = format!(
            r#"let V = import "validations.ncl" in
{{
  version = "0.1.0",
  io = {{ input_files = ["in.csv"], output_file = "out.csv", output_format = "csv" }},
  validation = {{ max_errors_count = {limit} }},
  pipeline = [{{
    id = "check", name = "Check", input_source = "original", transformations = [],
    validations = V.with_indices [V.rule "big" "n > 100" "bad" {{ mode = "fail", description = "d" }}],
  }}],
}}"#
        );
        create_file(dir.path(), "rules.ncl", &pipeline);
        std::fs::remove_file(dir.path().join("out.csv")).ok();
        cli()
            .env_remove("RUST_LOG")
            .args(["-p", "rules.ncl"])
            .current_dir(dir.path())
            .output_or_abort("run a truncated fail-mode rule")
    };

    let single = run(1);
    let stderr = String::from_utf8_lossy(&single.stderr);
    assert_eq!(single.status.code(), Some(4), "{stderr}");
    assert!(
        stderr.contains("reported 4 fail-mode violation(s)"),
        "the error must name every violation, not the one recorded detail: {stderr}"
    );
    assert!(stderr.contains("first violation:"), "{stderr}");
    assert!(
        stderr.contains(
            "Validation details were truncated: reports list 1 error(s) and 0 warning(s) of 4 and 0 total"
        ),
        "{stderr}"
    );

    let pair = run(2);
    let stderr = String::from_utf8_lossy(&pair.stderr);
    assert_eq!(pair.status.code(), Some(4), "{stderr}");
    assert!(stderr.contains("reported 4 fail-mode violation(s)"), "{stderr}");
    assert!(stderr.contains("first violations:"), "{stderr}");
    assert!(
        stderr.contains(
            "Validation details were truncated: reports list 2 error(s) and 0 warning(s) of 4 and 0 total"
        ),
        "{stderr}"
    );
}

#[test]
fn range_and_length_helpers_reject_bounds_that_would_never_match_what_was_meant() {
    let dir = temp_dir();
    create_csv(
        dir.path(),
        "in.csv",
        "id,born,n\n1,2024-06-01,5\n2,2023-01-01,500\n",
    );
    let authoring = |rule: &str| {
        let pipeline = format!(
            r#"let V = import "validations.ncl" in
{{
  version = "0.1.0",
  io = {{ input_files = ["in.csv"], output_file = "out.csv", output_format = "csv" }},
  pipeline = [{{
    id = "check", name = "Check", input_source = "original", transformations = [],
    validations = V.with_indices [{rule}],
  }}],
}}"#
        );
        create_file(dir.path(), "rules.ncl", &pipeline);
        cli()
            .args([
                "-p",
                "rules.ncl",
                "-i",
                "in.csv",
                "-o",
                "out.csv",
                "--overwrite",
            ])
            .current_dir(dir.path())
            .output_or_abort("run a pipeline authored with a range or length helper")
    };

    // A date range written as text expanded to arithmetic (2024-01-01 is 2022) and
    // flagged every row, including the one inside the range.
    for (rule, message) in [
        (
            r#"V.in_range "born" "2024-01-01" "2024-12-31" "range""#,
            "expected a number",
        ),
        (
            r#"V.in_range "n" 100 0 "range""#,
            "minimum must not exceed maximum",
        ),
        (
            r#"V.max_length "n" "five" "length""#,
            "unsigned 32-bit character count",
        ),
        (
            r#"V.min_length "n" (-1) "length""#,
            "unsigned 32-bit character count",
        ),
        (
            r#"V.length_between "n" 5 1 "length""#,
            "minimum must not exceed maximum",
        ),
    ] {
        let refused = authoring(rule);
        let stderr = String::from_utf8_lossy(&refused.stderr);
        assert_eq!(refused.status.code(), Some(3), "{rule}: {stderr}");
        assert!(stderr.contains(message), "{rule}: {stderr}");
    }

    for rule in [
        r#"V.in_range "n" (-5) 5.5 "range""#,
        r#"V.length_between "n" 1 5 "length""#,
    ] {
        let accepted = authoring(rule);
        assert_eq!(
            accepted.status.code(),
            Some(0),
            "{rule}: {}",
            String::from_utf8_lossy(&accepted.stderr)
        );
    }
}
