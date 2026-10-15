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
