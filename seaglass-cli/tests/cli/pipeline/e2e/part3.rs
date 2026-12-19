#[test]
fn synthetic_edge_cli_output_executes_through_runtime_cli() {
    let dir = temp_dir();
    let generated_input = dir.path().join("edge-generated-input.csv");
    let generation_summary = dir.path().join("edge-generated-summary.json");
    let runtime_output = dir.path().join("edge-runtime-output.csv");
    let pipeline_output_placeholder = dir.path().join("edge-placeholder.csv");
    let config = PipelineConfig::csv_single(
        &generated_input,
        &pipeline_output_placeholder,
        NodeConfig::single(
            "uppercase_name",
            TransformConfig::simple("UpperCase", "name"),
        )
        .with_validations(vec![
            ValidationBlock::warn(
                "amount range",
                "amount >= 10 AND amount <= 12",
                "amount must remain in generated range",
            ),
            ValidationBlock::warn(
                "status enum",
                "status IN ('new', 'paid')",
                "status must remain in generated enum",
            ),
            ValidationBlock::warn("name present", "name IS NOT NULL", "name must exist"),
        ]),
    );
    let pipeline = create_named_pipeline(dir.path(), "synthetic-edge-runtime-e2e.ncl", &config);

    let generate = run_generate_data_command_with_mode(
        &pipeline,
        &generated_input,
        &generation_summary,
        "edge",
    );
    let generate_stdout = String::from_utf8_lossy(&generate.stdout);
    let generate_stderr = String::from_utf8_lossy(&generate.stderr);
    assert!(
        generate.status.success(),
        "edge generate-data should succeed: stdout={generate_stdout} stderr={generate_stderr}"
    );
    assert_synthetic_cli_summary_for_mode(&generation_summary, &generated_input, "edge");
    assert_generated_cli_edge_csv(&read_text(&generated_input, "read edge synthetic CSV"));

    let runtime = run_pipeline_command(&pipeline, &generated_input, &runtime_output);
    let runtime_stdout = String::from_utf8_lossy(&runtime.stdout);
    let runtime_stderr = String::from_utf8_lossy(&runtime.stderr);
    assert!(
        runtime.status.success(),
        "runtime CLI should execute edge generated data: stdout={runtime_stdout} stderr={runtime_stderr}"
    );
    assert_synthetic_runtime_output(&read_text(&runtime_output, "read edge runtime output"));
}

fn synthetic_validation_config(
    input_path: &std::path::Path,
    output_path: &std::path::Path,
) -> PipelineConfig {
    PipelineConfig::csv_single(
        input_path,
        output_path,
        NodeConfig::single(
            "uppercase_name",
            TransformConfig::simple("UpperCase", "name"),
        )
        .with_validations(vec![
            ValidationBlock::strict(
                "amount range",
                "amount >= 10 AND amount <= 12",
                "amount must remain in generated range",
            ),
            ValidationBlock::strict(
                "status enum",
                "status IN ('new', 'paid')",
                "status must remain in generated enum",
            ),
            ValidationBlock::strict("name present", "name IS NOT NULL", "name must exist"),
        ]),
    )
}

#[test]
fn synthetic_invalid_cli_output_reports_runtime_validation_diagnostics() {
    let dir = temp_dir();
    let valid_input = dir.path().join("valid-generated-input.csv");
    let valid_summary = dir.path().join("valid-generated-summary.json");
    let valid_runtime_output = dir.path().join("valid-runtime-output.csv");
    let invalid_input = dir.path().join("invalid-generated-input.csv");
    let invalid_summary = dir.path().join("invalid-generated-summary.json");
    let invalid_runtime_output = dir.path().join("invalid-runtime-output.csv");
    let pipeline_output_placeholder = dir.path().join("validation-demo-placeholder.csv");
    let config = synthetic_validation_config(&valid_input, &pipeline_output_placeholder);
    let pipeline = create_named_pipeline(dir.path(), "synthetic-validation-demo.ncl", &config);

    let valid_generate =
        run_generate_data_command_with_mode(&pipeline, &valid_input, &valid_summary, "valid");
    let valid_stdout = String::from_utf8_lossy(&valid_generate.stdout);
    let valid_stderr = String::from_utf8_lossy(&valid_generate.stderr);
    assert!(
        valid_generate.status.success(),
        "valid generate-data should succeed: stdout={valid_stdout} stderr={valid_stderr}"
    );
    assert_synthetic_cli_summary_for_mode(&valid_summary, &valid_input, "valid");
    assert_generated_cli_csv(&read_text(&valid_input, "read valid synthetic CSV"));
    let valid_runtime = run_pipeline_command(&pipeline, &valid_input, &valid_runtime_output);
    let valid_runtime_stdout = String::from_utf8_lossy(&valid_runtime.stdout);
    let valid_runtime_stderr = String::from_utf8_lossy(&valid_runtime.stderr);
    assert!(
        valid_runtime.status.success(),
        "valid generated data should pass strict validation: stdout={valid_runtime_stdout} stderr={valid_runtime_stderr}"
    );
    assert_synthetic_runtime_output(&read_text(
        &valid_runtime_output,
        "read valid strict runtime output",
    ));

    let invalid_generate =
        run_generate_data_command_with_mode(&pipeline, &invalid_input, &invalid_summary, "invalid");
    let invalid_stdout = String::from_utf8_lossy(&invalid_generate.stdout);
    let invalid_stderr = String::from_utf8_lossy(&invalid_generate.stderr);
    assert!(
        invalid_generate.status.success(),
        "invalid generate-data should still write a fixture: stdout={invalid_stdout} stderr={invalid_stderr}"
    );
    assert_synthetic_cli_summary_for_mode(&invalid_summary, &invalid_input, "invalid");
    assert_generated_cli_invalid_csv(&read_text(&invalid_input, "read invalid synthetic CSV"));
    let invalid_runtime = run_pipeline_command(&pipeline, &invalid_input, &invalid_runtime_output);
    assert_synthetic_validation_diagnostics(&invalid_runtime, &invalid_runtime_output);
}

#[test]
fn invalid_mode_refuses_a_null_row_a_single_column_cannot_hold() {
    // `docs/synthetic-data-generator.md`: a single-column CSV cannot hold a null cell (the
    // null row would be a blank line the reader drops), so invalid mode fails with exit 3
    // instead of publishing rows that never reach the rule.
    let dir = temp_dir();
    // A not-null rule is the case a single column cannot violate: the only invalid value is
    // the null that a blank line would have to represent.
    let pipeline = create_named_pipeline(
        dir.path(),
        "single-column-not-null.ncl",
        &PipelineConfig::csv_single(
            &dir.path().join("unused-input.csv"),
            &dir.path().join("unused-output.csv"),
            NodeConfig::multi("passthrough", vec![]).with_validations(vec![
                ValidationBlock::strict(
                    "status present",
                    "status IS NOT NULL",
                    "status must be present",
                ),
            ]),
        ),
    );
    let csv = dir.path().join("invalid-single-column.csv");
    let summary = dir.path().join("invalid-single-column.json");

    let rejected = run_generate_data_command_with_mode(&pipeline, &csv, &summary, "invalid");
    let stderr = String::from_utf8_lossy(&rejected.stderr);
    assert_eq!(rejected.status.code(), Some(3), "{stderr}");
    assert!(
        stderr.contains("invalid mode cannot write a null cell into a single-column CSV"),
        "{stderr}"
    );
    assert!(!csv.exists(), "a refused generation publishes no CSV");
    assert!(!summary.exists(), "a refused generation writes no summary");
}

#[test]
fn synthetic_pipeline_strict_bounds_are_checked_by_runtime_and_replay() {
    let dir = temp_dir();
    let valid_input = dir.path().join("strict-valid.csv");
    let replay_input = dir.path().join("strict-replay.csv");
    let invalid_input = dir.path().join("strict-invalid.csv");
    let runtime_output = dir.path().join("strict-runtime.csv");
    let rejected_output = dir.path().join("strict-rejected.csv");
    let pipeline = create_named_pipeline(
        dir.path(),
        "synthetic-strict-bounds.ncl",
        &PipelineConfig::csv_single(
            &valid_input,
            &runtime_output,
            NodeConfig::single(
                "uppercase_name",
                TransformConfig::simple("UpperCase", "name"),
            )
            .with_validations(vec![ValidationBlock::strict(
                "exclusive amount",
                "amount > 10 AND amount < 12",
                "amount must equal 11",
            )]),
        ),
    );

    for (input, summary) in [
        (&valid_input, dir.path().join("strict-valid.json")),
        (&replay_input, dir.path().join("strict-replay.json")),
    ] {
        let generated = run_generate_data_command_with_mode(&pipeline, input, &summary, "valid");
        assert!(
            generated.status.success(),
            "valid generation failed: {}",
            String::from_utf8_lossy(&generated.stderr)
        );
    }
    let valid_csv = read_text(&valid_input, "read strict-bound generated CSV");
    assert_eq!(valid_csv, read_text(&replay_input, "read seeded replay"));
    assert_eq!(
        valid_csv.lines().count(),
        5,
        "four valid rows must be emitted"
    );
    assert!(
        valid_csv.lines().skip(1).all(|row| row.starts_with("11,")),
        "valid rows must satisfy both exclusive bounds: {valid_csv}"
    );
    let runtime = run_pipeline_command(&pipeline, &valid_input, &runtime_output);
    assert!(
        runtime.status.success(),
        "rule engine rejected valid generated rows: {}",
        String::from_utf8_lossy(&runtime.stderr)
    );

    let invalid = run_generate_data_command_with_mode(
        &pipeline,
        &invalid_input,
        &dir.path().join("strict-invalid.json"),
        "invalid",
    );
    assert!(
        invalid.status.success(),
        "invalid generation failed: {}",
        String::from_utf8_lossy(&invalid.stderr)
    );
    let invalid_csv = read_text(&invalid_input, "read strict-bound invalid CSV");
    assert!(
        invalid_csv
            .lines()
            .skip(1)
            .any(|row| !row.starts_with("11,")),
        "invalid mode must actually violate the exclusive rule: {invalid_csv}"
    );
    let rejected = run_pipeline_command(&pipeline, &invalid_input, &rejected_output);
    let rejected_stderr = String::from_utf8_lossy(&rejected.stderr);
    assert!(
        !rejected.status.success()
            && !rejected_output.exists()
            && rejected_stderr.contains("exclusive amount"),
        "strict rule engine should report the failed rule: {rejected_stderr}"
    );
}

#[test]
fn synthetic_mixed_numeric_rules_match_native_execution_in_any_order() {
    let dir = temp_dir();
    let arrangements: [&[&str]; 4] = [
        &["amount > 1 AND amount < 1.5"],
        &["amount < 1.5 AND amount > 1"],
        &["amount > 1", "amount < 1.5"],
        &["amount < 1.5", "amount > 1"],
    ];
    for (case_index, expressions) in arrangements.into_iter().enumerate() {
        let input = dir.path().join(format!("mixed-{case_index}.csv"));
        let rules = expressions
            .iter()
            .enumerate()
            .map(|(index, expression)| {
                ValidationBlock::strict(&format!("bound-{index}"), expression, "outside interval")
            })
            .collect();
        let pipeline = create_named_pipeline(
            dir.path(),
            &format!("mixed-{case_index}.ncl"),
            &PipelineConfig::csv_single(
                &input,
                &dir.path().join("unused.csv"),
                NodeConfig::multi("bounds", vec![]).with_validations(rules),
            ),
        );
        for mode in ["valid", "edge", "invalid"] {
            let summary = dir.path().join(format!("mixed-{case_index}-{mode}.json"));
            let generated = run_generate_data_command_with_mode(&pipeline, &input, &summary, mode);
            assert!(
                generated.status.success(),
                "{expressions:?} in {mode} must generate verified rows: {}",
                String::from_utf8_lossy(&generated.stderr)
            );
            let output = dir.path().join(format!("runtime-{case_index}-{mode}.csv"));
            let runtime = run_pipeline_command(&pipeline, &input, &output);
            let expected_exit = if mode == "invalid" { 4 } else { 0 };
            assert_eq!(
                runtime.status.code(),
                Some(expected_exit),
                "native execution disagreed with {expressions:?} in {mode}: {}",
                String::from_utf8_lossy(&runtime.stderr)
            );
            assert_eq!(output.exists(), mode != "invalid");
        }
    }
}

#[test]
fn synthetic_pipeline_rejects_unsupported_or_and_unsatisfiable_rules_before_output() {
    let dir = temp_dir();
    for (case_index, (name, expression)) in [
        ("partial-or", "amount >= 10 OR name LIKE 'A%'"),
        ("contradiction", "amount > 10 AND amount < 11"),
    ]
    .into_iter()
    .enumerate()
    {
        let out = dir.path().join(format!("case-{case_index}.csv"));
        let summary = dir.path().join(format!("case-{case_index}.json"));
        let pipeline = create_named_pipeline(
            dir.path(),
            &format!("case-{case_index}.ncl"),
            &PipelineConfig::csv_single(
                &out,
                &dir.path().join("unused.csv"),
                NodeConfig::single(
                    "uppercase_name",
                    TransformConfig::simple("UpperCase", "name"),
                )
                .with_validations(vec![ValidationBlock::strict(
                    name,
                    expression,
                    "unsupported or contradictory rule",
                )]),
            ),
        );
        let generated = run_generate_data_command(&pipeline, &out, &summary);
        let stderr = String::from_utf8_lossy(&generated.stderr);
        assert!(
            !generated.status.success() && stderr.contains(name),
            "{name} must fail on the intended rule before emitting alleged valid rows: {stderr}"
        );
        assert!(!out.exists(), "{name} must not publish CSV");
        assert!(!summary.exists(), "{name} must not publish summary");
    }
}

#[test]
fn synthetic_pipeline_only_skips_disabled_validation_even_if_active_is_false() {
    let dir = temp_dir();
    let out = dir.path().join("active-only.csv");
    let pipeline = dir.path().join("inactive-rule.ncl");
    let config = PipelineConfig::csv_single(
        &out,
        &dir.path().join("unused.csv"),
        NodeConfig::single(
            "uppercase_name",
            TransformConfig::simple("UpperCase", "name"),
        )
        .with_validations(vec![
            ValidationBlock::strict("inactive OR", "amount > 10 OR name LIKE 'A%'", "unused"),
            ValidationBlock::strict("active bound", "amount >= 20 AND amount <= 21", "bound"),
        ]),
    );
    let fixture = build_pipeline_ncl(&config);
    let disabled = fixture.replacen(
        "mode = \"strict\",\n          enabled = true,\n          active = true,",
        "mode = \"strict\",\n          enabled = false,\n          active = true,",
        1,
    );
    assert_ne!(
        fixture, disabled,
        "fixture should disable the first validation"
    );
    write_text(&pipeline, &disabled, "write inactive-rule Nickel pipeline");

    let generated =
        run_generate_data_command(&pipeline, &out, &dir.path().join("inactive-rule.json"));
    assert!(
        generated.status.success(),
        "inactive unsupported rule must not block valid rows: {}",
        String::from_utf8_lossy(&generated.stderr)
    );
    let csv = read_text(&out, "read active-only generated CSV");
    let header = must_some(csv.lines().next(), "read active-only header");
    let amount_index = must_some(
        header.split(',').position(|column| column == "amount"),
        "active amount column must exist",
    );
    for row in csv.lines().skip(1) {
        let amount = must_ok(
            row.split(',')
                .nth(amount_index)
                .unwrap_or_default()
                .parse::<i64>(),
            "parse active-only amount",
        );
        assert!((20..=21).contains(&amount), "active bound must hold: {csv}");
    }
    let active_false = fixture.replacen(
        "mode = \"strict\",\n          enabled = true,\n          active = true,",
        "mode = \"strict\",\n          enabled = true,\n          active = false,",
        1,
    );
    assert_ne!(
        fixture, active_false,
        "fixture should toggle the active flag"
    );
    let active_false_pipeline = dir.path().join("active-false-rule.ncl");
    write_text(
        &active_false_pipeline,
        &active_false,
        "write active-false Nickel pipeline",
    );
    let rejected_csv = dir.path().join("active-false.csv");
    let rejected_summary = dir.path().join("active-false.json");
    let rejected =
        run_generate_data_command(&active_false_pipeline, &rejected_csv, &rejected_summary);
    let rejected_stderr = String::from_utf8_lossy(&rejected.stderr);
    assert!(
        !rejected.status.success() && rejected_stderr.contains("inactive OR"),
        "enabled rule remains enforced even with active=false: {rejected_stderr}"
    );
    assert!(!rejected_csv.exists() && !rejected_summary.exists());
}

#[test]
fn synthetic_pipeline_invalid_not_null_fails_closed_before_csv_output() {
    let dir = temp_dir();
    let generated_csv = dir.path().join("missing-name.csv");
    let summary = dir.path().join("missing-name-summary.json");
    let pipeline = create_named_pipeline(
        dir.path(),
        "missing-name-rule.ncl",
        &PipelineConfig::csv_single(
            &generated_csv,
            &dir.path().join("missing-name-output.csv"),
            NodeConfig::single(
                "uppercase_name",
                TransformConfig::simple("UpperCase", "name"),
            )
            .with_validations(vec![ValidationBlock::strict(
                "name required",
                "name IS NOT NULL",
                "name must be present",
            )]),
        ),
    );

    let generated =
        run_generate_data_command_with_mode(&pipeline, &generated_csv, &summary, "invalid");
    let stderr = String::from_utf8_lossy(&generated.stderr);
    assert!(
        !generated.status.success() && stderr.contains("name required"),
        "invalid mode must not claim a non-null CSV string is null: {stderr}"
    );
    assert!(
        !generated_csv.exists() && !summary.exists(),
        "unverifiable null violation must not publish CSV or summary"
    );
    // The CSV writer's quoted empty string is a real string to the native loader.
    // It cannot serve as a failing IS NOT NULL fixture.
    write_text(
        &generated_csv,
        "name\n\"\"\n",
        "write quoted-empty name CSV",
    );
    let runtime_output = dir.path().join("quoted-empty-output.csv");
    let runtime = run_pipeline_command(&pipeline, &generated_csv, &runtime_output);
    assert!(
        runtime.status.success() && runtime_output.exists(),
        "native loader must not report a null violation for a quoted empty string: {}",
        String::from_utf8_lossy(&runtime.stderr)
    );
}

#[test]
fn synthetic_pipeline_csv_inference_mismatch_fails_before_publication() {
    let dir = temp_dir();
    // `status = '001'` no longer mismatches an integer-inferred column: the text reads as
    // the number 1, as in PostgreSQL, so the run and the generator agree.
    for literal in ["TRUE"] {
        let pipeline = synthetic_status_literal_pipeline(dir.path(), literal);
        for mode in ["valid", "edge"] {
            assert_synthetic_csv_rejection_preserves_outputs(dir.path(), &pipeline, literal, mode);
        }
    }
}

#[test]
fn synthetic_pipeline_csv_stable_status_literals_pass_native_execution() {
    let dir = temp_dir();
    for literal in ["paid", "true", "false"] {
        let pipeline = synthetic_status_literal_pipeline(dir.path(), literal);
        for mode in ["valid", "edge"] {
            let csv = dir.path().join(format!("{literal}-{mode}.csv"));
            let summary = dir.path().join(format!("{literal}-{mode}.json"));
            let generated = run_generate_data_command_with_mode(&pipeline, &csv, &summary, mode);
            assert!(
                generated.status.success(),
                "{literal}/{mode} generation must succeed: {}",
                String::from_utf8_lossy(&generated.stderr)
            );
            let metadata = parse_json(&summary, "read stable literal summary");
            assert_eq!(metadata["rows"], 4);
            assert_eq!(metadata["mode"], mode);
            assert_eq!(metadata["csv_formula_policy"], "escape");
            let runtime_output = dir.path().join(format!("runtime-{literal}-{mode}.csv"));
            let runtime = run_pipeline_command(&pipeline, &csv, &runtime_output);
            assert!(
                runtime.status.success(),
                "native execution must accept {literal}/{mode}: {}",
                String::from_utf8_lossy(&runtime.stderr)
            );
            assert!(
                runtime_output.exists(),
                "native execution must publish output"
            );
        }
    }
}

/// A pipeline authored with the stdlib helpers rather than hand-written predicates.
const STDLIB_HELPER_PIPELINE: &str = r#"let T = import "transforms.ncl" in
let V = import "validations.ncl" in
{
  version = "0.1.0",
  io = {
    delimiter = ",",
    has_header = true,
    input_files = ["helpers-input.csv"],
    input_format = "csv",
    output_file = "helpers-output.csv",
    output_format = "csv",
  },
  pipeline = [
    {
      id = "node_1",
      input_source = "original",
      name = "Stdlib helpers",
      transformations = [ T.upper "name" ],
      validations = V.with_indices [
        (V.not_null "name" "name required") & { mode = "fail" },
        (V.in_range "age" 18 20 "age out of range") & { mode = "fail" },
        (V.one_of "status" ["new", "paid"] "bad status") & { mode = "fail" },
      ],
    },
  ],
}
"#;

#[test]
fn synthetic_pipeline_accepts_the_stdlib_not_null_range_and_one_of_helpers() {
    let dir = temp_dir();
    let pipeline = dir.path().join("stdlib-helpers.ncl");
    write_text(
        &pipeline,
        STDLIB_HELPER_PIPELINE,
        "write stdlib helper pipeline",
    );

    let valid_csv = dir.path().join("helpers-valid.csv");
    let generated = run_generate_data_command_with_mode(
        &pipeline,
        &valid_csv,
        &dir.path().join("helpers-valid.json"),
        "valid",
    );
    assert!(
        generated.status.success(),
        "generate-data must accept the stdlib helpers: {}",
        String::from_utf8_lossy(&generated.stderr)
    );
    let runtime = run_pipeline_command(&pipeline, &valid_csv, &dir.path().join("valid-out.csv"));
    assert!(
        runtime.status.success(),
        "rows generated from the helpers must satisfy them: {}",
        String::from_utf8_lossy(&runtime.stderr)
    );

    let invalid_csv = dir.path().join("helpers-invalid.csv");
    let generated = run_generate_data_command_with_mode(
        &pipeline,
        &invalid_csv,
        &dir.path().join("helpers-invalid.json"),
        "invalid",
    );
    assert!(
        generated.status.success(),
        "invalid mode must still write a fixture: {}",
        String::from_utf8_lossy(&generated.stderr)
    );
    let runtime =
        run_pipeline_command(&pipeline, &invalid_csv, &dir.path().join("invalid-out.csv"));
    let stderr = String::from_utf8_lossy(&runtime.stderr);
    assert!(
        !runtime.status.success(),
        "rows generated as invalid must fail the helpers in fail mode: {stderr}"
    );
    assert!(
        stderr.contains("fail-mode violation(s)"),
        "the failure must come from a helper's violations: {stderr}"
    );
}

// ===========================================================================
// 2. Data cleaning pipeline
// ===========================================================================

#[test]
fn e2e_data_cleaning_pipeline() {
    let dir = temp_dir();
    let csv = "name,email,age\n  Alice  ,ALICE@EMAIL.COM,30\n  Bob  ,bob@email.com,25\n  Charlie  ,CHARLIE@EMAIL.COM,40\n";

    let (ok, _stdout, stderr, content) = run_pipeline(
        dir.path(),
        csv,
        vec![NodeConfig::multi(
            "clean",
            vec![
                TransformConfig::simple("Trim", "name"),
                TransformConfig::simple("LowerCase", "email"),
                TransformConfig::simple("UpperCase", "name"),
            ],
        )],
    );

    assert!(ok, "data cleaning should succeed: {stderr}");
    let content = must_some(content, "expected pipeline output content");
    // Names trimmed + uppercased
    assert!(
        content.contains("ALICE"),
        "name should be uppercased: {content}"
    );
    assert!(
        !content.contains("  ALICE"),
        "name should be trimmed: {content}"
    );
    // Emails lowercased
    assert!(
        content.contains("alice@email.com"),
        "email should be lowercased: {content}"
    );
    assert!(
        !content.contains("ALICE@EMAIL.COM"),
        "original email should not remain: {content}"
    );
}

// ===========================================================================
// 2. Multi-node chain: clean → transform → filter
// ===========================================================================

#[test]
fn e2e_three_node_chain() {
    let dir = temp_dir();
    let csv =
        "product,price,quantity\n  Widget  ,19.99,10\n  Gadget  ,99.50,3\n  Doohickey  ,5.25,50\n";

    let (ok, _stdout, stderr, content) = run_pipeline(
        dir.path(),
        csv,
        vec![
            // Node 1: clean product names
            NodeConfig::single("node_clean", TransformConfig::simple("Trim", "product")),
            // Node 2: uppercase names
            NodeConfig::chained(
                "node_transform",
                "node_clean",
                TransformConfig::simple("UpperCase", "product"),
            ),
            // Node 3: filter expensive items
            NodeConfig::chained(
                "node_filter",
                "node_transform",
                TransformConfig::filter("price > 10"),
            ),
        ],
    );

    assert!(ok, "three-node chain should succeed: {stderr}");
    let content = must_some(content, "expected pipeline output content");
    assert!(
        content.contains("WIDGET"),
        "Widget should be uppercased: {content}"
    );
    assert!(
        content.contains("GADGET"),
        "Gadget should be uppercased: {content}"
    );
    assert!(
        !content.contains("DOOHICKEY"),
        "Doohickey ($5.25) should be filtered: {content}"
    );
}

// ===========================================================================
// 3. Numeric processing pipeline
// ===========================================================================
