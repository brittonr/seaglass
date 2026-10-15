fn execute_node_operation(fixture: &NodeFixture) -> NodeFixtureReport {
    report_from_outcome(execute_operation(fixture))
}

fn execute_operation(fixture: &NodeFixture) -> OperationOutcome {
    match &fixture.node.operation {
        NodeFixtureOperation::UppercaseColumn { column } => execute_uppercase(fixture, column),
        NodeFixtureOperation::RequireNonNull { column } => {
            execute_require_non_null(fixture, column)
        }
        NodeFixtureOperation::JoinByKey {
            left_key,
            right_key,
            right_value_column,
            output_column,
        } => execute_join(
            fixture,
            JoinOperationRef {
                left_key,
                right_key,
                right_value_column,
                output_column,
            },
        ),
        NodeFixtureOperation::ExportPreview { format } => execute_export_preview(fixture, format),
        NodeFixtureOperation::Unsupported { reason } => OperationOutcome::failure(
            NODE_FIXTURE_ERROR_UNSUPPORTED_NODE,
            NodeFixtureDiagnosticSeverity::Error,
            format!("unsupported node operation: {reason}"),
        ),
    }
}

fn report_from_outcome(outcome: OperationOutcome) -> NodeFixtureReport {
    NodeFixtureReport {
        fixture_id: String::new(),
        node_id: String::new(),
        timestamp: String::new(),
        output: outcome.output,
        diagnostics: outcome.diagnostics,
        error_label: outcome.error_label,
    }
}

fn execute_uppercase(fixture: &NodeFixture, column: &str) -> OperationOutcome {
    let Some(target_index) = column_index(&fixture.primary_input, column) else {
        return OperationOutcome::failure(
            NODE_FIXTURE_ERROR_MISSING_COLUMN,
            NodeFixtureDiagnosticSeverity::Error,
            format!("column `{column}` is not present"),
        );
    };
    let mut output = fixture.primary_input.clone();
    if uppercase_rows(&mut output.rows, target_index).is_err() {
        return OperationOutcome::failure(
            NODE_FIXTURE_ERROR_INVALID_CELL_TYPE,
            NodeFixtureDiagnosticSeverity::Error,
            format!("column `{column}` contains a non-text value"),
        );
    }
    OperationOutcome::success(output, Vec::new())
}

fn uppercase_rows(rows: &mut [Vec<FixtureValue>], target_index: usize) -> Result<(), ()> {
    for row in rows {
        uppercase_cell(row.get_mut(target_index))?;
    }
    Ok(())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "fixture text mutation uses Unicode uppercase allocation that is not const"
    )
)]
fn uppercase_cell(value: Option<&mut FixtureValue>) -> Result<(), ()> {
    match value {
        Some(FixtureValue::Text(value)) => {
            *value = value.to_uppercase();
            Ok(())
        }
        Some(FixtureValue::Null) => Ok(()),
        Some(_) | None => Err(()),
    }
}

fn execute_require_non_null(fixture: &NodeFixture, column: &str) -> OperationOutcome {
    let Some(target_index) = column_index(&fixture.primary_input, column) else {
        return OperationOutcome::failure(
            NODE_FIXTURE_ERROR_MISSING_COLUMN,
            NodeFixtureDiagnosticSeverity::Error,
            format!("column `{column}` is not present"),
        );
    };
    let has_missing_value = fixture
        .primary_input
        .rows
        .iter()
        .any(|row| matches!(row.get(target_index), Some(FixtureValue::Null) | None));
    if has_missing_value {
        return required_value_failure(column);
    }
    OperationOutcome::success(fixture.primary_input.clone(), Vec::new())
}

fn required_value_failure(column: &str) -> OperationOutcome {
    OperationOutcome::failure_with_diagnostic(
        NODE_FIXTURE_ERROR_REQUIRED_VALUE_MISSING,
        NodeFixtureDiagnostic {
            code: DIAGNOSTIC_REQUIRED_VALUE_MISSING.to_string(),
            severity: NodeFixtureDiagnosticSeverity::Error,
            message: format!("column `{column}` contains a missing required value"),
        },
    )
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "fixture join execution builds owned indexes and diagnostics through non-const test APIs"
    )
)]
fn execute_join(fixture: &NodeFixture, operation: JoinOperationRef<'_>) -> OperationOutcome {
    let secondary = match join_secondary_input(fixture) {
        Ok(secondary) => secondary,
        Err(outcome) => return outcome,
    };
    let columns = match join_column_indexes(fixture, secondary, operation) {
        Ok(columns) => columns,
        Err(outcome) => return outcome,
    };
    let index = match build_join_index(JoinIndexRequest { secondary, columns }) {
        Ok(index) => index,
        Err(outcome) => return outcome,
    };
    join_primary_rows(fixture, &index, columns.left_key_index, operation)
}

#[derive(Clone, Copy)]
struct JoinColumnIndexes {
    left_key_index: usize,
    right_key_index: usize,
    right_value_index: usize,
}

fn join_secondary_input(fixture: &NodeFixture) -> Result<&FixtureTable, OperationOutcome> {
    fixture.secondary_input.as_ref().ok_or_else(|| {
        OperationOutcome::failure(
            NODE_FIXTURE_ERROR_MALFORMED_FIXTURE,
            NodeFixtureDiagnosticSeverity::Error,
            "join fixture must provide secondary_input".to_string(),
        )
    })
}

fn join_column_indexes(
    fixture: &NodeFixture,
    secondary: &FixtureTable,
    operation: JoinOperationRef<'_>,
) -> Result<JoinColumnIndexes, OperationOutcome> {
    Ok(JoinColumnIndexes {
        left_key_index: required_column_index(&fixture.primary_input, operation.left_key)?,
        right_key_index: required_column_index(secondary, operation.right_key)?,
        right_value_index: required_column_index(secondary, operation.right_value_column)?,
    })
}

fn required_column_index(table: &FixtureTable, column: &str) -> Result<usize, OperationOutcome> {
    column_index(table, column).ok_or_else(|| {
        OperationOutcome::failure(
            NODE_FIXTURE_ERROR_MISSING_COLUMN,
            NodeFixtureDiagnosticSeverity::Error,
            format!("column `{column}` is not present"),
        )
    })
}

struct JoinIndexRequest<'a> {
    secondary: &'a FixtureTable,
    columns: JoinColumnIndexes,
}

fn build_join_index(
    request: JoinIndexRequest<'_>,
) -> Result<std::collections::BTreeMap<String, FixtureValue>, OperationOutcome> {
    let mut index = std::collections::BTreeMap::new();
    for row in &request.secondary.rows {
        let (key, value) = join_index_entry(row, request.columns)?;
        if index.insert(key.clone(), value).is_some() {
            return Err(OperationOutcome::failure(
                NODE_FIXTURE_ERROR_JOIN_KEY_DUPLICATE,
                NodeFixtureDiagnosticSeverity::Error,
                format!("right side has duplicate key {key}"),
            ));
        }
    }
    Ok(index)
}

fn join_index_entry(
    row: &[FixtureValue],
    columns: JoinColumnIndexes,
) -> Result<(String, FixtureValue), OperationOutcome> {
    let key_value = row
        .get(columns.right_key_index)
        .ok_or_else(|| missing_join_value("right key is missing from a secondary row"))?;
    let output_value = row
        .get(columns.right_value_index)
        .ok_or_else(|| missing_join_value("right value is missing from a secondary row"))?;
    Ok((fixture_value_key(key_value), output_value.clone()))
}

fn missing_join_value(message: &'static str) -> OperationOutcome {
    OperationOutcome::failure(
        NODE_FIXTURE_ERROR_JOIN_KEY_MISSING,
        NodeFixtureDiagnosticSeverity::Error,
        message.to_string(),
    )
}

fn join_primary_rows(
    fixture: &NodeFixture,
    index: &std::collections::BTreeMap<String, FixtureValue>,
    left_key_index: usize,
    operation: JoinOperationRef<'_>,
) -> OperationOutcome {
    let mut output = FixtureTable {
        columns: fixture.primary_input.columns.clone(),
        rows: Vec::with_capacity(fixture.primary_input.rows.len()),
    };
    output.columns.push(operation.output_column.to_string());
    for row in &fixture.primary_input.rows {
        let joined_row = match join_primary_row(row, index, left_key_index, operation.left_key) {
            Ok(joined_row) => joined_row,
            Err(outcome) => return outcome,
        };
        output.rows.push(joined_row);
    }
    OperationOutcome::success(output, Vec::new())
}

fn join_primary_row(
    row: &[FixtureValue],
    index: &std::collections::BTreeMap<String, FixtureValue>,
    left_key_index: usize,
    left_key: &str,
) -> Result<Vec<FixtureValue>, OperationOutcome> {
    let key_value = row
        .get(left_key_index)
        .ok_or_else(|| missing_join_value("left join key is missing from a primary row"))?;
    let key = fixture_value_key(key_value);
    let joined_value = index.get(&key).ok_or_else(|| {
        OperationOutcome::failure(
            NODE_FIXTURE_ERROR_JOIN_KEY_MISSING,
            NodeFixtureDiagnosticSeverity::Error,
            format!("right side has no row for {left_key} key {key}"),
        )
    })?;
    let mut joined_row = row.to_vec();
    joined_row.push(joined_value.clone());
    Ok(joined_row)
}

fn execute_export_preview(fixture: &NodeFixture, format: &str) -> OperationOutcome {
    OperationOutcome::success(
        fixture.primary_input.clone(),
        vec![export_preview_diagnostic(format)],
    )
}
