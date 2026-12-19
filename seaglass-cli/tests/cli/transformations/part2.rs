#[test]
fn transform_sort_mixed_directions_nulls_and_stable_ties() {
    let dir = temp_dir();
    let csv = create_csv(
        dir.path(),
        "in.csv",
        "id,group,score\n1,A,10\n2,B,7\n3,A,\n4,A,20\n5,B,7\n6,A,20\n7,B,\n8,A,10\n",
    );

    for (nulls_last, expected) in [
        (
            true,
            "id,group,score\n4,A,20\n6,A,20\n1,A,10\n8,A,10\n3,A,\n2,B,7\n5,B,7\n7,B,\n",
        ),
        (
            false,
            "id,group,score\n3,A,\n4,A,20\n6,A,20\n1,A,10\n8,A,10\n7,B,\n2,B,7\n5,B,7\n",
        ),
    ] {
        let out = dir.path().join(format!("out-{nulls_last}.csv"));
        let config = PipelineConfig::csv_single(
            &csv,
            &out,
            NodeConfig::single(
                "n1",
                TransformConfig::sort(&[("group", false), ("score", true)], nulls_last),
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
                out.utf8_or_abort("convert test path to UTF-8"),
            ])
            .output_or_abort("run cli command");
        assert!(
            result.status.success(),
            "sort nulls_last={nulls_last}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        let content = read_text(&out, "read sorted CSV");
        assert_eq!(content, expected, "sort nulls_last={nulls_last}");
    }
}

// ---------------------------------------------------------------------------
// Data: Deduplicate
// ---------------------------------------------------------------------------

#[test]
fn transform_deduplicate() {
    let dir = temp_dir();
    let csv = create_csv(
        dir.path(),
        "in.csv",
        "id,name\n1,Alice\n2,Bob\n1,Alice\n3,Charlie\n",
    );
    let out = dir.path().join("out.csv");

    let config = PipelineConfig::csv_single(
        &csv,
        &out,
        NodeConfig::single(
            "n1",
            TransformConfig::with_params(
                "Deduplicate",
                "_row",
                &[("keep", "first"), ("columns", "id")],
            ),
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
            out.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");
    assert!(
        result.status.success(),
        "dedup: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let content = read_text(&out, "read output CSV");
    // Count occurrences of "Alice" — should be 1 (deduplicated)
    let alice_count = content.matches("Alice").count();
    assert_eq!(
        alice_count, 1,
        "Alice should appear once after dedup: {content}"
    );
    assert!(
        content.contains("Charlie"),
        "Charlie should survive: {content}"
    );
}

// ---------------------------------------------------------------------------
// Data: FillNull
// ---------------------------------------------------------------------------

#[test]
fn transform_fill_null() {
    let dir = temp_dir();
    let csv = create_csv(
        dir.path(),
        "in.csv",
        "name,city\nAlice,NYC\nBob,\nCharlie,LA\n",
    );
    let out = dir.path().join("out.csv");

    let config = PipelineConfig::csv_single(
        &csv,
        &out,
        NodeConfig::single(
            "n1",
            TransformConfig::with_params("FillNull", "city", &[("value", "Unknown")]),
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
            out.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");
    assert!(
        result.status.success(),
        "fill_null: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let content = read_text(&out, "read output CSV");
    assert!(
        content.contains("Unknown"),
        "null city should be filled: {content}"
    );
}

// ---------------------------------------------------------------------------
// Type conversion: ToString
// ---------------------------------------------------------------------------

#[test]
fn transform_to_string() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "score\n100\n200\n300\n");
    let out = dir.path().join("out.csv");

    let config = PipelineConfig::csv_single(
        &csv,
        &out,
        NodeConfig::single("n1", TransformConfig::simple("ToString", "score")),
    );
    let ncl = create_pipeline(dir.path(), &config);
    debug_assert!(
        ncl.exists(),
        "pipeline fixture should exist before to_string run"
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
        "to_string: {}",
        String::from_utf8_lossy(&result.stderr)
    );
}

// ---------------------------------------------------------------------------
// String: Replace
// ---------------------------------------------------------------------------

#[test]
fn transform_replace() {
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "text\nhello world\nfoo world\n");
    let out = dir.path().join("out.csv");

    let config = PipelineConfig::csv_single(
        &csv,
        &out,
        NodeConfig::single(
            "n1",
            TransformConfig::with_params("Replace", "text", &[("from", "world"), ("to", "earth")]),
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
            out.utf8_or_abort("convert test path to UTF-8"),
        ])
        .output_or_abort("run cli command");
    assert!(
        result.status.success(),
        "replace: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let content = read_text(&out, "read output CSV");
    assert!(
        content.contains("earth"),
        "world should be replaced with earth: {content}"
    );
    assert!(
        !content.contains("world"),
        "world should not remain: {content}"
    );
}

#[test]
fn computed_column_requires_both_parameters_and_replaces_on_collision() {
    // `docs/transformations.md`: `output_column` and `expression` are required, an empty
    // `output_column` is refused (exit 3), and an `output_column` that names an existing
    // input column replaces it with `with_column` semantics.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "n,m\n1,2\n");
    let run = |params: serde_json::Value| {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": [{ "id": "n1", "name": "N", "input_source": "original",
                               "transformations": [{
                                   "type": "ComputedColumn", "column": "*",
                                   "description": "", "enabled": true, "params": params,
                                   "order": 0,
                               }] }],
            })
            .to_string(),
            "write a ComputedColumn pipeline",
        );
        std::fs::remove_file(dir.path().join("out.csv")).ok();
        let out = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run ComputedColumn");
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
            dir.path()
                .join("out.csv")
                .exists()
                .then(|| read_text(&dir.path().join("out.csv"), "read computed output")),
        )
    };

    let (code, stderr, _) = run(serde_json::json!({ "expression": "n * 2" }));
    assert_eq!(code, Some(4), "{stderr}");
    assert!(
        stderr.contains("Missing parameter 'output_column' for ComputedColumn transformation"),
        "{stderr}"
    );
    let (code, stderr, _) = run(serde_json::json!({ "output_column": "x" }));
    assert_eq!(code, Some(4), "{stderr}");
    assert!(
        stderr.contains("Missing parameter 'expression' for ComputedColumn transformation"),
        "{stderr}"
    );
    let (code, stderr, _) = run(serde_json::json!({ "output_column": "", "expression": "n * 2" }));
    assert_eq!(code, Some(3), "{stderr}");
    assert!(
        stderr.contains("ComputedColumn parameter 'output_column': must not be empty"),
        "{stderr}"
    );
    let (code, stderr, content) =
        run(serde_json::json!({ "output_column": "n", "expression": "n * 2" }));
    assert_eq!(code, Some(0), "{stderr}");
    assert_eq!(
        content.as_deref(),
        Some("n,m\n2,2\n"),
        "a colliding output_column replaces the input column"
    );
}

#[test]
fn rename_column_refuses_a_blank_or_missing_new_name() {
    // `docs/transformations.md`: a blank `RenameColumn` `new_name` fails before any data is
    // read, and the parameter is required.
    let dir = temp_dir();
    create_csv(dir.path(), "in.csv", "id,notes\n1,x\n");
    let run = |params: serde_json::Value| {
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": [{ "id": "n1", "name": "N", "input_source": "original",
                               "transformations": [{
                                   "type": "RenameColumn", "column": "notes",
                                   "description": "", "enabled": true, "params": params,
                                   "order": 0,
                               }] }],
            })
            .to_string(),
            "write a RenameColumn pipeline",
        );
        std::fs::remove_file(dir.path().join("out.csv")).ok();
        let out = cli()
            .env_remove("RUST_LOG")
            .current_dir(dir.path())
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run RenameColumn");
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
            dir.path()
                .join("out.csv")
                .exists()
                .then(|| read_text(&dir.path().join("out.csv"), "read renamed output")),
        )
    };

    let (code, stderr, _) = run(serde_json::json!({ "new_name": "" }));
    assert_eq!(code, Some(3), "{stderr}");
    assert!(
        stderr.contains("RenameColumn parameter 'new_name': must not be empty"),
        "{stderr}"
    );

    let (code, stderr, _) = run(serde_json::json!({}));
    assert_eq!(code, Some(4), "{stderr}");
    assert!(
        stderr.contains("RenameColumn transformation requires 'new_name' parameter"),
        "{stderr}"
    );

    let (code, stderr, content) = run(serde_json::json!({ "new_name": "comment" }));
    assert_eq!(code, Some(0), "{stderr}");
    assert_eq!(content.as_deref(), Some("id,comment\n1,x\n"));
}

#[test]
fn transform_replace_is_literal_and_refuses_an_empty_search() {
    // `docs/transformations.md`: `Replace` matches literal text (regex has its own
    // `RegexReplace`), `to` may be empty, and an empty `from` fails instead of matching
    // between every character.
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "text\nab.cd\nabXcd\n");
    let out = dir.path().join("out.csv");
    let run = |from: &str, to: &str| {
        let config = PipelineConfig::csv_single(
            &csv,
            &out,
            NodeConfig::single(
                "n1",
                TransformConfig::with_params("Replace", "text", &[("from", from), ("to", to)]),
            ),
        );
        let ncl = create_pipeline(dir.path(), &config);
        if out.exists() {
            must_ok(std::fs::remove_file(&out), "remove previous output");
        }
        let result = cli()
            .args([
                "-p",
                ncl.utf8_or_abort("convert test path to UTF-8"),
                "-i",
                csv.utf8_or_abort("convert test path to UTF-8"),
                "-o",
                out.utf8_or_abort("convert test path to UTF-8"),
            ])
            .output_or_abort("run Replace");
        (
            result.status.code(),
            String::from_utf8_lossy(&result.stderr).into_owned(),
            out.exists().then(|| read_text(&out, "read replaced output")),
        )
    };

    let (code, stderr, content) = run(".", "-");
    assert_eq!(code, Some(0), "{stderr}");
    assert_eq!(
        content.as_deref(),
        Some("text\nab-cd\nabXcd\n"),
        "a dot matches itself, not any character"
    );

    let (code, stderr, content) = run("X", "");
    assert_eq!(code, Some(0), "{stderr}");
    assert_eq!(
        content.as_deref(),
        Some("text\nab.cd\nabcd\n"),
        "an empty replacement deletes each match"
    );

    let (code, stderr, _) = run("", "X");
    assert_eq!(code, Some(3), "{stderr}");
    assert!(
        stderr.contains("Replace parameter 'from': must not be empty"),
        "{stderr}"
    );
}

// ---------------------------------------------------------------------------
// Parameters the executor cannot honor fail the run
// ---------------------------------------------------------------------------

#[test]
fn conditional_split_rejects_condition_with_the_where_clause_alias() {
    // The executor and validator used to disagree about which parameter wins when both were
    // present; the pair is ambiguous, so both now fail instead of silently choosing one.
    let dir = temp_dir();
    let csv = create_csv(dir.path(), "in.csv", "id,s\n1,a\n2,b\n");
    let out = dir.path().join("out.csv");
    let run = |params: &str| {
        write_text(
            &dir.path().join("pipeline.json"),
            &format!(
                r#"{{
  "version": "0.1.0",
  "io": {{ "input_files": ["in.csv"], "output_file": "out.csv" }},
  "pipeline": [{{
    "id": "n1", "name": "N", "input_source": "original",
    "transformations": [{{ "type": "ConditionalSplit", "column": "*", "description": "",
      "enabled": true, "params": {params}, "where_clause": null, "validate": null,
      "output_mode": "replace", "order": 0 }}]
  }}]
}}"#
            ),
            "write conditional split pipeline",
        );
        if out.exists() {
            must_ok(std::fs::remove_file(&out), "remove previous output");
        }
        let output = cli()
            .current_dir(dir.path())
            .env_remove("RUST_LOG")
            .args(["-p", "pipeline.json", "--overwrite"])
            .output_or_abort("run conditional split");
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        (output.status.code(), stderr, csv.clone())
    };

    let (code, stderr, _) = run(r#"{ "condition": "id > 1" }"#);
    assert_eq!(code, Some(0), "{stderr}");
    assert_eq!(read_text(&out, "read split output"), "id,s\n2,b\n");

    let (code, stderr, _) = run(r#"{ "where_clause": "id > 1" }"#);
    assert_eq!(code, Some(0), "{stderr}");
    assert_eq!(read_text(&out, "read split output"), "id,s\n2,b\n");

    for params in [
        r#"{ "condition": "id > 1", "where_clause": "id > 0" }"#,
        r#"{ "condition": "id >", "where_clause": "id > 1" }"#,
    ] {
        let (code, stderr, _) = run(params);
        assert_eq!(code, Some(3), "{stderr}");
        assert!(
            stderr.contains(
                "ConditionalSplit parameter 'where_clause': cannot be combined with 'condition'"
            ),
            "{stderr}"
        );
    }

    // A blank alias is absent, not a conflicting predicate.
    for params in [
        r#"{ "condition": "id > 1", "where_clause": "" }"#,
        r#"{ "condition": "id > 1", "where_clause": "   " }"#,
        r#"{ "condition": "", "where_clause": "id > 1" }"#,
    ] {
        let (code, stderr, _) = run(params);
        assert_eq!(code, Some(0), "{stderr}");
        assert_eq!(read_text(&out, "read split output"), "id,s\n2,b\n");
    }

    let (code, stderr, _) = run(r#"{ "columns": "id" }"#);
    assert_eq!(code, Some(3), "{stderr}");
    assert!(
        stderr.contains(
            "ConditionalSplit parameter 'condition': is required (params.condition, or params.where_clause from T.conditional_split)"
        ),
        "{stderr}"
    );
}
#[test]
fn transform_parameters_out_of_range_fail_the_run_instead_of_corrupting_the_column() {
    // Each of these used to succeed: Round with 400 places wrote NaN for every row, a
    // RegexExtract group the pattern does not define wrote an empty column, and a
    // multi-character pad fill was reported as "Invalid parameter value ''".
    // `Round` now fails while the pipeline loads (exit 3); the others still fail when the
    // transformation runs (exit 4).
    let cases: [(&str, &str, &[(&str, &str)], &str, &str, i32); 4] = [
        (
            "Round",
            "value",
            &[("decimals", "400")],
            "value\n1.234\n",
            "Round parameter 'decimals': must be an integer from 0 through 10, got 400",
            3,
        ),
        (
            "Round",
            "value",
            &[("decimals", "-1")],
            "value\n1.234\n",
            "Round parameter 'decimals': must be an integer from 0 through 10, got '-1'",
            3,
        ),
        (
            "RegexExtract",
            "email",
            &[("pattern", "@([^.]+)"), ("group", "5")],
            "email\na@x.com\n",
            "RegexExtract parameter 'group': the pattern has 1 capture group",
            3,
        ),
        (
            "PadLeft",
            "id",
            &[("length", "5"), ("fill_char", "ab")],
            "id\nx\n",
            "PadLeft parameter 'fill_char': must contain exactly one Unicode character",
            3,
        ),
    ];

    for (type_name, column, params, csv_text, expected, expected_code) in cases {
        let dir = temp_dir();
        let csv = create_csv(dir.path(), "in.csv", csv_text);
        let out = dir.path().join("out.csv");
        let config = PipelineConfig::csv_single(
            &csv,
            &out,
            NodeConfig::single(
                "n1",
                TransformConfig::with_params(type_name, column, params),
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
                out.utf8_or_abort("convert test path to UTF-8"),
            ])
            .output_or_abort("run cli command");
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert_eq!(
            result.status.code(),
            Some(expected_code),
            "{type_name}: {stderr}"
        );
        assert!(stderr.contains(expected), "{type_name}: {stderr}");
        assert!(!out.exists(), "{type_name}: a failed run publishes no output");
    }
}

#[test]
fn pad_length_is_capped_and_the_fill_is_one_character() {
    // `docs/transformations.md`: `length` is a nonnegative integer no greater than 1,000,000,
    // and `fill_char` is exactly one Unicode character. The cap and a multibyte fill had no
    // test, so padding by bytes instead of characters would have gone unnoticed.
    // `validate` refuses the same length before any row is read (exit 3), and the strict
    // Nickel contract refuses it at load with `PadLeft.length: value 1000001 exceeds maximum
    // 1000000`.
    let run = |params: std::collections::BTreeMap<&str, &str>| {
        let dir = temp_dir();
        create_csv(dir.path(), "in.csv", "s\nab\nabcdef\n");
        let out = dir.path().join("out.csv");
        write_text(
            &dir.path().join("p.json"),
            &serde_json::json!({
                "version": "0.1.0",
                "io": { "input_files": ["in.csv"], "output_file": "out.csv" },
                "pipeline": [{ "id": "n1", "name": "N", "input_source": "original",
                               "transformations": [{
                                   "type": "PadLeft", "column": "s", "description": "",
                                   "enabled": true, "params": params, "order": 0,
                               }] }],
            })
            .to_string(),
            "write a PadLeft JSON pipeline",
        );
        let result = cli()
            .current_dir(dir.path())
            .args(["-p", "p.json", "--overwrite"])
            .output_or_abort("run PadLeft");
        (
            result.status.code(),
            String::from_utf8_lossy(&result.stderr).into_owned(),
            out.exists().then(|| read_text(&out, "read padded output")),
        )
    };

    let (code, stderr, _) = run(std::collections::BTreeMap::from([("length", "1000001")]));
    assert_eq!(code, Some(3), "{stderr}");
    assert!(
        stderr.contains("PadLeft parameter 'length': must be at most 1000000 characters"),
        "{stderr}"
    );

    let (code, stderr, _) = run(std::collections::BTreeMap::from([("length", "x")]));
    assert_eq!(code, Some(3), "{stderr}");
    assert!(
        stderr.contains("PadLeft parameter 'length': must be a nonnegative integer fitting in u32"),
        "{stderr}"
    );

    let (code, stderr, out) = run(std::collections::BTreeMap::from([("length", "4"), ("fill_char", "é")]));
    assert_eq!(code, Some(0), "{stderr}");
    assert_eq!(
        out.as_deref(),
        Some("s\nééab\nabcdef\n"),
        "PadLeft pads by character (not byte), and a longer string is unchanged"
    );
}
