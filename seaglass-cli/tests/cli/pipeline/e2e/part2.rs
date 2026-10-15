fn assert_synthetic_runtime_output(content: &str) {
    assert!(
        content.starts_with("amount,name,status\n"),
        "runtime output should preserve generated columns: {content}"
    );
    let rows: Vec<&str> = content.lines().skip(1).collect();
    assert_eq!(
        rows.len(),
        4,
        "runtime output should preserve generated row count"
    );
    for row in rows {
        let fields: Vec<&str> = row.split(',').collect();
        assert_eq!(
            fields.len(),
            3,
            "runtime row should have three fields: {row}"
        );
        let amount = must_ok(fields[0].parse::<i64>(), "parse runtime amount");
        assert!(
            (10..=12).contains(&amount),
            "runtime amount should satisfy inferred range: {row}"
        );
        assert_eq!(
            fields[1],
            fields[1].to_ascii_uppercase(),
            "runtime should uppercase generated name values: {row}"
        );
        assert!(
            matches!(fields[2], "new" | "paid"),
            "runtime status should satisfy inferred enum: {row}"
        );
    }
}

fn assert_generated_cli_invalid_csv(content: &str) {
    assert!(
        content.starts_with("amount,name,status\n"),
        "invalid generated CSV should include inferred header: {content}"
    );
    let rows: Vec<&str> = content.lines().skip(1).collect();
    assert_eq!(
        rows.len(),
        4,
        "invalid generated CSV should contain requested rows"
    );
    let has_invalid_amount = rows.iter().any(|row| {
        let amount = row.split(',').next().unwrap_or_default();
        amount
            .parse::<i64>()
            .map(|value| !(10..=12).contains(&value))
            .unwrap_or(true)
    });
    let has_invalid_status = rows.iter().any(|row| {
        let status = row.split(',').nth(2).unwrap_or_default();
        !matches!(status, "new" | "paid")
    });
    let has_invalid_constraint = has_invalid_amount || has_invalid_status;
    assert!(
        has_invalid_constraint,
        "invalid generated CSV should violate amount or status constraints: {content}"
    );
}

fn assert_generated_cli_edge_csv(content: &str) {
    assert!(
        content.starts_with("amount,name,status\n"),
        "edge generated CSV should include inferred header: {content}"
    );
    let rows: Vec<&str> = content.lines().skip(1).collect();
    assert_eq!(
        rows.len(),
        4,
        "edge generated CSV should contain requested rows"
    );
    let amounts = rows
        .iter()
        .map(|row| {
            must_ok(
                row.split(',').next().unwrap_or_default().parse::<i64>(),
                "edge amount should parse",
            )
        })
        .collect::<Vec<_>>();
    assert!(
        amounts.contains(&10),
        "edge CSV should include minimum amount: {content}"
    );
    assert!(
        amounts.contains(&12),
        "edge CSV should include maximum amount: {content}"
    );
    for row in rows {
        let fields: Vec<&str> = row.split(',').collect();
        assert_eq!(fields.len(), 3, "edge row should have three fields: {row}");
        assert!(
            !fields[1].is_empty(),
            "edge name should be generated: {row}"
        );
        assert!(
            matches!(fields[2], "new" | "paid"),
            "edge status should satisfy inferred enum: {row}"
        );
    }
}

fn assert_synthetic_validation_diagnostics(
    output: &std::process::Output,
    invalid_runtime_output: &std::path::Path,
) {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success(),
        "invalid generated data must fail strict validation: stdout={stdout} stderr={stderr}"
    );
    assert!(
        stderr.contains("validation 'amount range' reported")
            && stderr.contains("fail-mode violation(s)"),
        "strict validation failure must identify the violated constraint: {stderr}"
    );
    assert!(
        !invalid_runtime_output.exists(),
        "fail-mode validation must not publish an invalid output"
    );
}

/// Run the CLI and return (success, stdout, stderr, output_content).
fn run_pipeline(
    dir: &std::path::Path,
    csv_content: &str,
    nodes: Vec<NodeConfig>,
) -> (bool, String, String, Option<String>) {
    let csv = create_csv(dir, "in.csv", csv_content);
    let out = dir.join("out.csv");
    let config = PipelineConfig {
        input_path: csv.clone(),
        output_path: out.clone(),
        input_format: "csv".into(),
        output_format: "csv".into(),
        delimiter: None,
        nodes,
    };
    let ncl = create_pipeline(dir, &config);
    let result = run_pipeline_command(&ncl, &csv, &out);
    let stdout = String::from_utf8_lossy(&result.stdout).to_string();
    let stderr = String::from_utf8_lossy(&result.stderr).to_string();
    let content = read_optional_output(&out);
    (result.status.success(), stdout, stderr, content)
}

// ===========================================================================
// 1. Synthetic generation → runtime handoff
// ===========================================================================

#[test]
fn synthetic_generate_data_cli_output_executes_through_runtime_cli() {
    let dir = temp_dir();
    let generated_input = dir.path().join("generated-input.csv");
    let generation_summary = dir.path().join("generated-summary.json");
    let runtime_output = dir.path().join("runtime-output.csv");
    let pipeline_output_placeholder = dir.path().join("pipeline-output-placeholder.csv");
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
    let pipeline = create_named_pipeline(dir.path(), "synthetic-runtime-e2e.ncl", &config);

    let generate = run_generate_data_command(&pipeline, &generated_input, &generation_summary);
    let generate_stdout = String::from_utf8_lossy(&generate.stdout);
    let generate_stderr = String::from_utf8_lossy(&generate.stderr);
    assert!(
        generate.status.success(),
        "generate-data should succeed: stdout={generate_stdout} stderr={generate_stderr}"
    );
    assert_synthetic_cli_summary(&generation_summary, &generated_input);
    assert_generated_cli_csv(&read_text(&generated_input, "read generated synthetic CSV"));

    let runtime = run_pipeline_command(&pipeline, &generated_input, &runtime_output);
    let runtime_stdout = String::from_utf8_lossy(&runtime.stdout);
    let runtime_stderr = String::from_utf8_lossy(&runtime.stderr);
    assert!(
        runtime.status.success(),
        "runtime CLI should execute generated data: stdout={runtime_stdout} stderr={runtime_stderr}"
    );
    assert_synthetic_runtime_output(&read_text(&runtime_output, "read synthetic runtime output"));
}
