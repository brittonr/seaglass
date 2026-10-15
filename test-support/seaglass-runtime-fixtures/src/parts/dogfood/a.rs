/// Shared contract for the supported browser dogfood smoke path.
#[must_use]
pub fn dogfood_ui_smoke_contract() -> DogfoodUiSmokeContract {
    let fixture = basic_uppercase_fixture();
    let Some(expected) = fixture.expected.output.as_ref() else {
        return DogfoodUiSmokeContract {
            runtime_fixture_id: fixture.id,
            native_observation: fixture.expected,
            validation_failures: 1,
            workflow_steps: Vec::new(),
            expectations: Vec::new(),
            unsupported_browser_differences: vec!["missing dogfood fixture output".to_string()],
        };
    };
    assert!(
        !expected.columns.is_empty(),
        "smoke fixture must expose columns"
    );
    assert!(!expected.rows.is_empty(), "smoke fixture must expose rows");
    let text_value_count = expected
        .rows
        .iter()
        .flatten()
        .filter(|value| matches!(value, FixtureValue::Text(_)))
        .count();
    let mut expectations = Vec::with_capacity(
        1usize
            .saturating_add(expected.columns.len())
            .saturating_add(text_value_count),
    );
    expectations.push(DogfoodUiExpectation {
        name: "fixture id visible".to_string(),
        visible_text: fixture.id.clone(),
    });
    for column in &expected.columns {
        expectations.push(DogfoodUiExpectation {
            name: format!("column {column} visible"),
            visible_text: column.clone(),
        });
    }
    for row in &expected.rows {
        for value in row {
            if let FixtureValue::Text(text) = value {
                expectations.push(DogfoodUiExpectation {
                    name: format!("value {text} visible"),
                    visible_text: text.clone(),
                });
            }
        }
    }
    DogfoodUiSmokeContract {
        runtime_fixture_id: fixture.id,
        native_observation: fixture.expected.clone(),
        validation_failures: fixture.expected.validation.failures,
        workflow_steps: vec![
            "open shared dogfood fixture".to_string(),
            "inspect validation status".to_string(),
            "run supported transform".to_string(),
            "inspect transformed output".to_string(),
            "capture browser evidence artifact".to_string(),
            "reload persisted state".to_string(),
        ],
        expectations,
        unsupported_browser_differences: vec![
            "browser smoke does not claim host-filesystem export parity".to_string(),
        ],
    }
}

/// Shared negative browser dogfood contract for deterministic fail-closed UI tests.
#[must_use]
pub fn dogfood_ui_negative_fail_closed_contract() -> DogfoodUiNegativeContract {
    DogfoodUiNegativeContract {
        cases: vec![
            DogfoodUiNegativeCase {
                id: "unsupported-import".to_string(),
                action: "import unsupported host-filesystem export fixture".to_string(),
                visible_error:
                    "unsupported import: host-filesystem export is not available in browser dogfood"
                        .to_string(),
                preserves_pipeline: true,
                redacted_receipt_marker: "receipt.redacted.unsupported-import".to_string(),
                unsupported_claim: "host-filesystem export".to_string(),
            },
            DogfoodUiNegativeCase {
                id: "malformed-pipeline".to_string(),
                action: "open malformed pipeline JSON".to_string(),
                visible_error: "malformed pipeline: import rejected before mutation".to_string(),
                preserves_pipeline: true,
                redacted_receipt_marker: "receipt.redacted.malformed-pipeline".to_string(),
                unsupported_claim: "malformed pipeline import".to_string(),
            },
            DogfoodUiNegativeCase {
                id: "invalid-transform".to_string(),
                action: "apply invalid transform configuration".to_string(),
                visible_error: "invalid transform: configuration rejected".to_string(),
                preserves_pipeline: true,
                redacted_receipt_marker: "receipt.redacted.invalid-transform".to_string(),
                unsupported_claim: "invalid transform execution".to_string(),
            },
            DogfoodUiNegativeCase {
                id: "validation-prerequisite".to_string(),
                action: "run without validation prerequisites".to_string(),
                visible_error: "validation prerequisite failed: run blocked".to_string(),
                preserves_pipeline: true,
                redacted_receipt_marker: "receipt.redacted.validation-prerequisite".to_string(),
                unsupported_claim: "prerequisite-free execution".to_string(),
            },
            DogfoodUiNegativeCase {
                id: "empty-run".to_string(),
                action: "run an empty pipeline".to_string(),
                visible_error: "empty pipeline: run blocked before execution".to_string(),
                preserves_pipeline: true,
                redacted_receipt_marker: "receipt.redacted.empty-run".to_string(),
                unsupported_claim: "empty pipeline execution".to_string(),
            },
            DogfoodUiNegativeCase {
                id: "receipt-redaction".to_string(),
                action: "copy failed-action receipt containing secret-like input".to_string(),
                visible_error: "failure receipt redacted".to_string(),
                preserves_pipeline: true,
                redacted_receipt_marker: "receipt.redacted.secret-marker".to_string(),
                unsupported_claim: "unredacted failure receipts".to_string(),
            },
        ],
        redacted_secret_markers: vec![
            "sk-liv...cret".to_string(),
            "token=dogfood-secret".to_string(),
            "password=dogfood-secret".to_string(),
        ],
    }
}
