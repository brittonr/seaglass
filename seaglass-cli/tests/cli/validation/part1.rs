// Integration tests for error paths and validation exports.
//
// Covers runtime errors, malformed input, and validation export flags.

// ---------------------------------------------------------------------------
// Runtime error: reference a nonexistent column
// ---------------------------------------------------------------------------

#[test]
fn runtime_error_nonexistent_column() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\n");
    let out = dir.path().join("out.csv");

    let config = PipelineConfig::csv_single(
        &csv,
        &out,
        NodeConfig::single(
            "n1",
            TransformConfig::simple("UpperCase", "nonexistent_col"),
        ),
    );
    let ncl = create_pipeline(dir.path(), &config);
    debug_assert!(
        ncl.exists(),
        "pipeline fixture should exist before error run"
    );
    let result = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");
    // Should fail — the column doesn't exist
    assert!(
        !result.status.success(),
        "nonexistent column should fail, but got success"
    );
}

#[test]
fn cli_runtime_failure_writes_failure_audit_receipt() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\n");
    let out = dir.path().join("out.csv");
    let receipt = dir.path().join("cli-failure-receipt.json");

    let config = PipelineConfig::csv_single(
        &csv,
        &out,
        NodeConfig::single(
            "n1",
            TransformConfig::simple("UpperCase", "nonexistent_col"),
        ),
    );
    let ncl = create_pipeline(dir.path(), &config);
    let result = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            "out.csv",
            "--audit-receipt",
            receipt.utf8_or_abort("convert receipt path to UTF-8"),
            "--execution-timestamp",
            "2026-05-05T00:00:00Z",
        ])
        .output_or_abort("run cli command");

    assert!(
        !result.status.success(),
        "nonexistent column should fail, but got success"
    );
    assert!(receipt.exists(), "CLI should write failure audit receipt");
    let receipt_json: serde_json::Value = must_ok(
        serde_json::from_str(&read_text(&receipt, "read CLI failure receipt")),
        "CLI failure receipt should be valid JSON",
    );
    assert_eq!(receipt_json["schema_version"], 3);
    assert!(
        receipt_json["failed_phase"].is_string(),
        "CLI receipt should name the failed phase"
    );
    assert!(
        receipt_json["pipeline_digest"]["hex"].is_string(),
        "CLI receipt should include the pipeline digest"
    );
}

/// Run `ToDate` over `column` of a two-row CSV whose cells are not dates and
/// return stderr plus the failure receipt.
fn failed_conversion_surfaces(column: &str) -> (std::process::ExitStatus, String, String) {
    let dir = temp_dir();
    let csv = create_csv(
        dir.path(),
        "in.csv",
        "name,password,nickname\nAda,hunter2-SECRET,ada-one\nBob,swordfish-SECRET,bob-two\n",
    );
    let config = PipelineConfig::csv_single(
        &csv,
        &dir.path().join("out.csv"),
        NodeConfig::single("n1", TransformConfig::simple("ToDate", column)),
    );
    create_pipeline(dir.path(), &config);
    let receipt = dir.path().join("failure-receipt.json");
    let result = cli()
        .current_dir(dir.path())
        .args([
            "-p",
            "pipeline.ncl",
            "-i",
            "in.csv",
            "-o",
            "out.csv",
            "--audit-receipt",
            "failure-receipt.json",
            "--execution-timestamp",
            "2026-05-05T00:00:00Z",
        ])
        .output_or_abort("run a failing conversion");
    let stderr = String::from_utf8_lossy(&result.stderr).into_owned();
    (
        result.status,
        stderr,
        read_text(&receipt, "read failure receipt"),
    )
}

#[test]
fn failed_conversion_does_not_echo_cells_of_a_credential_column() {
    let (status, stderr, receipt) = failed_conversion_surfaces("password");

    assert_eq!(status.code(), Some(4), "{stderr}");
    for (surface, text) in [("stderr", stderr.as_str()), ("receipt", receipt.as_str())] {
        assert!(
            !text.contains("hunter2-SECRET") && !text.contains("swordfish-SECRET"),
            "the {surface} quoted cells of a credential column: {text}"
        );
        assert!(
            text.contains("failed in column 'password'") && text.contains("[REDACTED]"),
            "the {surface} should still name the column and mark the mask: {text}"
        );
    }
}

#[test]
fn failed_conversion_still_quotes_cells_of_an_ordinary_column() {
    let (status, stderr, _receipt) = failed_conversion_surfaces("nickname");

    assert_eq!(status.code(), Some(4), "{stderr}");
    // The cast runs per parsed chunk, so either row can be the one reported.
    assert!(
        ["ada-one", "bob-two"]
            .iter()
            .any(|cell| stderr.contains(cell))
            && !stderr.contains("[REDACTED]"),
        "diagnostics for ordinary columns keep the offending cells: {stderr}"
    );
}

#[test]
fn a_matching_jsonl_pair_accepts_a_blank_line_in_memory_and_refuses_it_streamed() {
    // The NDJSON line protocol belongs to the source-bounded reader: a blank physical line
    // fails with its line number when streamed, while the eager reader skips it.
    let dir = temp_dir();
    write_text(
        &dir.path().join("in.jsonl"),
        "{\"n\": 1}\n\n{\"n\": 2}\n",
        "write an NDJSON file with a blank line",
    );
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": {
                "input_files": ["in.jsonl"],
                "input_format": "json",
                "output_file": "out.jsonl",
                "output_format": "json",
            },
            "pipeline": [{ "id": "a", "name": "A", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a matching JSONL pair",
    );

    let in_memory = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["-p", "p.json", "--overwrite"])
        .output_or_abort("run the pair in memory");
    assert!(
        in_memory.status.success(),
        "{}",
        String::from_utf8_lossy(&in_memory.stderr)
    );
    assert_eq!(
        read_text(&dir.path().join("out.jsonl"), "read the in-memory output"),
        "{\"n\":1}\n{\"n\":2}\n"
    );

    std::fs::remove_file(dir.path().join("out.jsonl")).expect("clear the in-memory output");
    let streamed = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["-p", "p.json", "--enable-streaming"])
        .output_or_abort("stream the pair");
    let stderr = String::from_utf8_lossy(&streamed.stderr);
    assert_eq!(streamed.status.code(), Some(4), "{stderr}");
    assert!(
        stderr.contains("NDJSON line 2 is empty; expected one JSON object"),
        "{stderr}"
    );
    assert!(
        !dir.path().join("out.jsonl").exists(),
        "a refused stream publishes nothing"
    );
}

#[test]
fn a_validation_csv_escapes_every_text_field_with_a_formula_leader() {
    // `docs/validations.md`: node names, reported values, messages, and warnings all get a
    // leading apostrophe when they begin with a formula leader, while row indices stay
    // numeric. `adapter/tests.rs` asserts only the policy name.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "s\n=1+1\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{
                "id": "n", "name": "=node", "input_source": "original", "transformations": [],
                "validations": [
                    { "name": "r", "column": "s", "expression": "s == 'plain'",
                      "error_message": "@msg", "severity": "error", "enabled": true,
                      "order": 0, "mode": "collect" },
                    { "name": "w", "column": "s", "expression": "s == 'plain'",
                      "error_message": "-warn", "severity": "warning", "enabled": true,
                      "order": 1, "mode": "warn" },
                ],
            }],
        })
        .to_string(),
        "write a pipeline whose report fields lead with formula characters",
    );

    let run = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["-p", "p.json", "--validation-csv", "v.csv", "--overwrite"])
        .output_or_abort("run a pipeline with formula-leading report fields");
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(
        read_text(&dir.path().join("v.csv"), "read the validation report"),
        "node_id,node_name,column,row,original_row,value,condition,message,rule\n\
         n,'=node,s,0,0,'=1+1,s == 'plain','@msg,\n\
         ,,s,0,0,,,'-warn,w\n"
    );
}

#[test]
fn duplicate_rule_names_on_one_node_are_refused() {
    // The Nickel contract refuses two rules with one name, but the JSON loader accepted them and
    // the summary then merged both rules into one line keyed by the shared name
    // (`id > 100: 4 violation(s)`), hiding that two rules ran.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id\n1\n2\n");
    let rule = |expression: &str, order: u32| {
        serde_json::json!({
            "name": "dup", "column": "id", "expression": expression,
            "error_message": "out of range", "severity": "error", "enabled": true,
            "order": order, "mode": "collect",
        })
    };
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{
                "id": "a", "name": "A", "input_source": "original", "transformations": [],
                "validations": [rule("id > 100", 0), rule("id > 101", 1)],
            }],
        })
        .to_string(),
        "write a pipeline with two same-named rules",
    );
    let expected = "validations[1].name duplicates validation name 'dup' on node 'a'";
    for args in [
        ["validate", "-p", "p.json"],
        ["-p", "p.json", "--overwrite"],
    ] {
        let out = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(args)
            .output_or_abort("load a pipeline with duplicate rule names");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(out.status.code(), Some(3), "{log}");
        assert!(log.contains(expected), "{log}");
    }
    assert!(
        !dir.path().join("out.csv").exists(),
        "a refused pipeline publishes nothing"
    );
}

#[test]
fn an_unmatched_input_needs_an_upstream_split() {
    // The executor failed with `Node 'n0' has no split unmatched output for node 'N1'` after
    // `validate` answered OK; an unmatched output exists only when the source node runs an
    // enabled ConditionalSplit.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id\n1\n2\n");
    let write = |split: Option<&str>| {
        let transformations: Vec<serde_json::Value> = split
            .into_iter()
            .map(|condition| {
                serde_json::json!({
                    "type": "ConditionalSplit", "column": "*", "description": "",
                    "enabled": true, "params": { "where_clause": condition }, "order": 0,
                })
            })
            .collect();
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": [
                    { "id": "n0", "name": "N0", "input_source": "original",
                      "transformations": transformations },
                    { "id": "n1", "name": "N1", "input_source": "n0:unmatched",
                      "transformations": [], "validations": [{
                          "name": "positive", "column": "id", "expression": "id > 0",
                          "error_message": "positive", "severity": "error",
                          "enabled": true, "order": 0, "mode": "collect",
                      }] },
                ],
            })
            .to_string(),
            "write a pipeline that reads an unmatched output",
        );
    };
    let run = || {
        let validated = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["validate", "-p", "p.json"])
            .output_or_abort("validate an unmatched input");
        let ran = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run an unmatched input");
        (
            validated.status.code(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&validated.stdout),
                String::from_utf8_lossy(&validated.stderr)
            ),
            ran.status.code(),
        )
    };

    write(None);
    let (validate_code, log, run_code) = run();
    assert_eq!(validate_code, Some(3), "{log}");
    assert!(
        log.contains(
            "Node 'n1' reads the unmatched output of node 'n0', which has no enabled ConditionalSplit"
        ),
        "{log}"
    );
    assert_eq!(run_code, Some(3));

    write(Some("id > 1"));
    let (validate_code, log, run_code) = run();
    assert_eq!(validate_code, Some(0), "{log}");
    assert_eq!(run_code, Some(0));
    assert_eq!(
        read_text(
            &dir.path().join("out.csv"),
            "read the unmatched branch output"
        ),
        "id\n1\n"
    );
}

#[test]
fn a_sql_additional_table_must_name_an_existing_node() {
    // The executor failed only when the query ran:
    // `Node 'missing' not found in execution context for table 'extra'`.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id,g\n1,a\n");
    let write = |with_source: bool| {
        let mut pipeline = vec![serde_json::json!({
            "id": "n0", "name": "N0", "input_source": "original",
            "transformations": [{
                "type": "SqlQuery", "column": "*", "description": "", "enabled": true,
                "params": {
                    "query": "SELECT * FROM extra",
                    "additional_tables": "{\"extra\":\"missing\"}",
                },
                "order": 0,
            }],
        })];
        if with_source {
            pipeline.push(serde_json::json!({
                "id": "missing", "name": "S", "input_source": "original",
                "transformations": [{
                    "type": "Trim", "column": "g", "description": "",
                    "enabled": true, "params": null, "order": 0,
                }],
            }));
        }
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": pipeline,
            })
            .to_string(),
            "write a SQL pipeline with an additional table",
        );
    };
    let run = || {
        let validated = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["validate", "-p", "p.json"])
            .output_or_abort("validate an additional-table mapping");
        let ran = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run an additional-table mapping");
        (
            validated.status.code(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&validated.stdout),
                String::from_utf8_lossy(&validated.stderr)
            ),
            ran.status.code(),
        )
    };

    write(false);
    let (validate_code, log, run_code) = run();
    assert_eq!(validate_code, Some(3), "{log}");
    assert!(
        log.contains("SqlQuery additional_tables table 'extra' maps to missing node 'missing'"),
        "{log}"
    );
    assert_eq!(run_code, Some(3));

    write(true);
    let (validate_code, log, run_code) = run();
    assert_eq!(validate_code, Some(0), "{log}");
    assert_eq!(run_code, Some(0));
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the SQL output"),
        "id,g\n1,a\n"
    );
}

#[test]
fn a_sql_table_name_must_be_nonempty_and_unmapped() {
    // An empty `table_name` tripped the engine's `SQL table name must not be empty` debug
    // assertion (exit 101), and a name the mapping also uses silently replaced the node input.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id,g\n1,a\n");
    let write = |nodes: serde_json::Value| {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": nodes,
            })
            .to_string(),
            "write a SQL pipeline with a table name",
        );
    };
    let run = || {
        let validated = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["validate", "-p", "p.json"])
            .output_or_abort("validate a SQL table name");
        let ran = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run a SQL table name");
        (
            validated.status.code(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&validated.stdout),
                String::from_utf8_lossy(&validated.stderr)
            ),
            ran.status.code(),
        )
    };

    write(serde_json::json!([{
        "id": "n0", "name": "N0", "input_source": "original",
        "transformations": [{
            "type": "SqlQuery", "column": "*", "description": "", "enabled": true,
            "params": { "query": "SELECT * FROM input", "table_name": " " }, "order": 0,
        }],
    }]));
    let (validate_code, log, run_code) = run();
    assert_eq!(validate_code, Some(3), "{log}");
    assert!(
        log.contains("SqlQuery parameter 'table_name': must not be empty"),
        "{log}"
    );
    assert_eq!(run_code, Some(3), "the run must not panic: {log}");

    write(serde_json::json!([
        { "id": "r", "name": "R", "input_source": "original", "transformations": [] },
        {
            "id": "n0", "name": "N0", "input_source": "original",
            "transformations": [{
                "type": "SqlQuery", "column": "*", "description": "", "enabled": true,
                "params": {
                    "query": "SELECT * FROM src",
                    "table_name": "SRC",
                    "additional_tables": "{\"src\":\"r\"}",
                },
                "order": 0,
            }],
        },
    ]));
    let (validate_code, log, run_code) = run();
    assert_eq!(validate_code, Some(3), "{log}");
    assert!(
        log.contains("SqlQuery parameter 'table_name': 'SRC' is also mapped in additional_tables"),
        "{log}"
    );
    assert_eq!(run_code, Some(3));
    assert!(!dir.path().join("out.csv").exists(), "nothing is published");
}

#[test]
fn join_keys_and_join_type_agree_with_the_executor() {
    // A key-count mismatch and empty key lists failed only when the join ran; the executor
    // lowercases `join_type` and reads `outer`, which the case-sensitive contract rejected.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id,k\n1,a\n2,b\n");
    let write = |params: serde_json::Value| {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": [
                    { "id": "r", "name": "R", "input_source": "original",
                      "transformations": [] },
                    { "id": "j", "name": "J", "input_source": "original", "join_source": "r",
                      "transformations": [{
                          "type": "Join", "column": "*", "description": "", "enabled": true,
                          "params": params, "order": 0,
                      }] },
                ],
            })
            .to_string(),
            "write a join pipeline",
        );
    };
    let run = || {
        let validated = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["validate", "-p", "p.json"])
            .output_or_abort("validate a join");
        let ran = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run a join");
        (
            validated.status.code(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&validated.stdout),
                String::from_utf8_lossy(&validated.stderr)
            ),
            ran.status.code(),
        )
    };

    write(serde_json::json!({
        "join_type": "inner", "left_on": "[\"id\"]", "right_on": "[\"id\",\"k\"]",
    }));
    let (validate_code, log, run_code) = run();
    assert_eq!(validate_code, Some(3), "{log}");
    assert!(
        log.contains("left_on has 1 keys but right_on has 2 keys — they must match"),
        "{log}"
    );
    assert_eq!(run_code, Some(3));

    write(serde_json::json!({
        "join_type": "inner", "left_on": "[]", "right_on": "[]",
    }));
    let (validate_code, log, run_code) = run();
    assert_eq!(validate_code, Some(3), "{log}");
    assert!(
        log.contains("at least one join key column is required"),
        "{log}"
    );
    assert_eq!(run_code, Some(3));

    // A cross join ignores its key lists, and the contract ignores the case of `join_type`.
    write(serde_json::json!({
        "join_type": "CROSS", "left_on": "[\"id\"]", "right_on": "[\"id\",\"k\"]",
    }));
    let (validate_code, log, run_code) = run();
    assert_eq!(validate_code, Some(0), "{log}");
    assert_eq!(run_code, Some(0));

    // `outer` is `full` in the executor.
    write(serde_json::json!({
        "join_type": "outer", "left_on": "[\"id\"]", "right_on": "[\"id\"]",
    }));
    let (validate_code, log, run_code) = run();
    assert_eq!(validate_code, Some(0), "{log}");
    assert_eq!(run_code, Some(0));
}

#[test]
fn a_filter_pattern_is_compiled_when_the_predicate_is_validated() {
    // The loader parsed the predicate but did not translate it, so `g MATCHES '('` passed
    // `validate` and failed only when a row was evaluated.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id,g\n1,ada\n2,bob\n");
    let write = |predicate: &str| {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": [{
                    "id": "n0", "name": "N0", "input_source": "original",
                    "transformations": [{
                        "type": "Filter", "column": "", "description": "", "enabled": true,
                        "params": { "where_clause": predicate }, "order": 0,
                    }],
                }],
            })
            .to_string(),
            "write a filter predicate",
        );
    };
    let run = || {
        let validated = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["validate", "-p", "p.json"])
            .output_or_abort("validate a filter predicate");
        let ran = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run a filter predicate");
        (
            validated.status.code(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&validated.stdout),
                String::from_utf8_lossy(&validated.stderr)
            ),
            ran.status.code(),
        )
    };

    write("g MATCHES '('");
    let (validate_code, log, run_code) = run();
    assert_eq!(validate_code, Some(3), "{log}");
    assert!(log.contains("Invalid regex pattern"), "{log}");
    assert_eq!(run_code, Some(3));

    write("g MATCHES 'a.*'");
    let (validate_code, log, run_code) = run();
    assert_eq!(validate_code, Some(0), "{log}");
    assert_eq!(run_code, Some(0));
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the filtered output"),
        "id,g\n1,ada\n"
    );
}

#[test]
fn expression_parameters_are_translated_at_load() {
    // The loader parsed expressions only, so an unknown function, an invalid MATCHES pattern,
    // and a literal zero divisor reached the executor (`Failed to create transformation
    // expression`, exit 4).
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id,g\n1,ada\n2,bob\n");
    let write = |expression: &str| {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": [{
                    "id": "n0", "name": "N0", "input_source": "original",
                    "transformations": [{
                        "type": "ComputedColumn", "column": "", "description": "",
                        "enabled": true,
                        "params": { "expression": expression, "output_column": "x" },
                        "order": 0,
                    }],
                }],
            })
            .to_string(),
            "write a computed column",
        );
    };
    let run = || {
        let validated = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["validate", "-p", "p.json"])
            .output_or_abort("validate an expression");
        let ran = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run an expression");
        (
            validated.status.code(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&validated.stdout),
                String::from_utf8_lossy(&validated.stderr)
            ),
            ran.status.code(),
        )
    };

    for (expression, expected) in [
        ("g MATCHES '('", "Invalid regex pattern"),
        ("no_such_fn(id)", "Unknown function"),
        ("id / 0", "Division by zero"),
    ] {
        write(expression);
        let (validate_code, log, run_code) = run();
        assert_eq!(validate_code, Some(3), "{expression}: {log}");
        assert!(log.contains(expected), "{expression}: {log}");
        assert_eq!(run_code, Some(3), "{expression}");
    }

    write("id + 1");
    let (validate_code, log, run_code) = run();
    assert_eq!(validate_code, Some(0), "{log}");
    assert_eq!(run_code, Some(0));
    let output = read_text(&dir.path().join("out.csv"), "read the computed column");
    assert!(output.contains("x"), "{output}");
    assert!(output.contains("2") && output.contains("3"), "{output}");
}

#[test]
fn a_star_is_refused_as_a_column_list_entry() {
    // Polars read `"*"` in a list as a wildcard: `Sort` sorted by every column, while
    // `Deduplicate` and the join keys failed with `column '*' not found`.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id,g\n1,ada\n2,bob\n");
    let write = |transformations: serde_json::Value| {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": [{ "id": "n0", "name": "N0", "input_source": "original",
                               "transformations": transformations }],
            })
            .to_string(),
            "write a star-list pipeline",
        );
    };
    let transform = |type_name: &str, params: serde_json::Value| {
        serde_json::json!([{
            "type": type_name, "column": "*", "description": "", "enabled": true,
            "params": params, "order": 0,
        }])
    };
    let run = || {
        let validated = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["validate", "-p", "p.json"])
            .output_or_abort("validate a star list");
        let ran = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run a star list");
        (
            validated.status.code(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&validated.stdout),
                String::from_utf8_lossy(&validated.stderr)
            ),
            ran.status.code(),
        )
    };

    for (label, transformations) in [
        (
            "Sort.columns",
            transform("Sort", serde_json::json!({ "columns": "[\"*\"]" })),
        ),
        (
            "Sort.by",
            transform(
                "Sort",
                serde_json::json!({ "by": "[\"*\"]", "descending": "[\"false\"]" }),
            ),
        ),
        (
            "Deduplicate.columns",
            transform("Deduplicate", serde_json::json!({ "columns": "[\"*\"]" })),
        ),
        (
            "Aggregate.group_by",
            transform(
                "Aggregate",
                serde_json::json!({
                    "group_by": "[\"*\"]",
                    "aggregations": "[{\"column\":\"id\",\"function\":\"count\",\"alias\":\"n\"}]",
                }),
            ),
        ),
        (
            "GroupBy.columns",
            transform(
                "GroupBy",
                serde_json::json!({
                    "columns": "[\"*\"]",
                    "aggregations": "[{\"column\":\"id\",\"function\":\"count\",\"alias\":\"n\"}]",
                }),
            ),
        ),
    ] {
        write(transformations);
        let (validate_code, log, run_code) = run();
        assert_eq!(validate_code, Some(3), "{label}: {log}");
        assert!(log.contains("whole-row placeholder"), "{label}: {log}");
        assert_eq!(run_code, Some(3), "{label}");
    }

    // The count-all-rows aggregation keeps its `*` and a real column list still runs.
    write(transform(
        "Aggregate",
        serde_json::json!({
            "group_by": "[\"g\"]",
            "aggregations": "[{\"column\":\"*\",\"function\":\"count\",\"alias\":\"n\"}]",
        }),
    ));
    let (validate_code, log, run_code) = run();
    assert_eq!(validate_code, Some(0), "{log}");
    assert_eq!(run_code, Some(0));
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the aggregate output"),
        "g,n\nada,1\nbob,1\n"
    );
}

#[test]
fn duplicate_group_and_join_keys_are_refused_at_load() {
    // Polars refused both only when the frame was collected: `group_by keys contained
    // duplicate output name 'g'` and `joining with repeated key names`.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id,g\n1,ada\n2,bob\n");
    let transform = |type_name: &str, params: serde_json::Value| {
        serde_json::json!([{
            "type": type_name, "column": "*", "description": "", "enabled": true,
            "params": params, "order": 0,
        }])
    };
    let write = |transformations: serde_json::Value, join: bool| {
        let mut nodes = vec![serde_json::json!({
            "id": "n0", "name": "N0", "input_source": "original",
            "transformations": transformations,
        })];
        if join {
            nodes = vec![
                serde_json::json!({ "id": "r", "name": "R", "input_source": "original",
                                    "transformations": [] }),
                serde_json::json!({
                    "id": "n0", "name": "N0", "input_source": "original", "join_source": "r",
                    "transformations": transformations,
                }),
            ];
        }
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": nodes,
            })
            .to_string(),
            "write a duplicate-key pipeline",
        );
    };
    let run = || {
        let validated = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["validate", "-p", "p.json"])
            .output_or_abort("validate duplicate keys");
        let ran = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run duplicate keys");
        (
            validated.status.code(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&validated.stdout),
                String::from_utf8_lossy(&validated.stderr)
            ),
            ran.status.code(),
        )
    };

    for (label, transformations) in [
        (
            "Aggregate.group_by",
            transform(
                "Aggregate",
                serde_json::json!({
                    "group_by": "[\"g\",\"g\"]",
                    "aggregations": "[{\"column\":\"id\",\"function\":\"count\",\"alias\":\"n\"}]",
                }),
            ),
        ),
        (
            "GroupBy.columns",
            transform(
                "GroupBy",
                serde_json::json!({
                    "columns": "[\"g\",\"g\"]",
                    "aggregations": "[{\"column\":\"id\",\"function\":\"count\",\"alias\":\"n\"}]",
                }),
            ),
        ),
    ] {
        write(transformations, false);
        let (validate_code, log, run_code) = run();
        assert_eq!(validate_code, Some(3), "{label}: {log}");
        assert!(
            log.contains("grouping column 'g' is listed more than once"),
            "{label}: {log}"
        );
        assert_eq!(run_code, Some(3), "{label}");
    }

    let duplicate_join = serde_json::json!([{
        "type": "Join", "column": "*", "description": "", "enabled": true,
        "params": { "left_on": "[\"id\"]", "right_on": "[\"id\",\"id\"]" }, "order": 0,
    }]);
    write(duplicate_join, true);
    let (validate_code, log, run_code) = run();
    assert_eq!(validate_code, Some(3), "{log}");
    assert!(
        log.contains("join key 'id' is listed more than once"),
        "{log}"
    );
    assert_eq!(run_code, Some(3));

    // The unique lists still run.
    write(
        transform(
            "Aggregate",
            serde_json::json!({
                "group_by": "[\"g\"]",
                "aggregations": "[{\"column\":\"id\",\"function\":\"count\",\"alias\":\"n\"}]",
            }),
        ),
        false,
    );
    let (validate_code, log, run_code) = run();
    assert_eq!(validate_code, Some(0), "{log}");
    assert_eq!(run_code, Some(0));
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the aggregate output"),
        "g,n\nada,1\nbob,1\n"
    );
}

#[test]
fn an_export_overwrite_must_be_a_boolean() {
    // The executor read `overwrite` when the export ran, so a non-boolean passed `validate`
    // and failed with `invalid 'overwrite' value 'maybe'` (exit 4).
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id,g\n1,ada\n");
    let write = |overwrite: &str| {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": [{
                    "id": "n0", "name": "N0", "input_source": "original",
                    "transformations": [{
                        "type": "Export", "column": "*", "description": "", "enabled": true,
                        "params": {
                            "output_path": "side.csv",
                            "format": "csv",
                            "csv_delimiter": "comma",
                            "overwrite": overwrite,
                        },
                        "order": 0,
                    }],
                }],
            })
            .to_string(),
            "write an export with an overwrite value",
        );
    };
    let run = || {
        let validated = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["validate", "-p", "p.json"])
            .output_or_abort("validate an export overwrite");
        let ran = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run an export overwrite");
        (
            validated.status.code(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&validated.stdout),
                String::from_utf8_lossy(&validated.stderr)
            ),
            ran.status.code(),
        )
    };

    for value in ["maybe", "TRUE"] {
        write(value);
        let (validate_code, log, run_code) = run();
        assert_eq!(validate_code, Some(3), "{value}: {log}");
        assert!(
            log.contains("Export parameter 'overwrite': must be 'true' or 'false'"),
            "{value}: {log}"
        );
        assert_eq!(run_code, Some(3), "{value}");
    }
    assert!(
        !dir.path().join("side.csv").exists(),
        "nothing is published"
    );

    write("true");
    let (validate_code, log, run_code) = run();
    assert_eq!(validate_code, Some(0), "{log}");
    assert_eq!(run_code, Some(0));
    assert_eq!(
        read_text(&dir.path().join("side.csv"), "read the exported side file"),
        "id,g\n1,ada\n"
    );
}

#[test]
fn other_column_must_name_a_column() {
    // `DateDiff`/`Concatenate` read `other_column` as a column name: an empty value failed at
    // collection (`unable to find column ""`) and `*` expanded as a wildcard.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "start,end\n2024-01-01,2024-01-10\n");
    let write = |type_name: &str, other: &str| {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": [{
                    "id": "n0", "name": "N0", "input_source": "original",
                    "transformations": [{
                        "type": type_name, "column": "start", "description": "",
                        "enabled": true, "params": { "other_column": other }, "order": 0,
                    }],
                }],
            })
            .to_string(),
            "write an other_column pipeline",
        );
    };
    let run = || {
        let validated = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["validate", "-p", "p.json"])
            .output_or_abort("validate other_column");
        let ran = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run other_column");
        (
            validated.status.code(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&validated.stdout),
                String::from_utf8_lossy(&validated.stderr)
            ),
            ran.status.code(),
        )
    };

    for type_name in ["DateDiff", "Concatenate"] {
        for (other, expected) in [("", "must name a column"), ("*", "whole-row placeholder")] {
            write(type_name, other);
            let (validate_code, log, run_code) = run();
            assert_eq!(validate_code, Some(3), "{type_name} {other:?}: {log}");
            assert!(log.contains(expected), "{type_name} {other:?}: {log}");
            assert_eq!(run_code, Some(3), "{type_name} {other:?}");
        }
    }

    write("DateDiff", "end");
    let (validate_code, log, run_code) = run();
    assert_eq!(validate_code, Some(0), "{log}");
    assert_eq!(run_code, Some(0));
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the date difference"),
        "start,end\n9,2024-01-10\n"
    );
}

#[test]
fn a_star_is_refused_as_an_output_column_name() {
    // These published a column literally named `*` (validate 0, run 0) while every column
    // field and list refuses the placeholder.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id,v\n1,10\n");
    let write = |transformations: serde_json::Value| {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": [{ "id": "n0", "name": "N0", "input_source": "original",
                               "transformations": transformations }],
            })
            .to_string(),
            "write a star output-name pipeline",
        );
    };
    let run = || {
        let validated = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["validate", "-p", "p.json"])
            .output_or_abort("validate a star output name");
        let ran = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run a star output name");
        (
            validated.status.code(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&validated.stdout),
                String::from_utf8_lossy(&validated.stderr)
            ),
            ran.status.code(),
        )
    };
    let cases = [
        serde_json::json!([{
            "type": "ComputedColumn", "column": "", "description": "", "enabled": true,
            "params": { "expression": "id + 1", "output_column": "*" }, "order": 0,
        }]),
        serde_json::json!([{
            "type": "RenameColumn", "column": "v", "description": "", "enabled": true,
            "params": { "new_name": "*" }, "order": 0,
        }]),
        serde_json::json!([{
            "type": "Aggregate", "column": "*", "description": "", "enabled": true,
            "params": {
                "group_by": "[]",
                "aggregations": "[{\"column\":\"id\",\"function\":\"count\",\"alias\":\"*\"}]",
            },
            "order": 0,
        }]),
        serde_json::json!([{
            "type": "UpperCase", "column": "v", "description": "", "enabled": true,
            "params": null, "output_mode": { "customcolumn": "*" }, "order": 0,
        }]),
    ];
    for (index, transformations) in cases.into_iter().enumerate() {
        write(transformations);
        let (validate_code, log, run_code) = run();
        assert_eq!(validate_code, Some(3), "case {index}: {log}");
        assert!(log.contains("whole-row placeholder"), "case {index}: {log}");
        assert_eq!(run_code, Some(3), "case {index}");
    }

    write(serde_json::json!([{
        "type": "ComputedColumn", "column": "", "description": "", "enabled": true,
        "params": { "expression": "id + 1", "output_column": "x" }, "order": 0,
    }]));
    let (validate_code, log, run_code) = run();
    assert_eq!(validate_code, Some(0), "{log}");
    assert_eq!(run_code, Some(0));
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the computed column"),
        "id,v,x\n1,10,2\n"
    );
}

#[cfg(unix)]
#[test]
fn validate_reports_a_broken_input_symlink_as_missing() {
    let dir = temp_dir();
    std::os::unix::fs::symlink(dir.path().join("missing.csv"), dir.path().join("link.csv"))
        .expect("create broken input symlink");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["link.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a pipeline with a broken input symlink",
    );

    let output = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["validate", "-p", "p.json"])
        .output_or_abort("validate a broken input symlink");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    assert!(
        stderr.contains("Input file not found: 'link.csv'"),
        "{stderr}"
    );
}

#[cfg(unix)]
#[test]
fn validate_allows_an_input_symlink_into_another_inputs_directory() {
    let dir = temp_dir();
    let nested = dir.path().join("nested");
    std::fs::create_dir(&nested).expect("create nested input directory");
    write_text(
        &dir.path().join("real.csv"),
        "a\n1\n",
        "write the real input",
    );
    std::os::unix::fs::symlink(dir.path().join("real.csv"), nested.join("link.csv"))
        .expect("create input symlink into another input's directory");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": {
                "input_files": ["real.csv", "nested/link.csv"],
                "output_file": "out.csv",
            },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a pipeline with an input symlink into another input directory",
    );

    let output = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["validate", "-p", "p.json"])
        .output_or_abort("validate an input symlink into another input directory");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");

    let ran = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["-p", "p.json", "--overwrite"])
        .output_or_abort("run an input symlink into another input directory");
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the sibling-input output"),
        "a\n1\n1\n"
    );
}

#[cfg(unix)]
#[test]
fn validate_refuses_an_input_symlink_that_escapes() {
    let dir = temp_dir();
    let outside = temp_dir();
    let real = outside.path().join("real.csv");
    write_text(&real, "a\n1\n", "write the outside input");
    std::os::unix::fs::symlink(&real, dir.path().join("link.csv"))
        .expect("create escaping input symlink");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["link.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a pipeline with an escaping input symlink",
    );

    let output = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["validate", "-p", "p.json"])
        .output_or_abort("validate an escaping input symlink");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stderr}");
    assert!(
        stderr.contains("Input path 'link.csv' is outside approved roots"),
        "{stderr}"
    );
    assert!(
        !stderr.contains(&outside.path().to_string_lossy().into_owned()),
        "the policy diagnostic must not leak the outside path: {stderr}"
    );

    let ran = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["-p", "p.json", "--overwrite"])
        .output_or_abort("run an escaping input symlink");
    let stderr = String::from_utf8_lossy(&ran.stderr);
    assert_eq!(ran.status.code(), Some(4), "{stderr}");
    assert!(
        stderr.contains("Input path 'link.csv' is outside approved roots"),
        "the run diagnostic must name the policy, not a withheld message: {stderr}"
    );
    assert!(!stderr.contains("withheld"), "{stderr}");

    let headless = std::process::Command::new(env!("CARGO_BIN_EXE_seaglass-run"))
        .current_dir(dir.path())
        .env_remove("RUST_LOG")
        .args(["--pipeline", "p.json", "--overwrite"])
        .output_or_abort("run the headless runner with an escaping input symlink");
    let stderr = String::from_utf8_lossy(&headless.stderr);
    assert_eq!(headless.status.code(), Some(4), "{stderr}");
    assert!(
        stderr.contains("Input path 'link.csv' is outside approved roots"),
        "{stderr}"
    );
    assert!(!stderr.contains("withheld"), "{stderr}");
}

#[test]
fn run_refuses_an_output_parent_that_is_a_file_before_execution() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "a\n1\n");
    write_text(
        &dir.path().join("notdir"),
        "file, not a directory\n",
        "create an output parent that is a file",
    );
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "notdir/out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a pipeline under a file parent",
    );

    for args in [
        vec!["-p", "p.json", "--overwrite"],
        vec!["-p", "p.json", "--overwrite", "-o", "notdir/override.csv"],
    ] {
        let output = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(&args)
            .output_or_abort("run under a file parent");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(4), "{args:?}: {stderr}");
        assert!(
            stderr.contains("Output parent is not a directory"),
            "{args:?}: {stderr}"
        );
    }
    assert!(!dir.path().join("notdir").is_dir());
}

#[test]
fn validate_warns_about_a_header_only_csv() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{
                "id": "n0", "name": "N", "input_source": "original", "transformations": [],
            }],
        })
        .to_string(),
        "write a pipeline with a header-only CSV",
    );

    let output = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["validate", "-p", "p.json"])
        .output_or_abort("validate a header-only CSV");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    assert!(
        stderr.contains("has no data rows"),
        "validate must surface the header-only warning: {stderr}"
    );
}

#[test]
fn validate_warns_when_every_csv_input_is_header_only() {
    let dir = temp_dir();
    create_csv(dir.path(), "a.csv", "id\n");
    create_csv(dir.path(), "b.csv", "id\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["a.csv", "b.csv"], "output_file": "out.csv" },
            "pipeline": [{
                "id": "n0", "name": "N", "input_source": "original", "transformations": [],
            }],
        })
        .to_string(),
        "write a pipeline with two header-only CSVs",
    );

    let output = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["validate", "-p", "p.json"])
        .output_or_abort("validate two header-only CSVs");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    assert_eq!(
        stderr.matches("has no data rows").count(),
        2,
        "both empty inputs must be named: {stderr}"
    );

    create_csv(dir.path(), "b.csv", "id\n1\n");
    let output = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["validate", "-p", "p.json"])
        .output_or_abort("validate a mixed empty/populated input");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    assert!(
        !stderr.contains("has no data rows"),
        "a header-only file adopting types must stay quiet: {stderr}"
    );
}

#[test]
fn validate_header_only_scan_understands_quoted_multiline_headers() {
    let dir = temp_dir();
    write_text(
        &dir.path().join("in.csv"),
        "\"a\nb\",c\n1,2\n",
        "write a quoted multiline header with data",
    );
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{
                "id": "n0", "name": "N", "input_source": "original", "transformations": [],
            }],
        })
        .to_string(),
        "write a pipeline with a quoted multiline header",
    );
    let output = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["validate", "-p", "p.json"])
        .output_or_abort("validate a quoted multiline header with data");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    assert!(
        !stderr.contains("has no data rows"),
        "data after a quoted multiline header must not warn: {stderr}"
    );

    write_text(
        &dir.path().join("in.csv"),
        "\"a\nb\",c\n",
        "write a quoted multiline header without data",
    );
    let output = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["validate", "-p", "p.json"])
        .output_or_abort("validate a quoted multiline header without data");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    assert!(
        stderr.contains("has no data rows"),
        "a header-only quoted multiline file must warn: {stderr}"
    );
}

#[test]
fn validate_suppresses_csv_warnings_when_another_input_is_invalid() {
    let dir = temp_dir();
    create_csv(dir.path(), "a.csv", "id,id\n1,2\n");
    std::fs::write(dir.path().join("b.csv"), [0_u8, 1, 2]).expect("write binary second input");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["a.csv", "b.csv"], "output_file": "out.csv" },
            "pipeline": [{
                "id": "n0", "name": "N", "input_source": "original", "transformations": [],
            }],
        })
        .to_string(),
        "write a pipeline with a warning input and a binary input",
    );

    let output = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["validate", "-p", "p.json"])
        .output_or_abort("validate mixed warning and binary inputs");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stderr}");
    assert!(!stderr.contains("repeats the column name"), "{stderr}");
}

#[test]
fn validate_does_not_warn_header_only_before_binary_rejection() {
    let dir = temp_dir();
    std::fs::write(dir.path().join("in.csv"), [0_u8, 1, 2, 3]).expect("write binary CSV input");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{
                "id": "n0", "name": "N", "input_source": "original", "transformations": [],
            }],
        })
        .to_string(),
        "write a pipeline with binary CSV input",
    );

    let output = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["validate", "-p", "p.json"])
        .output_or_abort("validate a binary CSV input");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stderr}");
    assert!(!stderr.contains("has no data rows"), "{stderr}");
}

#[test]
fn validate_warns_about_repeated_csv_headers() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id,id\n1,2\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{
                "id": "n0", "name": "N", "input_source": "original", "transformations": [],
            }],
        })
        .to_string(),
        "write a pipeline with repeated CSV headers",
    );

    let output = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["validate", "-p", "p.json"])
        .output_or_abort("validate repeated CSV headers");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    assert!(
        stderr.contains("repeats the column name 'id'"),
        "validate must surface the runtime header warning: {stderr}"
    );
}

#[cfg(unix)]
#[test]
fn validate_refuses_an_export_parent_symlink_that_escapes() {
    let dir = temp_dir();
    let outside = temp_dir();
    create_csv(dir.path(), "in.csv", "id\n1\n");
    std::os::unix::fs::symlink(outside.path(), dir.path().join("escape"))
        .expect("create escaping parent symlink");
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
                        "output_path": "escape/out.csv",
                        "format": "csv",
                        "csv_delimiter": "comma",
                    },
                    "order": 0,
                }],
            }],
        })
        .to_string(),
        "write an export through an escaping symlink",
    );

    let output = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["validate", "-p", "p.json"])
        .output_or_abort("validate an export through an escaping symlink");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stderr}");
    assert!(
        stderr.contains("output path escapes the allowed output root"),
        "{stderr}"
    );
}

#[test]
fn validate_refuses_an_export_parent_that_is_a_file() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id\n1\n");
    write_text(
        &dir.path().join("notdir"),
        "file, not a directory\n",
        "create an Export parent that is a file",
    );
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
                        "output_path": "notdir/out.csv",
                        "format": "csv",
                        "csv_delimiter": "comma",
                    },
                    "order": 0,
                }],
            }],
        })
        .to_string(),
        "write an export under a file",
    );

    let output = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["validate", "-p", "p.json"])
        .output_or_abort("validate an export under a file");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stderr}");
    assert!(
        stderr.contains("Export.output_path: Output parent is not a directory"),
        "{stderr}"
    );
}

#[test]
fn validate_refuses_an_export_output_path_that_is_a_directory() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id\n1\n");
    std::fs::create_dir(dir.path().join("side")).expect("create export directory");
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
                        "output_path": "side",
                        "format": "csv",
                        "csv_delimiter": "comma",
                    },
                    "order": 0,
                }],
            }],
        })
        .to_string(),
        "write an export to a directory",
    );

    let output = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["validate", "-p", "p.json"])
        .output_or_abort("validate an export to a directory");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stderr}");
    assert!(
        stderr.contains("Export.output_path: output path is a directory"),
        "{stderr}"
    );
}

#[test]
fn an_export_output_path_cannot_end_in_a_separator() {
    // `Path::file_name` ignores the separator, so `sub/` passed validation and the export
    // writer failed with `output parent is unavailable inside policy root`.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id,g\n1,ada\n");
    let write = |output_path: &str| {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": [{
                    "id": "n0", "name": "N0", "input_source": "original",
                    "transformations": [{
                        "type": "Export", "column": "*", "description": "", "enabled": true,
                        "params": {
                            "output_path": output_path,
                            "format": "csv",
                            "csv_delimiter": "comma",
                        },
                        "order": 0,
                    }],
                }],
            })
            .to_string(),
            "write an export output path",
        );
    };
    let run = || {
        let validated = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["validate", "-p", "p.json"])
            .output_or_abort("validate an export output path");
        let ran = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run an export output path");
        (
            validated.status.code(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&validated.stdout),
                String::from_utf8_lossy(&validated.stderr)
            ),
            ran.status.code(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&ran.stdout),
                String::from_utf8_lossy(&ran.stderr)
            ),
        )
    };

    for path in ["sub/", "sub\\"] {
        write(path);
        let (validate_code, log, run_code, run_log) = run();
        assert_eq!(validate_code, Some(3), "{path}: {log}");
        assert!(
            log.contains("must name a file, not a directory"),
            "{path}: {log}"
        );
        assert_eq!(run_code, Some(4), "{path}: {run_log}");
        assert!(
            run_log.contains("must name a file, not a directory"),
            "{path}: {run_log}"
        );
    }

    write("side.csv");
    let (validate_code, log, run_code, _) = run();
    assert_eq!(validate_code, Some(0), "{log}");
    assert_eq!(run_code, Some(0));
    assert_eq!(
        read_text(&dir.path().join("side.csv"), "read the exported side file"),
        "id,g\n1,ada\n"
    );
}

#[test]
fn a_blank_io_endpoint_is_refused_with_a_message_that_names_it() {
    // An empty `input_files` entry failed with the bare `Input file doesn't exist:`, and a
    // whitespace-only `output_file` passed `validate` while the run refused it.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id\n1\n");
    let write = |io: serde_json::Value| {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": io,
                "pipeline": [{ "id": "n0", "name": "N0", "input_source": "original",
                               "transformations": [] }],
            })
            .to_string(),
            "write a blank-endpoint pipeline",
        );
    };
    let run = || {
        let validated = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["validate", "-p", "p.json"])
            .output_or_abort("validate a blank endpoint");
        let ran = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run a blank endpoint");
        (
            validated.status.code(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&validated.stdout),
                String::from_utf8_lossy(&validated.stderr)
            ),
            ran.status.code(),
        )
    };

    write(serde_json::json!({ "input_files": [""], "output_file": "out.csv" }));
    let (validate_code, log, run_code) = run();
    assert_eq!(validate_code, Some(3), "{log}");
    assert!(log.contains("Input file path must not be empty"), "{log}");
    assert_eq!(run_code, Some(3));

    write(serde_json::json!({ "input_files": ["in.csv"], "output_file": "  " }));
    let (validate_code, log, run_code) = run();
    assert_eq!(validate_code, Some(3), "{log}");
    assert!(
        log.contains("requires an output file in the pipeline"),
        "{log}"
    );
    assert_eq!(run_code, Some(3));

    write(serde_json::json!({ "input_files": ["in.csv"], "output_file": "out.csv" }));
    let (validate_code, log, run_code) = run();
    assert_eq!(validate_code, Some(0), "{log}");
    assert_eq!(run_code, Some(0));
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the output"),
        "id\n1\n"
    );
}

#[test]
fn a_rule_scope_survives_the_sg_round_trip() {
    // `where_clause`, `tags`, and `mode` are newer rule fields; a `.sg` conversion that dropped
    // one would change which rows a rule checks with no error.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id,g\n1,ada\n2,bob\n");
    let rule = |scope: &str| {
        serde_json::json!({
            "name": "scope", "column": "id", "expression": "id > 100",
            "where_clause": scope, "error_message": "m", "severity": "error",
            "enabled": true, "order": 0, "mode": "collect", "tags": ["scope"],
        })
    };
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N0", "input_source": "original",
                           "transformations": [], "validations": [rule("g = 'ada'")] }],
        })
        .to_string(),
        "write a scoped-rule pipeline",
    );
    let converted = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["convert", "p.json", "p.sg"])
        .output_or_abort("convert the scoped-rule pipeline");
    assert!(
        converted.status.success(),
        "{}",
        String::from_utf8_lossy(&converted.stderr)
    );

    let run = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["-p", "p.sg", "--overwrite"])
        .output_or_abort("run the scoped-rule pipeline");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(run.status.code(), Some(0), "{log}");
    assert!(
        log.contains("Validation reported 1 error(s)"),
        "the in-scope row must be checked: {log}"
    );

    let back = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["convert", "p.sg", "back.json"])
        .output_or_abort("convert the saved pipeline back to JSON");
    assert!(
        back.status.success(),
        "{}",
        String::from_utf8_lossy(&back.stderr)
    );
    let document: serde_json::Value = serde_json::from_str(&read_text(
        &dir.path().join("back.json"),
        "read the converted JSON",
    ))
    .expect("the converted pipeline should be JSON");
    let validation = &document["pipeline"][0]["validations"][0];
    assert_eq!(validation["where_clause"], "g = 'ada'");
    assert_eq!(validation["mode"], "collect");
    assert_eq!(validation["tags"], serde_json::json!(["scope"]));
}

#[test]
fn a_warnings_only_run_writes_warning_headers_and_rows() {
    // `docs/validations.md`: a warn-only run heads the key-value report `# Validation Warnings`,
    // writes `type="warning"` records, and leaves node/value/condition empty on CSV rows.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "v\n1\n2\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{
                "id": "n0", "name": "N0", "input_source": "original",
                "transformations": [],
                "validations": [{
                    "name": "w", "column": "v", "expression": "v > 100",
                    "error_message": "w", "severity": "error", "enabled": true,
                    "order": 0, "mode": "warn",
                }],
            }],
        })
        .to_string(),
        "write a warning-only pipeline",
    );
    let run = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args([
            "-p",
            "p.json",
            "--overwrite",
            "--validation-report",
            "v.txt",
            "--validation-csv",
            "v.csv",
        ])
        .output_or_abort("run a warning-only pipeline");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(run.status.code(), Some(0), "{log}");
    assert!(
        log.contains("Validation reported 0 error(s) and 2 warning(s)"),
        "{log}"
    );
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the published output"),
        "v\n1\n2\n"
    );

    let kv = read_text(&dir.path().join("v.txt"), "read the key-value report");
    assert!(
        kv.starts_with("# Validation Warnings - "),
        "the header should name warnings only: {kv}"
    );
    assert!(
        kv.contains("type=\"warning\" rule=\"w\" column=\"v\" row=0"),
        "{kv}"
    );
    assert!(!kv.contains("node_id="), "warnings carry no node: {kv}");

    let csv = read_text(&dir.path().join("v.csv"), "read the CSV report");
    assert_eq!(
        csv,
        "node_id,node_name,column,row,original_row,value,condition,message,rule\n\
         ,,v,0,0,,,w,w\n\
         ,,v,1,1,,,w,w\n"
    );
}

#[test]
fn mode_alone_decides_error_or_warning() {
    // `docs/validations.md`: `mode` alone decides whether a violation is a warning or an error;
    // `severity` is descriptive metadata. Nothing asserted that, so honoring severity instead
    // would silently move counts between the error and warning columns.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "n\n1\n5\n");
    let run = |mode: &str, severity: &str| {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": [{
                    "id": "a", "name": "A", "input_source": "original", "transformations": [],
                    "validations": [{
                        "name": "small", "column": "n", "expression": "n < 2",
                        "error_message": "big", "severity": severity, "enabled": true,
                        "order": 0, "mode": mode,
                    }],
                }],
            })
            .to_string(),
            "write a rule with a severity and a mode",
        );
        std::fs::remove_file(dir.path().join("out.csv")).ok();
        let out = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run a rule with a severity and a mode");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(out.status.success(), "{mode}/{severity}: {log}");
        log
    };

    let collect = run("collect", "warning");
    assert!(
        collect.contains("Validation reported 1 error(s) and 0 warning(s)"),
        "collect reports an error even with severity 'warning': {collect}"
    );
    let warn = run("warn", "error");
    assert!(
        warn.contains("Validation reported 0 error(s) and 1 warning(s)"),
        "warn reports a warning even with severity 'error': {warn}"
    );
}

#[test]
fn a_streamed_run_keeps_64_details_per_node_and_every_total() {
    // `docs/validations.md`: a source-bounded streaming report keeps at most 64 error details
    // per node (`SOURCE_BOUNDED_VALIDATION_SAMPLE_LIMIT`) while the totals stay complete.
    let dir = temp_dir();
    let mut csv = String::from("n\n");
    for row in 0..200 {
        csv.push_str(&format!("{row}\n"));
    }
    create_csv(dir.path(), "in.csv", &csv);
    create_file(
        dir.path(),
        "p.json",
        r#"{
  "version": "0.1.0",
  "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
  "pipeline": [{
    "id": "a", "name": "A", "input_source": "original", "transformations": [],
    "validations": [{
      "name": "small", "column": "n", "expression": "n < 10", "error_message": "big",
      "severity": "error", "enabled": true, "order": 0, "mode": "collect"
    }]
  }]
}
"#,
    );

    let run = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args([
            "-p",
            "p.json",
            "--enable-streaming",
            "--streaming-chunk-size",
            "50",
            "--validation-csv",
            "v.csv",
        ])
        .output_or_abort("run a streamed pipeline with many violations");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(run.status.success(), "{log}");
    assert!(
        log.contains("Validation reported 190 error(s)"),
        "every violation is counted: {log}"
    );
    assert!(
        log.contains("reports list 64 error(s) and 0 warning(s) of 190 and 0 total"),
        "the streamed sample caps details at 64: {log}"
    );
    assert_eq!(
        read_text(&dir.path().join("v.csv"), "read the streamed report")
            .lines()
            .count(),
        65,
        "the CSV holds the header and 64 details"
    );
}

#[test]
fn a_mapped_json_source_reads_only_the_named_paths() {
    // The selector pair had refusal tests only; nothing proved the mapped read produces the
    // named columns or that a bad pointer and a bad path report the column they could not fill.
    let dir = temp_dir();
    write_text(
        &dir.path().join("nested.json"),
        r#"{"data": {"rows": [
            {"id": 1, "name": {"profile": {"name": "ada"}}},
            {"id": 2, "name": {"profile": {"name": "bob"}}}
        ]}}"#,
        "write a nested JSON fixture",
    );
    let run = |io: serde_json::Value, out: &str| {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": io,
                "pipeline": [{ "id": "a", "name": "A", "input_source": "original",
                               "transformations": [] }],
            })
            .to_string(),
            "write a mapped JSON pipeline",
        );
        std::fs::remove_file(dir.path().join(out)).ok();
        cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run a mapped JSON pipeline")
    };
    let io = |pointer: &str, paths: serde_json::Value, out: &str| {
        serde_json::json!({
            "input_files": ["nested.json"],
            "input_format": "json",
            "json_row_pointer": pointer,
            "json_column_paths": paths,
            "output_file": out,
        })
    };

    let full = run(
        io(
            "/data/rows",
            serde_json::json!({ "id": "/id", "name": "/name/profile/name" }),
            "full.csv",
        ),
        "full.csv",
    );
    assert!(
        full.status.success(),
        "{}",
        String::from_utf8_lossy(&full.stderr)
    );
    assert_eq!(
        read_text(&dir.path().join("full.csv"), "read the mapped rows"),
        "id,name\n1,ada\n2,bob\n"
    );

    let partial = run(
        io(
            "/data/rows",
            serde_json::json!({ "id": "/id" }),
            "partial.csv",
        ),
        "partial.csv",
    );
    assert!(
        partial.status.success(),
        "{}",
        String::from_utf8_lossy(&partial.stderr)
    );
    assert_eq!(
        read_text(&dir.path().join("partial.csv"), "read the partial mapping"),
        "id\n1\n2\n",
        "the mapping is the projection"
    );

    let missing = run(
        io(
            "/data/rows",
            serde_json::json!({ "id": "/missing/path" }),
            "missing.csv",
        ),
        "missing.csv",
    );
    let stderr = String::from_utf8_lossy(&missing.stderr);
    assert_eq!(missing.status.code(), Some(4), "{stderr}");
    assert!(
        stderr.contains("Missing mapped JSON column path for column 'id': missing.path"),
        "{stderr}"
    );
    assert!(!dir.path().join("missing.csv").exists());

    let pointer = run(
        io(
            "/data/nope",
            serde_json::json!({ "id": "/id" }),
            "pointer.csv",
        ),
        "pointer.csv",
    );
    let stderr = String::from_utf8_lossy(&pointer.stderr);
    assert_eq!(pointer.status.code(), Some(4), "{stderr}");
    assert!(
        stderr.contains("JSON row pointer must select an array: data.nope"),
        "{stderr}"
    );
    assert!(!dir.path().join("pointer.csv").exists());
}

#[test]
fn unparsable_cell_in_a_credential_column_is_masked_in_the_load_error() {
    for (column, masked) in [("ssn", true), ("zip", false)] {
        let dir = temp_dir();
        // Source-bounded streaming pins the types sampled from the first rows,
        // so a late text cell fails the load (the eager reader widens instead).
        let numeric_rows: Vec<String> = (0..300_u32)
            .map(|index| format!("p{index},{}", 100_000_000 + index))
            .collect();
        let rows = format!(
            "name,{column}\n{}\nlate,123-45-6789\n",
            numeric_rows.join("\n")
        );
        let csv = create_csv(dir.path(), "in.csv", rows.as_str());
        let config = PipelineConfig::csv_single(
            &csv,
            &dir.path().join("out.csv"),
            NodeConfig::single("n1", TransformConfig::simple("UpperCase", "name")),
        );
        create_pipeline(dir.path(), &config);

        let result = cli()
            .current_dir(dir.path())
            .args([
                "-p",
                "pipeline.ncl",
                "-i",
                "in.csv",
                "-o",
                "out.csv",
                "--enable-streaming",
            ])
            .output_or_abort("run a pipeline whose CSV breaks type inference");

        let stderr = String::from_utf8_lossy(&result.stderr);
        assert_eq!(result.status.code(), Some(4), "{stderr}");
        assert!(
            stderr.contains(&format!("at column '{column}'")),
            "the load error should name the column: {stderr}"
        );
        assert_eq!(
            stderr.contains("123-45-6789"),
            !masked,
            "{column}: the unparsable cell is quoted only for ordinary columns: {stderr}"
        );
        assert_eq!(
            stderr.contains("`[REDACTED]`"),
            masked,
            "{column}: {stderr}"
        );
    }
}

// ---------------------------------------------------------------------------
// Empty input (header only)
// ---------------------------------------------------------------------------

#[test]
fn empty_input_file() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "name,age\n");
    let out = dir.path().join("out.csv");

    let config = PipelineConfig::csv_single(
        &csv,
        &out,
        NodeConfig::single("n1", TransformConfig::simple("UpperCase", "name")),
    );
    let ncl = create_pipeline(dir.path(), &config);
    debug_assert!(
        ncl.exists(),
        "pipeline fixture should exist before empty input run"
    );
    let result = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");
    assert!(
        result.status.success(),
        "empty input: {}",
        String::from_utf8_lossy(&result.stderr)
    );
}

// ---------------------------------------------------------------------------
// Malformed CSV: missing values
// ---------------------------------------------------------------------------

#[test]
fn malformed_csv_missing_values() {
    let dir = temp_dir();
    // Second row has too few fields
    let csv = create_csv(dir.path(), "in.csv", "name,age\nAlice,30\nBob\n");
    let out = dir.path().join("out.csv");

    let config = PipelineConfig::csv_single(
        &csv,
        &out,
        NodeConfig::single("n1", TransformConfig::simple("UpperCase", "name")),
    );
    let ncl = create_pipeline(dir.path(), &config);
    debug_assert!(
        ncl.exists(),
        "pipeline fixture should exist before malformed CSV run"
    );
    let result = cli()
        .args([
            "-p",
            ncl.utf8_or_abort("convert test path to UTF-8"),
            "-i",
            csv.utf8_or_abort("convert test path to UTF-8"),
            "-o",
            out.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");
    // Polars may handle this gracefully (null-fill) or error — either is acceptable.
    // We just document the behavior.
    let status = result.status.code();
    debug_assert!(
        status.is_some(),
        "CLI process should provide an exit status"
    );
    // Key assertion: the CLI doesn't hang or crash without an error message
    if !result.status.success() {
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert_ne!(
            stderr, "",
            "should produce an error message on malformed input"
        );
    }
}

// ---------------------------------------------------------------------------
// validate resolves Nickel imports from --lib-path like execution does.
// ---------------------------------------------------------------------------

#[test]
fn a_local_provider_path_names_the_shape_rule_it_broke() {
    // The admission message claimed the path left `--provider-root`, although a `./name` and an
    // absolute path inside the root both stay inside it; the rule is the path shape.
    let dir = temp_dir();
    std::fs::create_dir_all(dir.path().join("root")).expect("create the provider root");
    let csv = create_csv(dir.path(), "in.csv", "n\n1\n");
    write_text(
        &dir.path().join("materialize.json"),
        &format!(
            r#"{{ "version": "0.1.0", "io": {{ "input_files": ["{}"], "output_file": "root/data.parquet", "output_format": "parquet" }},
                 "pipeline": [{{ "id": "a", "name": "A", "input_source": "original", "transformations": [] }}] }}"#,
            csv.file_name()
                .and_then(std::ffi::OsStr::to_str)
                .unwrap_or("in.csv")
        ),
        "write a pipeline that materializes a parquet file",
    );
    let materialized = cli()
        .current_dir(dir.path())
        .args(["-p", "materialize.json", "--overwrite"])
        .output_or_abort("materialize the provider artifact");
    assert!(
        materialized.status.success(),
        "{}",
        String::from_utf8_lossy(&materialized.stderr)
    );

    let provider = |path: &str| {
        serde_json::json!({
            "provider": "seaglass-local-file",
            "endpoint": "read_local_artifact",
            "params": { "path": path, "format": "parquet" },
        })
    };
    for (label, path) in [
        ("dot-prefixed", "./data.parquet".to_string()),
        (
            "absolute",
            dir.path()
                .join("root/data.parquet")
                .to_string_lossy()
                .into_owned(),
        ),
    ] {
        write_text(
            &dir.path().join("provider.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "source_endpoint": provider(&path), "output_file": "out.csv" },
                "pipeline": [{ "id": "a", "name": "A", "input_source": "original",
                               "transformations": [] }],
            })
            .to_string(),
            "write a provider pipeline",
        );
        let run = cli()
            .current_dir(dir.path())
            .args([
                "-p",
                "provider.json",
                "--provider-root",
                "root",
                "--overwrite",
            ])
            .output_or_abort("run a provider pipeline with a refused path");
        let stderr = String::from_utf8_lossy(&run.stderr);
        assert_eq!(run.status.code(), Some(4), "{label}: {stderr}");
        assert!(
            stderr.contains(
                "local provider path must be a plain relative name inside --provider-root"
            ),
            "{label}: {stderr}"
        );
        assert!(!dir.path().join("out.csv").exists(), "{label}");
    }

    write_text(
        &dir.path().join("provider.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "source_endpoint": provider("data.parquet"), "output_file": "out.csv" },
            "pipeline": [{ "id": "a", "name": "A", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a provider pipeline with a plain name",
    );
    let run = cli()
        .current_dir(dir.path())
        .args([
            "-p",
            "provider.json",
            "--provider-root",
            "root",
            "--overwrite",
        ])
        .output_or_abort("run a provider pipeline with a plain name");
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read the provider output"),
        "n\n1\n"
    );
}

#[test]
fn a_join_source_that_names_no_node_fails_as_configuration() {
    // The run used to report the static role preflight failure as an execution error (exit 4)
    // while `validate` said exit 3. Authored Nickel refuses this in its contract, so the JSON
    // loader is the path that reaches the runtime check.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id,s\n1,a\n");
    create_file(
        dir.path(),
        "pipeline.json",
        r#"{
  "version": "0.1.0",
  "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
  "pipeline": [{
    "id": "n1",
    "name": "N",
    "input_source": "original",
    "join_source": "missing",
    "transformations": [{
      "type": "Join",
      "column": "*",
      "description": "j",
      "enabled": true,
      "params": { "left_on": "[\"id\"]", "right_on": "[\"id\"]" },
      "where_clause": null,
      "validate": null,
      "output_mode": "replace",
      "order": 0
    }]
  }]
}
"#,
    );
    let output = cli()
        .current_dir(dir.path())
        .args(["-p", "pipeline.json", "--overwrite"])
        .output_or_abort("run a pipeline with a missing join source");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stderr}");
    assert!(stderr.contains("Input node not found: missing"), "{stderr}");
}

#[test]
fn validate_requires_the_input_and_output_a_file_run_needs() {
    // The run refuses a pipeline with nowhere to read or publish; `validate` used to say OK.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "name\nada\n");
    for (io, expected) in [
        (
            r#"{ output_file = "out.csv", output_format = "csv" }"#,
            "requires an input file",
        ),
        (
            r#"{ input_files = ["in.csv"], input_format = "csv" }"#,
            "requires an output file",
        ),
    ] {
        create_file(
            dir.path(),
            "pipeline.ncl",
            &format!(
                r#"{{
  version = "0.1.0",
  io = {io},
  pipeline = [{{ id = "n1", name = "N", input_source = "original", transformations = [] }}],
}}
"#
            ),
        );
        let output = cli()
            .current_dir(dir.path())
            .args(["validate", "-p", "pipeline.ncl"])
            .output_or_abort("validate a pipeline without an endpoint");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(3), "{stderr}");
        assert!(stderr.contains(expected), "{stderr}");
    }
}

#[test]
fn log_file_records_the_failure_that_ended_the_run() {
    // The final `Error:` line went to stderr only, so an archived log for a failed run
    // carried plan lines and no sign of what went wrong.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "name,amount\nada,10\n");
    create_file(
        dir.path(),
        "rules.json",
        r#"{
  "version": "0.1.0",
  "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
  "pipeline": [{
    "id": "a", "name": "A", "input_source": "original",
    "transformations": [{
      "type": "UpperCase", "column": "amount", "description": "",
      "enabled": true, "params": {}, "order": 0
    }]
  }]
}
"#,
    );

    let run = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["-p", "rules.json", "--log-file", "app.log", "--overwrite"])
        .output_or_abort("run a failing pipeline with a log file");
    let log = read_text(&dir.path().join("app.log"), "read the CLI log");
    let stdout = String::from_utf8_lossy(&run.stdout);

    assert_eq!(run.status.code(), Some(4), "{log}");
    assert!(
        log.contains("ERROR") && log.contains("invalid series dtype"),
        "the log should name the failure: {log}"
    );
    assert!(
        !stdout.contains("seaglass_cli::error"),
        "the console must not echo the failure a second time: {stdout}"
    );
}

#[test]
fn repeated_runs_append_to_one_log_file() {
    // `docs/debug_mode.md`: each run appends to the same `--log-file` and the file is never
    // truncated, so a batch loop that reuses one path keeps every run's lines.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "name\nada\n");
    create_file(
        dir.path(),
        "p.json",
        r#"{
  "version": "0.1.0",
  "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
  "pipeline": [{ "id": "a", "name": "A", "input_source": "original", "transformations": [] }]
}
"#,
    );

    let run = || {
        std::fs::remove_file(dir.path().join("out.csv")).ok();
        let output = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--log-file", "batch.log", "--overwrite"])
            .output_or_abort("run a pipeline once with a shared log file");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        read_text(&dir.path().join("batch.log"), "read the shared log")
    };

    let first = run();
    assert_eq!(
        first.matches("Logging to file: batch.log").count(),
        1,
        "{first}"
    );
    let second = run();
    assert_eq!(
        second.matches("Logging to file: batch.log").count(),
        2,
        "a second run appends instead of replacing: {second}"
    );
    assert!(
        second.lines().count() > first.lines().count(),
        "the first run's lines are retained: {second}"
    );
    assert!(
        second.starts_with(&first),
        "the file keeps the earlier run at the front: {second}"
    );
}

#[test]
fn validate_refuses_half_a_json_selector_pair() {
    // The pairing rule is static, but only the run enforced it (exit 4 after validate said OK).
    let dir = temp_dir();
    create_file(
        dir.path(),
        "nested.json",
        r#"{"data": {"rows": [{"id": 1}]}}"#,
    );
    for (label, io, expected) in [
        (
            "row pointer alone",
            r#"{ "input_files": ["nested.json"], "input_format": "json", "output_file": "out.csv", "json_row_pointer": "/data/rows" }"#,
            "JSON row pointer and column paths must be supplied together",
        ),
        (
            "column paths alone",
            r#"{ "input_files": ["nested.json"], "input_format": "json", "output_file": "out.csv", "json_column_paths": {"id": "/id"} }"#,
            "JSON row pointer and column paths must be supplied together",
        ),
        (
            "selectors with the wrong format",
            r#"{ "input_files": ["nested.json"], "input_format": "csv", "output_file": "out.csv", "json_row_pointer": "/r", "json_column_paths": {"id": "/id"} }"#,
            "JSON row pointer and column paths apply only to a JSON input format",
        ),
    ] {
        create_file(
            dir.path(),
            "selectors.json",
            &format!(
                r#"{{ "version": "0.1.0", "io": {io}, "pipeline": [{{ "id": "a", "name": "A", "input_source": "original", "transformations": [] }}] }}"#
            ),
        );
        let output = cli()
            .current_dir(dir.path())
            .args(["validate", "-p", "selectors.json"])
            .output_or_abort("validate half a selector pair");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(3), "{label}: {stderr}");
        assert!(stderr.contains(expected), "{label}: {stderr}");
    }
}

#[test]
fn role_preflight_fails_validate_and_the_run_with_exit_3() {
    // A compatibility node that reads another node and does nothing checked nothing, and the
    // docs promised a run-time exit 4; both binaries refuse it before reading data (exit 3).
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "name\nada\n");
    create_file(
        dir.path(),
        "compat.json",
        r#"{
  "version": "0.1.0",
  "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
  "pipeline": [
    { "id": "n0", "name": "A", "input_source": "original",
      "transformations": [{ "type": "UpperCase", "column": "name", "description": "",
                            "enabled": true, "params": {}, "order": 0 }] },
    { "id": "n1", "name": "B", "input_source": "n0", "transformations": [] }
  ]
}"#,
    );
    for args in [
        vec!["validate", "-p", "compat.json"],
        vec!["-p", "compat.json", "--overwrite"],
    ] {
        let out = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(&args)
            .output_or_abort("run the compatibility pipeline");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(out.status.code(), Some(3), "{args:?}: {log}");
        assert!(
            log.contains("node n1 with role Compatibility cannot accept upstream rows"),
            "{args:?}: {log}"
        );
        assert!(
            !dir.path().join("out.csv").exists(),
            "{args:?} wrote output"
        );
    }
}

#[test]
fn validate_refuses_selectors_that_cannot_match_their_format() {
    // Pointer syntax, the absolute XML row path and the column-name maps are static too, but
    // only the first read enforced them: `validate` said [OK] and the run failed with exit 4.
    let dir = temp_dir();
    create_file(dir.path(), "d.json", r#"[{"a": 1}]"#);
    create_file(
        dir.path(),
        "d.xml",
        "<root><row><a>1</a><b>2</b></row></root>",
    );
    for (label, io, expected) in [
        (
            "JSON column path without a leading slash",
            r#"{ "input_files": ["d.json"], "input_format": "json", "output_file": "out.csv", "json_row_pointer": "", "json_column_paths": {"a": "a"} }"#,
            "JSON mapping: JSON selectors must be RFC 6901 pointers",
        ),
        (
            "JSON column path with a bad escape",
            r#"{ "input_files": ["d.json"], "input_format": "json", "output_file": "out.csv", "json_row_pointer": "", "json_column_paths": {"a": "/a~2b"} }"#,
            "JSON mapping: invalid JSON pointer escape",
        ),
        (
            "JSON with an empty column map",
            r#"{ "input_files": ["d.json"], "input_format": "json", "output_file": "out.csv", "json_row_pointer": "", "json_column_paths": {} }"#,
            "JSON mapping requires 1..=256 nonempty column names",
        ),
        (
            "relative XML row path",
            r#"{ "input_files": ["d.xml"], "input_format": "xml", "output_file": "out.csv", "xml_row_path": "root/row", "xml_column_paths": {"a": "a"} }"#,
            "XML row selector must be an absolute slash-separated element path",
        ),
        (
            "XML column path with a slash",
            r#"{ "input_files": ["d.xml"], "input_format": "xml", "output_file": "out.csv", "xml_row_path": "/root/row", "xml_column_paths": {"a": "/a"} }"#,
            "XML columns require unique direct-child element names",
        ),
        (
            "XML columns that repeat one element",
            r#"{ "input_files": ["d.xml"], "input_format": "xml", "output_file": "out.csv", "xml_row_path": "/root/row", "xml_column_paths": {"a": "a", "b": "a"} }"#,
            "XML columns require unique direct-child element names",
        ),
    ] {
        create_file(
            dir.path(),
            "selectors.json",
            &format!(
                r#"{{ "version": "0.1.0", "io": {io}, "pipeline": [{{ "id": "a", "name": "A", "input_source": "original", "transformations": [] }}] }}"#
            ),
        );
        std::fs::remove_file(dir.path().join("out.csv")).ok();
        let validate = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["validate", "-p", "selectors.json"])
            .output_or_abort("validate an unusable selector");
        let validate_stderr = String::from_utf8_lossy(&validate.stderr);
        assert_eq!(
            validate.status.code(),
            Some(3),
            "{label}: {validate_stderr}"
        );
        assert!(
            validate_stderr.contains(expected),
            "{label}: {validate_stderr}"
        );

        let run = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "selectors.json"])
            .output_or_abort("run an unusable selector");
        let run_stderr = String::from_utf8_lossy(&run.stderr);
        assert_eq!(
            run.status.code(),
            Some(3),
            "{label}: the run refuses before reading"
        );
        assert!(run_stderr.contains(expected), "{label}: {run_stderr}");
        assert!(
            !dir.path().join("out.csv").exists(),
            "{label}: nothing is written"
        );
    }

    // A well-formed mapping still validates and runs.
    create_file(
        dir.path(),
        "selectors.json",
        r#"{ "version": "0.1.0", "io": { "input_files": ["d.xml"], "input_format": "xml", "output_file": "ok.csv", "xml_row_path": "/root/row", "xml_column_paths": {"a": "a", "b": "b"} }, "pipeline": [{ "id": "a", "name": "A", "input_source": "original", "transformations": [] }] }"#,
    );
    let ok = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["-p", "selectors.json"])
        .output_or_abort("run a well-formed XML mapping");
    assert!(
        ok.status.success(),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );
    assert_eq!(
        read_text(&dir.path().join("ok.csv"), "read the mapped XML rows"),
        "a,b\n1,2\n"
    );
}

#[test]
fn log_file_records_the_validation_summary() {
    // `--log-file` promises "including validation failures", but the summary was printed to
    // stderr directly and never reached the file.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "name,password\nada,hunter2-SECRET\n");
    create_file(
        dir.path(),
        "rules.json",
        r#"{
  "version": "0.1.0",
  "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
  "pipeline": [{
    "id": "a", "name": "A", "input_source": "original", "transformations": [],
    "validations": [{
      "name": "r", "column": "password", "expression": "password = 'zzz'",
      "error_message": "bad", "severity": "error", "enabled": true,
      "order": 0, "mode": "fail"
    }]
  }]
}
"#,
    );

    let run = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["-p", "rules.json", "--log-file", "app.log", "--overwrite"])
        .output_or_abort("run a failing validation with a log file");
    let log = read_text(&dir.path().join("app.log"), "read the CLI log");
    let stderr = String::from_utf8_lossy(&run.stderr);
    let stdout = String::from_utf8_lossy(&run.stdout);

    assert_eq!(run.status.code(), Some(4), "{stderr}");
    assert!(stderr.contains("violation(s)"), "{stderr}");
    assert!(
        log.contains("Validation Summary") && log.contains("password = 'zzz'"),
        "the log should carry the summary: {log}"
    );
    assert!(
        !stdout.contains("seaglass_cli::validation_summary"),
        "the console must not echo the summary a second time: {stdout}"
    );
    assert!(
        !log.contains("hunter2-SECRET"),
        "the log must redact: {log}"
    );
}

#[test]
fn validate_refuses_an_output_path_the_sink_policy_rejects() {
    // The sink applied this policy at execution, so `validate` said [OK] and the run failed
    // with exit 4 for a path it refuses statically.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "name\nada\n");
    for (output_file, expected) in [
        ("../escape.csv", "output path traversal is not allowed"),
        ("/tmp/seaglass-escape.csv", "absolute output paths require"),
    ] {
        create_file(
            dir.path(),
            "pipeline.ncl",
            &format!(
                r#"{{
  version = "0.1.0",
  io = {{ input_files = ["in.csv"], output_file = "{output_file}", output_format = "csv" }},
  pipeline = [{{ id = "n1", name = "N", input_source = "original", transformations = [] }}],
}}
"#
            ),
        );
        // Only `validate` can see the file's own path before a run replaces it: the run accepts a
        // shell-supplied `--output` as trusted authority, so the sink still reports the policy
        // denial at execution time (exit 4) with a receipt.
        let output = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["validate", "-p", "pipeline.ncl"])
            .output_or_abort("validate a pipeline with a rejected output path");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(3), "{output_file}: {stderr}");
        assert!(stderr.contains(expected), "{output_file}: {stderr}");
    }
}

#[test]
fn a_directory_output_is_a_policy_refusal_under_overwrite() {
    // With `--overwrite` the policy admitted a directory destination and the staged writer
    // reported a bare `Is a directory (os error 21)`.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "n\n1\n");
    std::fs::create_dir(dir.path().join("sub")).expect("create the output directory");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n1", "name": "N", "input_source": "original",
                           "transformations": [] }],
        })
        .to_string(),
        "write a directory-output pipeline",
    );
    for args in [
        vec!["-p", "p.json", "-o", "sub", "--overwrite"],
        vec!["-p", "p.json", "-o", "sub"],
    ] {
        let output = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(&args)
            .output_or_abort("run onto a directory");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(output.status.code(), Some(4), "{args:?}: {log}");
        assert!(
            log.contains("Output path rejected by policy: output path is a directory"),
            "{args:?}: {log}"
        );
    }
}

#[test]
fn validate_resolves_nickel_imports_from_lib_path() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "name\nada\n");
    must_ok(
        std::fs::create_dir(dir.path().join("lib")),
        "create pipeline library directory",
    );
    create_file(
        dir.path(),
        "lib/shared.ncl",
        r#"{
  transform = fun col => {
    "type" = "Trim",
    column = col,
    description = "Trim",
    enabled = true,
    index | default = 0,
  },
}
"#,
    );
    create_file(
        dir.path(),
        "pipeline.ncl",
        r#"let S = import "shared.ncl" in
{
  version = "0.1.0",
  metadata = { description = "import resolution", author = "test" },
  io = { input_files = ["in.csv"], output_file = "out.csv", output_format = "csv" },
  pipeline = [{
    id = "n1",
    name = "Trim",
    input_source = "original",
    transformations = [ (S.transform "name") ],
  }],
}
"#,
    );

    let without_lib_path = cli()
        .args(["validate", "-p", "pipeline.ncl"])
        .current_dir(dir.path())
        .output_or_abort("validate without lib path");
    assert_eq!(
        without_lib_path.status.code(),
        Some(3),
        "stderr={}",
        String::from_utf8_lossy(&without_lib_path.stderr)
    );
    assert!(
        String::from_utf8_lossy(&without_lib_path.stderr).contains("could not find import"),
        "stderr={}",
        String::from_utf8_lossy(&without_lib_path.stderr)
    );

    let with_lib_path = cli()
        .args(["validate", "-p", "pipeline.ncl", "--lib-path", "lib"])
        .current_dir(dir.path())
        .output_or_abort("validate with lib path");
    assert_eq!(
        with_lib_path.status.code(),
        Some(0),
        "stderr={}",
        String::from_utf8_lossy(&with_lib_path.stderr)
    );
    assert!(
        String::from_utf8_lossy(&with_lib_path.stdout).contains("Pipeline validation successful"),
        "stdout={}",
        String::from_utf8_lossy(&with_lib_path.stdout)
    );
}

// ---------------------------------------------------------------------------
// Named Nickel validation rules execute with their authored modes.
// ---------------------------------------------------------------------------

#[test]
fn validate_reports_the_run_warnings() {
    // The run warns about a discarded branch, an unread `join_source`, an ignored
    // `where_clause`, and unapplied execution settings; `validate` printed `[OK]` and none of
    // them, so a CI gate could not see a pipeline that would do less than it says.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "s\nada\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "execution": { "parallel": true },
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [
                { "id": "a", "name": "A", "input_source": "original",
                  "transformations": [{ "type": "UpperCase", "column": "s",
                      "description": "", "enabled": true, "order": 0 }] },
                { "id": "b", "name": "B", "input_source": "original",
                  "join_source": { "Node": "a" }, "transformations": [] },
            ],
        })
        .to_string(),
        "write a pipeline with warnings",
    );
    let output = cli()
        .env_remove("RUST_LOG")
        .current_dir(dir.path())
        .args(["validate", "-p", "p.json"])
        .output_or_abort("validate a pipeline with warnings");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.status.code(), Some(0), "{log}");
    assert!(
        log.contains("[WARN] no node reads 'a'; it has no Export"),
        "{log}"
    );
    assert!(
        log.contains("[WARN] node 'b' sets join_source but has no enabled Join transformation"),
        "{log}"
    );
    assert!(
        log.contains(
            "[WARN] pipeline execution settings are stored but not applied: parallel = true"
        ),
        "{log}"
    );
}

#[test]
fn validate_honors_its_verbose_and_debug_flags() {
    // The subcommand carries `-v`/`-d`, but no console logger was installed before it ran, so
    // both flags were silent; the announce event went to no subscriber.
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
        "write a validate pipeline",
    );
    let run = |args: &[&str], rust_log: Option<&str>| {
        let mut command = cli();
        command
            .current_dir(dir.path())
            .arg("validate")
            .arg("-p")
            .arg("p.json");
        command.args(args);
        match rust_log {
            Some(value) => {
                command.env("RUST_LOG", value);
            }
            None => {
                command.env_remove("RUST_LOG");
            }
        }
        let output = command.output_or_abort("validate with logging flags");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(output.status.code(), Some(0), "{log}");
        log
    };

    let plain = run(&[], None);
    assert!(!plain.contains("Debug mode enabled"), "{plain}");
    assert!(!plain.contains("DEBUG"), "{plain}");

    let debug = run(&["-d"], None);
    assert!(debug.contains("Debug mode enabled via CLI flag"), "{debug}");

    let verbose = run(&["-v"], None);
    assert!(verbose.contains("DEBUG"), "{verbose}");

    // `RUST_LOG` still wins over the subcommand's level.
    let quiet = run(&["-d"], Some("warn"));
    assert!(!quiet.contains("Debug mode enabled"), "{quiet}");
}

#[test]
fn lib_paths_resolve_in_order_and_before_the_environment() {
    // Measured precedence: `--lib-path` directories are searched in the order given and
    // before `SEAGLASS_LIB_PATH` entries; a module in the first directory wins.
    let dir = temp_dir();
    for (subdir, marker) in [("first", "FIRST"), ("second", "SECOND")] {
        std::fs::create_dir_all(dir.path().join(subdir)).expect("create a lib path directory");
        write_text(
            &dir.path().join(subdir).join("helper.ncl"),
            &format!("{{ node_name = \"{marker}\" }}\n"),
            "write a helper module",
        );
    }
    create_csv(dir.path(), "in.csv", "n\n1\n");
    write_text(
        &dir.path().join("pipeline.ncl"),
        r#"let H = import "helper.ncl" in
{
  version = "0.1.0",
  io = { input_files = ["in.csv"], output_file = "out.csv" },
  pipeline = [{ id = "n0", name = H.node_name, input_source = "original", transformations = [] }],
}
"#,
        "write an import pipeline",
    );
    let run = |lib_paths: &[&str], env_lib: Option<&str>| {
        let mut command = cli();
        command
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .arg("-p")
            .arg("pipeline.ncl")
            .arg("--overwrite");
        match env_lib {
            Some(value) => {
                command.env("SEAGLASS_LIB_PATH", value);
            }
            None => {
                command.env_remove("SEAGLASS_LIB_PATH");
            }
        }
        for path in lib_paths {
            command.arg("--lib-path").arg(path);
        }
        let output = command.output_or_abort("run with lib paths");
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(output.status.success(), "{log}");
        log
    };
    assert!(run(&["first", "second"], None).contains("Node 0: FIRST"));
    assert!(run(&["first"], Some("second")).contains("Node 0: FIRST"));
    assert!(run(&[], Some("second:first")).contains("Node 0: SECOND"));
}

#[test]
fn rust_log_keeps_the_log_file_mirrors_off_the_console() {
    // `RUST_LOG=debug` used to add the mirror targets back to the console filter, so the
    // validation summary appeared twice and the final `Error:` line was echoed under
    // `seaglass_cli::error`.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "n\n-1\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N", "input_source": "original",
                           "transformations": [],
                           "validations": [{ "name": "pos", "column": "n",
                               "expression": "n > 0", "error_message": "neg",
                               "severity": "error", "enabled": true, "order": 0,
                               "mode": "collect" }] }],
        })
        .to_string(),
        "write a validation pipeline",
    );
    let output = cli()
        .env("RUST_LOG", "debug")
        .current_dir(dir.path())
        .args(["-p", "p.json", "--overwrite", "--log-file", "run.log"])
        .output_or_abort("run with RUST_LOG and a log file");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let console = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        !console.contains("seaglass_cli::validation_summary"),
        "the mirror stays off the console: {console}"
    );
    let log = read_text(&dir.path().join("run.log"), "read the log file");
    assert!(
        log.contains("seaglass_cli::validation_summary"),
        "the file keeps the mirrored summary: {log}"
    );
    assert!(console.contains("Validation Summary:"), "{console}");
}

#[test]
fn control_characters_in_loader_error_metadata_cannot_forge_error_lines() {
    // Loader and graph errors name node ids and other pipeline metadata. A duplicate id with a
    // newline used to split the `Error:` line and forge output in the run and in `validate`.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id\n1\n");
    let node = serde_json::json!({
        "id": "a\n2026-01-01T00:00:00Z  INFO seaglass_cli: FORGED",
        "name": "N", "input_source": "original",
        "transformations": [{ "type": "UpperCase", "column": "name", "description": "",
            "enabled": true, "params": {}, "where_clause": null, "validate": null,
            "output_mode": "replace", "order": 0 }],
    });
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [node.clone(), node],
        })
        .to_string(),
        "write a pipeline with a newline in a duplicate node id",
    );

    for args in [
        vec!["-p", "p.json", "--overwrite"],
        vec!["validate", "-p", "p.json"],
    ] {
        let output = cli()
            .current_dir(dir.path())
            .args(&args)
            .output_or_abort("run a pipeline with a newline in a duplicate node id");
        assert_eq!(output.status.code(), Some(3), "{}", args.join(" "));
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            !text
                .lines()
                .any(|line| line.trim_start().starts_with("2026-01-01T00:00:00Z")),
            "no node id newline starts an error line: {text}"
        );
        assert!(
            text.contains("Node ID not unique: a\\n2026-01-01"),
            "the node id is escaped: {text}"
        );
    }
}

#[test]
fn same_named_nodes_get_separate_summary_blocks_and_a_node_count() {
    // The summary regrouped a merged report by node name. Two nodes may share a name (ids are
    // the unique key), so their findings merged into one block and the totals claimed one node.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id\n1\n");
    let node = |id: &str, rule: &str| {
        serde_json::json!({
            "id": id, "name": "Same", "input_source": "original",
            "transformations": [],
            "validations": [{ "name": rule, "column": "id",
                "expression": "id > 5", "error_message": "bad",
                "severity": "error", "enabled": true, "order": 0, "mode": "collect" }],
        })
    };
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [node("a", "ra"), node("b", "rb")],
        })
        .to_string(),
        "write two nodes with the same name",
    );
    let output = cli()
        .current_dir(dir.path())
        .args(["-p", "p.json", "--overwrite", "--validation-csv", "rep.csv"])
        .output_or_abort("run two nodes with the same name");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let console = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let summary = console
        .find("Validation Summary:")
        .map(|at| &console[at..])
        .unwrap_or_default();
    assert!(summary.contains("Node \"Same (a)\":"), "{summary}");
    assert!(summary.contains("Node \"Same (b)\":"), "{summary}");
    assert!(
        summary.contains("2 violation(s) across 2 node(s)"),
        "{summary}"
    );
    // The CSV run's legacy block is per node too, and the CSV keeps each node's id.
    assert!(
        console.contains("Node 'Same (a)', Column 'id': 1 error(s)"),
        "{console}"
    );
    assert!(
        console.contains("Node 'Same (b)', Column 'id': 1 error(s)"),
        "{console}"
    );
    let csv = read_text(&dir.path().join("rep.csv"), "read the validation CSV");
    assert!(csv.contains("a,Same,id"), "{csv}");
    assert!(csv.contains("b,Same,id"), "{csv}");
}

#[test]
fn control_characters_in_node_and_rule_names_cannot_forge_log_lines() {
    // A JSON/`.sg` pipeline can name a node or rule with a newline. Logged raw, that newline
    // started a line of its own, so the text after it looked like a real log record in the
    // console and in `--log-file`. Metadata is escaped on the way out instead.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "n\n-1\n");
    write_text(
        &dir.path().join("p.json"),
        &serde_json::json!({
            "version": "0.1.0",
            "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
            "pipeline": [{ "id": "n0", "name": "N\n2026-01-01T00:00:00Z  INFO seaglass_cli: FORGED",
                           "input_source": "original",
                           "transformations": [],
                           "validations": [{ "name": "r\nFORGEDRULE", "column": "n",
                               "expression": "n > 0", "error_message": "neg",
                               "severity": "warning", "enabled": true, "order": 0,
                               "mode": "warn" }] }],
        })
        .to_string(),
        "write a pipeline with control characters in its metadata",
    );
    let output = cli()
        .current_dir(dir.path())
        .args(["-p", "p.json", "--overwrite", "--log-file", "run.log"])
        .output_or_abort("run a pipeline with control characters in its metadata");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let console = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let log = read_text(&dir.path().join("run.log"), "read the run log");
    let verbose = cli()
        .current_dir(dir.path())
        .args(["validate", "-p", "p.json", "-v"])
        .output_or_abort("validate the pipeline with verbose details");
    assert!(
        verbose.status.success(),
        "{}",
        String::from_utf8_lossy(&verbose.stderr)
    );
    let verbose_log = format!(
        "{}{}",
        String::from_utf8_lossy(&verbose.stdout),
        String::from_utf8_lossy(&verbose.stderr)
    );
    for text in [&console, &log, &verbose_log] {
        assert!(
            !text
                .lines()
                .any(|line| line.trim_start().starts_with("2026-01-01T00:00:00Z")),
            "no metadata newline starts a log record: {text}"
        );
        assert!(
            text.contains("N\\n2026-01-01"),
            "the node name is escaped: {text}"
        );
    }
    // The run log and the validation summary both name the rule; verbose details print counts.
    for text in [&console, &log] {
        assert!(
            text.contains("r\\nFORGEDRULE"),
            "the rule name is escaped, including inside the summary warning: {text}"
        );
    }
}

#[test]
fn named_rules_report_warn_and_collect_skip_and_fail_strict() {
    let dir = must_ok(
        tempfile::Builder::new()
            .prefix("named-validations-")
            .tempdir(),
        "create named validation case",
    );
    create_csv(
        dir.path(),
        "in.csv",
        "id,age,name\n1,19,Ada\n2,-2,Ben\n3,13,Cam\n",
    );
    const PIPELINE: &str = r#"let V = import "validations.ncl" in
{
  version = "0.1.0",
  io = { input_files = ["in.csv"], output_file = "out.csv", output_format = "csv" },
  pipeline = [{
    id = "check",
    name = "Check",
    input_source = "original",
    transformations = [{
      column = "name",
      type = "Trim",
      description = "Keep row processing active",
    }],
    validations = [
      V.rule "age_nonnegative" "age >= 0" "Age cannot be negative" {
        mode = "warn",
        description = "Warn about negative ages",
      },
      V.rule "adult" "age >= 18" "Age must be adult" {
        mode = "collect",
        description = "Collect minor ages",
      },
      V.rule "skip_negative_id" "id < 0" "IDs never match" {
        mode = "skip",
        description = "Skip negative ID diagnostic",
      },
      STRICT_RULE
    ],
  }],
}"#;
    create_file(
        dir.path(),
        "rules.ncl",
        &PIPELINE.replace("STRICT_RULE", ""),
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
            "--validation-csv",
            "report.csv",
            "--no-lazy",
        ])
        .current_dir(dir.path())
        .output_or_abort("execute named warn, collect, and skip validation rules");
    assert_eq!(
        completed.status.code(),
        Some(0),
        "named validation execution failed: {}",
        String::from_utf8_lossy(&completed.stderr)
    );
    assert_eq!(
        read_text(&dir.path().join("out.csv"), "read validated output"),
        "id,age,name\n1,19,Ada\n2,-2,Ben\n3,13,Cam\n"
    );
    let csv = read_text(&dir.path().join("report.csv"), "read validation CSV");
    assert_eq!(
        csv,
        "node_id,node_name,column,row,original_row,value,condition,message,rule\n\
         check,Check,age,1,1,'-2,age >= 18,Age must be adult,\n\
         check,Check,age,2,2,13,age >= 18,Age must be adult,\n\
         ,,age,1,1,,,Age cannot be negative,age_nonnegative\n"
    );
    let kv = read_text(&dir.path().join("report.kv"), "read validation KV");
    assert_eq!(
        kv.lines()
            .filter(|line| line.starts_with("type=\"row\""))
            .count(),
        2
    );
    assert_eq!(
        kv.lines()
            .filter(|line| line.starts_with("type=\"warning\""))
            .count(),
        1
    );
    assert!(
        !kv.contains("skip_negative_id"),
        "skip-mode rule must not report its deliberately false predicate"
    );

    let strict = r#"V.rule "age_positive_strict" "age > 0" "Age must be positive" {
      mode = "strict",
      description = "Strictly reject nonpositive ages",
    }"#;
    create_file(
        dir.path(),
        "rules.ncl",
        &PIPELINE.replace("STRICT_RULE", strict),
    );
    let failed = cli()
        .args([
            "-p",
            "rules.ncl",
            "-i",
            "in.csv",
            "-o",
            "strict.csv",
            "--validation-report",
            "strict.kv",
            "--validation-csv",
            "strict-findings.csv",
            "--no-lazy",
        ])
        .current_dir(dir.path())
        .output_or_abort("execute strict named validation rule");
    assert_eq!(
        failed.status.code(),
        Some(4),
        "strict mode must reject a failing row"
    );
    assert!(
        String::from_utf8_lossy(&failed.stderr)
            .contains("validation 'age_positive_strict' reported 1 fail-mode violation(s)"),
        "strict failure must identify the named rule: {}",
        String::from_utf8_lossy(&failed.stderr)
    );
    assert!(
        !dir.path().join("strict.csv").exists(),
        "strict failure must not publish the data output"
    );
    // Findings computed before the abort are still exported, which is the only
    // way to inspect a fail/strict run's offending rows.
    let strict_kv = read_text(&dir.path().join("strict.kv"), "read strict validation KV");
    assert!(
        strict_kv.contains("message=\"Age must be positive\""),
        "strict KV must carry the strict violation: {strict_kv}"
    );
    assert!(
        strict_kv.contains("value=\"-2\""),
        "strict KV must name the offending value: {strict_kv}"
    );
    let strict_csv = read_text(
        &dir.path().join("strict-findings.csv"),
        "read strict validation CSV",
    );
    assert!(
        strict_csv.contains("Age must be positive"),
        "strict CSV must carry the strict violation: {strict_csv}"
    );
}

#[test]
fn finance_validations_accept_quoted_identifiers_and_report_invalid_numeric_rows() {
    let dir = temp_dir();
    create_csv(
        dir.path(),
        "in.csv",
        "Total Amount,order,debit_net,credit,label\n\
         12.5,5,10,10,valid\n\
         -2,-1,3,4,invalid\n",
    );
    let pipeline = r#"let F = import "validations_finance.ncl" in
let T = import "transforms.ncl" in
let V = import "validations.ncl" in
{
  version = "0.1.0",
  io = { input_files = ["in.csv"], output_file = "out.csv", output_format = "csv" },
  pipeline = [
    {
      id = "prepare",
      name = "Prepare",
      input_source = "original",
      transformations = [T.rename_col "debit_net" "debit\"net"],
    },
    {
      id = "check",
      name = "Check",
      input_source = "prepare",
      transformations = [T.trim "label"],
      validations = V.with_indices [
        F.positive_amount "Total Amount",
        F.non_negative "order",
        F.balanced "debit\"net" "credit",
      ],
    },
  ],
}"#;
    create_file(dir.path(), "finance.ncl", pipeline);

    let result = cli()
        .args([
            "-p",
            "finance.ncl",
            "-i",
            "in.csv",
            "-o",
            "out.csv",
            "--validation-csv",
            "findings.csv",
            "--no-lazy",
        ])
        .current_dir(dir.path())
        .output_or_abort("execute finance validation rules on quoted identifiers");
    assert_eq!(
        result.status.code(),
        Some(0),
        "finance rules must validate both rows: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let output = read_text(&dir.path().join("out.csv"), "read finance validated rows");
    assert_eq!(
        output.lines().count(),
        3,
        "both valid and invalid rows remain in collect mode"
    );
    assert!(output.lines().any(|row| row.ends_with(",valid")));
    assert!(output.lines().any(|row| row.ends_with(",invalid")));

    let findings = read_text(
        &dir.path().join("findings.csv"),
        "read finance validation findings",
    );
    assert_eq!(
        findings.lines().count(),
        4,
        "three numeric violations plus header"
    );
    assert!(findings.contains("Amount in Total Amount must be positive"));
    assert!(findings.contains("Value in order must be non-negative"));
    assert!(findings.contains("Debits (debit\"\"net) and credits (credit) must balance"));
}

#[test]
fn validation_reports_do_not_echo_cells_of_credential_columns() {
    let dir = temp_dir();
    create_csv(
        dir.path(),
        "in.csv",
        "id,password,note\n1,hunter2-SECRET,first\n2,swordfish-SECRET,second\n",
    );
    let pipeline = r#"let V = import "validations.ncl" in
{
  version = "0.1.0",
  io = { input_files = ["in.csv"], output_file = "out.csv", output_format = "csv" },
  pipeline = [{
    id = "check",
    name = "Check",
    input_source = "original",
    transformations = [{ column = "note", type = "Trim", description = "Keep row processing active" }],
    validations = [
      V.rule "password_known" "password = 'nothing'" "Password rejected" {
        mode = "collect",
        description = "Collect rows of a credential column",
      },
      V.rule "note_known" "note = 'nothing'" "Note rejected" {
        mode = "collect",
        description = "Collect rows of an ordinary column",
      },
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
            "--validation-report",
            "report.kv",
            "--validation-csv",
            "report.csv",
            "--no-lazy",
        ])
        .current_dir(dir.path())
        .output_or_abort("execute rules over a credential column");

    assert_eq!(
        completed.status.code(),
        Some(0),
        "collect rules must not fail the run: {}",
        String::from_utf8_lossy(&completed.stderr)
    );
    let kv = read_text(&dir.path().join("report.kv"), "read validation KV");
    let csv = read_text(&dir.path().join("report.csv"), "read validation CSV");
    let console = format!(
        "{}{}",
        String::from_utf8_lossy(&completed.stdout),
        String::from_utf8_lossy(&completed.stderr)
    );
    for (surface, text) in [
        ("KV report", &kv),
        ("CSV report", &csv),
        ("console", &console),
    ] {
        for secret in ["hunter2-SECRET", "swordfish-SECRET"] {
            assert!(!text.contains(secret), "{surface} echoed {secret}: {text}");
        }
    }
    for (surface, text) in [("KV report", &kv), ("CSV report", &csv)] {
        assert!(
            text.contains("[REDACTED]"),
            "{surface} should mask the credential cells: {text}"
        );
        for ordinary in ["first", "second"] {
            assert!(
                text.contains(ordinary),
                "{surface} should still show ordinary cells: {text}"
            );
        }
    }
    assert!(
        kv.contains("column=\"password\" row=0"),
        "a masked finding must still locate its row: {kv}"
    );
}

#[test]
fn matches_character_classes_keep_underscores_and_exclude_dots() {
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "name\nab_c\nab.c\nabc\n");
    let pipeline = r#"let V = import "validations.ncl" in
{
  version = "0.1.0",
  io = { input_files = ["in.csv"], output_file = "out.csv", output_format = "csv" },
  pipeline = [{
    id = "check",
    name = "Check",
    input_source = "original",
    transformations = [{ column = "name", type = "Trim", description = "Keep row processing active" }],
    validations = [
      V.rule "word" "name MATCHES '^[a-z_]+$'" "Letters and underscores only" {
        mode = "collect",
        description = "A word is lowercase letters and underscores",
      },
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
        .output_or_abort("execute a MATCHES rule over a character class");

    assert_eq!(
        completed.status.code(),
        Some(0),
        "collect rules must not fail the run: {}",
        String::from_utf8_lossy(&completed.stderr)
    );
    let findings = read_text(&dir.path().join("findings.csv"), "read validation CSV");
    assert_eq!(
        findings.lines().count(),
        2,
        "only the dotted name violates the rule: {findings}"
    );
    assert!(findings.contains("ab.c"), "{findings}");
    assert!(
        !findings.contains("ab_c"),
        "an underscore is a member of the class: {findings}"
    );
}
