const NODE_FIXTURE_POSITIVE_CASE_COUNT: usize = 4;
const NODE_FIXTURE_POSITIVE_EXAMPLE_JSON: &str =
    include_str!("../../../../fixtures/node/positive-uppercase.json");
const NODE_FIXTURE_NEGATIVE_EXAMPLE_JSON: &str =
    include_str!("../../../../fixtures/node/negative-required-value.json");
const NODE_FIXTURE_SERIALIZED_MISSING_EXPECTATION: &str = r#"
{
  "id": "node-missing-expectation",
  "version": 1,
  "node": {
    "id": "node-missing-expectation",
    "label": "Missing expectation",
    "operation": { "UppercaseColumn": { "column": "name" } }
  },
  "primary_input": {
    "columns": ["name"],
    "rows": [[{ "Text": "alice" }]]
  },
  "secondary_input": null,
  "options": {
    "timestamp": "2026-07-02T00:00:00Z",
    "forbid_shell_effects": true,
    "timeout_millis": 1
  }
}
"#;

#[test]
fn node_fixture_contract_positive_covers_transform_validation_join_and_export() {
    let fixtures = vec![
        uppercase_node_fixture(),
        validation_node_fixture(),
        join_node_fixture(),
        export_preview_node_fixture(),
    ];

    assert_eq!(fixtures.len(), NODE_FIXTURE_POSITIVE_CASE_COUNT);
    for fixture in fixtures {
        validate_node_fixture_contract(&fixture).expect("positive fixture contract should pass");
        let report = assert_node_fixture(&fixture).expect("positive fixture should pass");
        assert_eq!(report.fixture_id, fixture.id);
        assert_eq!(report.error_label, None);
    }
}

#[test]
fn node_fixture_checked_in_examples_decode_and_run() {
    let positive = decode_node_fixture_json(NODE_FIXTURE_POSITIVE_EXAMPLE_JSON)
        .expect("positive example should decode");
    let negative = decode_node_fixture_json(NODE_FIXTURE_NEGATIVE_EXAMPLE_JSON)
        .expect("negative example should decode");

    assert_node_fixture(&positive).expect("positive example should pass");
    let report = assert_node_fixture(&negative).expect("negative example should match failure");

    assert_eq!(
        report.error_label.as_deref(),
        Some(NODE_FIXTURE_ERROR_REQUIRED_VALUE_MISSING)
    );
}

#[test]
fn node_fixture_negative_contract_rejects_missing_node_id() {
    let mut fixture = uppercase_node_fixture();
    fixture.node.id = String::new();
    fixture.expectation = NodeFixtureExpectation::Negative {
        error_label: NODE_FIXTURE_ERROR_MISSING_NODE_ID.to_string(),
        diagnostics: Vec::new(),
    };

    let report =
        assert_node_fixture(&fixture).expect("missing node id should satisfy negative fixture");

    assert_eq!(
        report.error_label.as_deref(),
        Some(NODE_FIXTURE_ERROR_MISSING_NODE_ID)
    );
}

#[test]
fn node_fixture_negative_contract_rejects_malformed_table() {
    let mut fixture = uppercase_node_fixture();
    fixture.primary_input.rows.push(Vec::new());
    fixture.expectation = NodeFixtureExpectation::Negative {
        error_label: NODE_FIXTURE_ERROR_MALFORMED_TABLE.to_string(),
        diagnostics: Vec::new(),
    };

    let report =
        assert_node_fixture(&fixture).expect("ragged table should satisfy negative fixture");

    assert_eq!(
        report.error_label.as_deref(),
        Some(NODE_FIXTURE_ERROR_MALFORMED_TABLE)
    );
}

#[test]
fn node_fixture_negative_contract_rejects_invalid_params() {
    let mut fixture = uppercase_node_fixture();
    fixture.node.operation = NodeFixtureOperation::UppercaseColumn {
        column: String::new(),
    };
    fixture.expectation = NodeFixtureExpectation::Negative {
        error_label: NODE_FIXTURE_ERROR_INVALID_PARAMS.to_string(),
        diagnostics: Vec::new(),
    };

    let report =
        assert_node_fixture(&fixture).expect("empty column should satisfy negative fixture");

    assert_eq!(
        report.error_label.as_deref(),
        Some(NODE_FIXTURE_ERROR_INVALID_PARAMS)
    );
}

#[test]
fn node_fixture_negative_contract_rejects_missing_expected_outcome() {
    let error = decode_node_fixture_json(NODE_FIXTURE_SERIALIZED_MISSING_EXPECTATION)
        .expect_err("missing expectation should fail to decode");

    assert_eq!(error.label(), NODE_FIXTURE_ERROR_MALFORMED_FIXTURE);
}

#[test]
fn node_fixture_negative_contract_rejects_unsupported_fixture_version() {
    let mut fixture = uppercase_node_fixture();
    fixture.version = NODE_FIXTURE_SUPPORTED_VERSION.saturating_add(1);
    fixture.expectation = NodeFixtureExpectation::Negative {
        error_label: NODE_FIXTURE_ERROR_UNSUPPORTED_VERSION.to_string(),
        diagnostics: Vec::new(),
    };

    let report =
        assert_node_fixture(&fixture).expect("unsupported version should satisfy negative fixture");

    assert_eq!(
        report.error_label.as_deref(),
        Some(NODE_FIXTURE_ERROR_UNSUPPORTED_VERSION)
    );
}

#[test]
fn node_fixture_negative_runner_matches_expected_required_value_failure() {
    let mut fixture = validation_node_fixture();
    fixture
        .primary_input
        .rows
        .push(vec![FixtureValue::Integer(3), FixtureValue::Null]);
    fixture.expectation = NodeFixtureExpectation::Negative {
        error_label: NODE_FIXTURE_ERROR_REQUIRED_VALUE_MISSING.to_string(),
        diagnostics: vec![NodeFixtureDiagnostic {
            code: NODE_FIXTURE_ERROR_REQUIRED_VALUE_MISSING.to_string(),
            severity: NodeFixtureDiagnosticSeverity::Error,
            message: "column `status` contains a missing required value".to_string(),
        }],
    };

    let report = assert_node_fixture(&fixture).expect("required value failure should match");

    assert_eq!(
        report.error_label.as_deref(),
        Some(NODE_FIXTURE_ERROR_REQUIRED_VALUE_MISSING)
    );
    assert_eq!(report.diagnostics.len(), 1);
}

#[test]
fn node_fixture_negative_runner_rejects_unexpected_success() {
    let mut fixture = uppercase_node_fixture();
    fixture.expectation = NodeFixtureExpectation::Negative {
        error_label: NODE_FIXTURE_ERROR_INVALID_CELL_TYPE.to_string(),
        diagnostics: Vec::new(),
    };

    let error = assert_node_fixture(&fixture).expect_err("negative fixture should fail on success");

    assert_eq!(error.label(), NODE_FIXTURE_ERROR_UNEXPECTED_SUCCESS);
}

#[test]
fn node_fixture_negative_runner_rejects_duplicate_join_keys() {
    let mut fixture = join_node_fixture();
    let Some(secondary) = fixture.secondary_input.as_mut() else {
        panic!("join fixture must have a secondary input");
    };
    secondary
        .rows
        .push(vec![FixtureValue::Integer(1), FixtureValue::Integer(99)]);
    fixture.expectation = NodeFixtureExpectation::Negative {
        error_label: NODE_FIXTURE_ERROR_JOIN_KEY_DUPLICATE.to_string(),
        diagnostics: vec![NodeFixtureDiagnostic {
            code: NODE_FIXTURE_ERROR_JOIN_KEY_DUPLICATE.to_string(),
            severity: NodeFixtureDiagnosticSeverity::Error,
            message: "right side has duplicate key int:1".to_string(),
        }],
    };

    let report = assert_node_fixture(&fixture).expect("duplicate join key should match");

    assert_eq!(
        report.error_label.as_deref(),
        Some(NODE_FIXTURE_ERROR_JOIN_KEY_DUPLICATE)
    );
    assert_eq!(report.diagnostics.len(), 1);
}

#[test]
fn node_fixture_negative_contract_forbids_shell_effects() {
    let mut fixture = export_preview_node_fixture();
    fixture.options.forbid_shell_effects = false;
    fixture.expectation = NodeFixtureExpectation::Negative {
        error_label: NODE_FIXTURE_ERROR_SHELL_EFFECT.to_string(),
        diagnostics: Vec::new(),
    };

    let report =
        assert_node_fixture(&fixture).expect("shell effect flag should satisfy negative fixture");

    assert_eq!(
        report.error_label.as_deref(),
        Some(NODE_FIXTURE_ERROR_SHELL_EFFECT)
    );
}
