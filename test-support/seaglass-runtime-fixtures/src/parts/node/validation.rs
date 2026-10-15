fn validate_fixture_header(fixture: &NodeFixture) -> Result<(), NodeFixtureFailure> {
    validate_fixture_identity(fixture)?;
    validate_fixture_options(&fixture.options)
}

fn validate_fixture_identity(fixture: &NodeFixture) -> Result<(), NodeFixtureFailure> {
    validate_fixture_version(fixture.version)?;
    require_fixture_text(RequiredFixtureText {
        value: &fixture.id,
        error_label: NODE_FIXTURE_ERROR_MALFORMED_FIXTURE,
        message: "fixture id must not be empty",
    })?;
    require_fixture_text(RequiredFixtureText {
        value: &fixture.node.id,
        error_label: NODE_FIXTURE_ERROR_MISSING_NODE_ID,
        message: "node id must not be empty",
    })
}

fn validate_fixture_version(version: u16) -> Result<(), NodeFixtureFailure> {
    if version != NODE_FIXTURE_SUPPORTED_VERSION {
        return Err(NodeFixtureFailure::new(
            NODE_FIXTURE_ERROR_UNSUPPORTED_VERSION,
            format!(
                "fixture version {version} is not supported; expected {NODE_FIXTURE_SUPPORTED_VERSION}"
            ),
        ));
    }
    Ok(())
}

fn validate_fixture_options(options: &NodeFixtureOptions) -> Result<(), NodeFixtureFailure> {
    require_fixture_text(RequiredFixtureText {
        value: &options.timestamp,
        error_label: NODE_FIXTURE_ERROR_MALFORMED_FIXTURE,
        message: "execution timestamp must be caller-provided",
    })?;
    validate_shell_effect_policy(options.forbid_shell_effects)?;
    validate_fixture_timeout(options.timeout_millis)
}

fn validate_shell_effect_policy(forbid_shell_effects: bool) -> Result<(), NodeFixtureFailure> {
    if !forbid_shell_effects {
        return Err(NodeFixtureFailure::new(
            NODE_FIXTURE_ERROR_SHELL_EFFECT,
            "node fixtures must forbid file, browser, clock, and global-state effects",
        ));
    }
    Ok(())
}

fn validate_fixture_timeout(timeout_millis: Option<u64>) -> Result<(), NodeFixtureFailure> {
    if timeout_millis.is_some_and(|value| value < NODE_FIXTURE_MIN_TIMEOUT_MILLIS) {
        return Err(NodeFixtureFailure::new(
            NODE_FIXTURE_ERROR_INVALID_PARAMS,
            format!("timeout must be at least {NODE_FIXTURE_MIN_TIMEOUT_MILLIS}ms"),
        ));
    }
    Ok(())
}

struct RequiredFixtureText<'a> {
    value: &'a str,
    error_label: &'static str,
    message: &'static str,
}

fn require_fixture_text(request: RequiredFixtureText<'_>) -> Result<(), NodeFixtureFailure> {
    if request.value.is_empty() {
        return Err(NodeFixtureFailure::new(
            request.error_label,
            request.message,
        ));
    }
    Ok(())
}

fn validate_secondary_shape(fixture: &NodeFixture) -> Result<(), NodeFixtureFailure> {
    if let Some(table) = &fixture.secondary_input {
        validate_table_shape("secondary input", table)?;
    }
    Ok(())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "negative fixture validation builds owned failure diagnostics through non-const test APIs"
    )
)]
fn validate_expectation_shape(
    expectation: &NodeFixtureExpectation,
) -> Result<(), NodeFixtureFailure> {
    match expectation {
        NodeFixtureExpectation::Positive {
            output,
            diagnostics: _,
        } => validate_table_shape("expected output", output),
        NodeFixtureExpectation::Negative {
            error_label,
            diagnostics: _,
        } => {
            if error_label.is_empty() {
                Err(NodeFixtureFailure::new(
                    NODE_FIXTURE_ERROR_MALFORMED_FIXTURE,
                    "negative fixture error_label must not be empty",
                ))
            } else {
                Ok(())
            }
        }
    }
}

fn validate_table_shape(label: &str, table: &FixtureTable) -> Result<(), NodeFixtureFailure> {
    if table.columns.is_empty() {
        return Err(NodeFixtureFailure::new(
            NODE_FIXTURE_ERROR_MALFORMED_TABLE,
            format!("{label} must declare at least one column"),
        ));
    }
    assert_table_rectangular(table).map_err(|error| {
        NodeFixtureFailure::new(
            NODE_FIXTURE_ERROR_MALFORMED_TABLE,
            format!("{label} is not rectangular: {}", error.message()),
        )
    })
}

fn validate_operation_contract(fixture: &NodeFixture) -> Result<(), NodeFixtureFailure> {
    match &fixture.node.operation {
        NodeFixtureOperation::UppercaseColumn { column }
        | NodeFixtureOperation::RequireNonNull { column } => {
            validate_non_empty_param(RequiredOperationParam {
                label: "column",
                value: column,
            })?;
            validate_column_exists(&fixture.primary_input, column)
        }
        NodeFixtureOperation::JoinByKey {
            left_key,
            right_key,
            right_value_column,
            output_column,
        } => validate_join_contract(
            fixture,
            JoinOperationRef {
                left_key,
                right_key,
                right_value_column,
                output_column,
            },
        ),
        NodeFixtureOperation::ExportPreview { format } => {
            validate_non_empty_param(RequiredOperationParam {
                label: "format",
                value: format,
            })
        }
        NodeFixtureOperation::Unsupported { reason } => {
            validate_non_empty_param(RequiredOperationParam {
                label: "reason",
                value: reason,
            })
        }
    }
}

#[derive(Clone, Copy)]
struct JoinOperationRef<'a> {
    left_key: &'a str,
    right_key: &'a str,
    right_value_column: &'a str,
    output_column: &'a str,
}

fn validate_join_contract(
    fixture: &NodeFixture,
    operation: JoinOperationRef<'_>,
) -> Result<(), NodeFixtureFailure> {
    validate_join_parameters(operation)?;
    validate_column_exists(&fixture.primary_input, operation.left_key)?;
    validate_join_output_column(&fixture.primary_input, operation.output_column)?;
    let secondary = require_join_secondary(fixture)?;
    validate_column_exists(secondary, operation.right_key)?;
    validate_column_exists(secondary, operation.right_value_column)
}

fn validate_join_parameters(operation: JoinOperationRef<'_>) -> Result<(), NodeFixtureFailure> {
    for parameter in required_join_parameters(operation) {
        validate_non_empty_param(parameter)?;
    }
    Ok(())
}

fn required_join_parameters(operation: JoinOperationRef<'_>) -> [RequiredOperationParam<'_>; 4] {
    [
        RequiredOperationParam {
            label: "left_key",
            value: operation.left_key,
        },
        RequiredOperationParam {
            label: "right_key",
            value: operation.right_key,
        },
        RequiredOperationParam {
            label: "right_value_column",
            value: operation.right_value_column,
        },
        RequiredOperationParam {
            label: "output_column",
            value: operation.output_column,
        },
    ]
}

fn validate_join_output_column(
    primary_input: &FixtureTable,
    output_column: &str,
) -> Result<(), NodeFixtureFailure> {
    if column_index(primary_input, output_column).is_some() {
        return Err(NodeFixtureFailure::new(
            NODE_FIXTURE_ERROR_INVALID_PARAMS,
            format!("output column `{output_column}` already exists"),
        ));
    }
    Ok(())
}

fn require_join_secondary(fixture: &NodeFixture) -> Result<&FixtureTable, NodeFixtureFailure> {
    fixture.secondary_input.as_ref().ok_or_else(|| {
        NodeFixtureFailure::new(
            NODE_FIXTURE_ERROR_MALFORMED_FIXTURE,
            "join fixture must provide secondary_input",
        )
    })
}

struct RequiredOperationParam<'a> {
    label: &'static str,
    value: &'a str,
}

fn validate_non_empty_param(
    parameter: RequiredOperationParam<'_>,
) -> Result<(), NodeFixtureFailure> {
    if parameter.value.is_empty() {
        Err(NodeFixtureFailure::new(
            NODE_FIXTURE_ERROR_INVALID_PARAMS,
            format!("{} must not be empty", parameter.label),
        ))
    } else {
        Ok(())
    }
}

fn validate_column_exists(table: &FixtureTable, column: &str) -> Result<(), NodeFixtureFailure> {
    if column_index(table, column).is_some() {
        Ok(())
    } else {
        Err(NodeFixtureFailure::new(
            NODE_FIXTURE_ERROR_MISSING_COLUMN,
            format!("column `{column}` is not present"),
        ))
    }
}
