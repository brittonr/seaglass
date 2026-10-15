fn assert_positive_node_fixture(
    fixture: &NodeFixture,
    expected_output: &FixtureTable,
    expected_diagnostics: &[NodeFixtureDiagnostic],
) -> Result<NodeFixtureReport, NodeFixtureFailure> {
    let report = run_node_fixture(fixture)?;
    if let Some(error_label) = &report.error_label {
        return Err(NodeFixtureFailure::new(
            error_label.clone(),
            format!("positive fixture `{}` failed", fixture.id),
        ));
    }
    assert_report_output(expected_output, &report)?;
    assert_report_diagnostics(expected_diagnostics, &report)?;
    Ok(report)
}

fn assert_negative_node_fixture(
    fixture: &NodeFixture,
    expected_error_label: &str,
    expected_diagnostics: &[NodeFixtureDiagnostic],
) -> Result<NodeFixtureReport, NodeFixtureFailure> {
    match run_node_fixture(fixture) {
        Ok(report) => {
            assert_negative_report(report, fixture, expected_error_label, expected_diagnostics)
        }
        Err(error) if error.label() == expected_error_label => {
            Ok(contract_failure_report(fixture, error))
        }
        Err(error) => Err(NodeFixtureFailure::new(
            NODE_FIXTURE_ERROR_EXPECTATION_MISMATCH,
            format!(
                "negative fixture `{}` expected `{expected_error_label}` but contract failed with `{}`",
                fixture.id,
                error.label()
            ),
        )),
    }
}

fn assert_negative_report(
    report: NodeFixtureReport,
    fixture: &NodeFixture,
    expected_error_label: &str,
    expected_diagnostics: &[NodeFixtureDiagnostic],
) -> Result<NodeFixtureReport, NodeFixtureFailure> {
    match report.error_label.as_deref() {
        Some(actual_label) if actual_label == expected_error_label => {
            assert_report_diagnostics(expected_diagnostics, &report)?;
            Ok(report)
        }
        Some(actual_label) => Err(NodeFixtureFailure::new(
            NODE_FIXTURE_ERROR_EXPECTATION_MISMATCH,
            format!(
                "negative fixture `{}` expected `{expected_error_label}` but got `{actual_label}`",
                fixture.id
            ),
        )),
        None => Err(NodeFixtureFailure::new(
            NODE_FIXTURE_ERROR_UNEXPECTED_SUCCESS,
            format!("negative fixture `{}` unexpectedly passed", fixture.id),
        )),
    }
}

fn assert_report_output(
    expected_output: &FixtureTable,
    report: &NodeFixtureReport,
) -> Result<(), NodeFixtureFailure> {
    let Some(actual_output) = report.output.as_ref() else {
        return Err(NodeFixtureFailure::new(
            NODE_FIXTURE_ERROR_EXPECTATION_MISMATCH,
            "expected output table but report had none",
        ));
    };
    if expected_output == actual_output {
        Ok(())
    } else {
        Err(NodeFixtureFailure::new(
            NODE_FIXTURE_ERROR_EXPECTATION_MISMATCH,
            format!(
                "output mismatch: expected {:?} actual {:?}",
                expected_output, actual_output
            ),
        ))
    }
}

fn assert_report_diagnostics(
    expected_diagnostics: &[NodeFixtureDiagnostic],
    report: &NodeFixtureReport,
) -> Result<(), NodeFixtureFailure> {
    if expected_diagnostics == report.diagnostics.as_slice() {
        Ok(())
    } else {
        Err(NodeFixtureFailure::new(
            NODE_FIXTURE_ERROR_EXPECTATION_MISMATCH,
            format!(
                "diagnostics mismatch: expected {:?} actual {:?}",
                expected_diagnostics, report.diagnostics
            ),
        ))
    }
}

fn contract_failure_report(fixture: &NodeFixture, error: NodeFixtureFailure) -> NodeFixtureReport {
    NodeFixtureReport {
        fixture_id: fixture.id.clone(),
        node_id: fixture.node.id.clone(),
        timestamp: fixture.options.timestamp.clone(),
        output: None,
        diagnostics: Vec::new(),
        error_label: Some(error.label),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "fixture column lookup uses iterator APIs that are not available as const"
    )
)]
fn column_index(table: &FixtureTable, column: &str) -> Option<usize> {
    table
        .columns
        .iter()
        .position(|candidate| candidate == column)
}

fn fixture_value_key(value: &FixtureValue) -> String {
    match value {
        FixtureValue::Null => "null".to_string(),
        FixtureValue::Boolean(value) => format!("bool:{value}"),
        FixtureValue::Integer(value) => format!("int:{value}"),
        FixtureValue::FloatBits(value) => format!("floatbits:{value}"),
        FixtureValue::Text(value) => format!("text:{value}"),
    }
}

fn export_preview_diagnostic(format: &str) -> NodeFixtureDiagnostic {
    NodeFixtureDiagnostic {
        code: DIAGNOSTIC_EXPORT_PREVIEW.to_string(),
        severity: NodeFixtureDiagnosticSeverity::Info,
        message: format!("export preview for {format} produced no shell side effects"),
    }
}

struct OperationOutcome {
    output: Option<FixtureTable>,
    diagnostics: Vec<NodeFixtureDiagnostic>,
    error_label: Option<String>,
}

impl OperationOutcome {
    fn success(output: FixtureTable, diagnostics: Vec<NodeFixtureDiagnostic>) -> Self {
        Self {
            output: Some(output),
            diagnostics,
            error_label: None,
        }
    }

    fn failure(
        error_label: &str,
        severity: NodeFixtureDiagnosticSeverity,
        message: String,
    ) -> Self {
        Self::failure_with_diagnostic(
            error_label,
            NodeFixtureDiagnostic {
                code: error_label.to_string(),
                severity,
                message,
            },
        )
    }

    fn failure_with_diagnostic(error_label: &str, diagnostic: NodeFixtureDiagnostic) -> Self {
        Self {
            output: None,
            diagnostics: vec![diagnostic],
            error_label: Some(error_label.to_string()),
        }
    }
}
