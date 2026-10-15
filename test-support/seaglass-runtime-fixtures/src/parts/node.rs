/// Supported per-node fixture contract version.
pub const NODE_FIXTURE_SUPPORTED_VERSION: u16 = 1;

/// Contract error label for unsupported fixture versions.
pub const NODE_FIXTURE_ERROR_UNSUPPORTED_VERSION: &str = "unsupported-version";
/// Contract error label for malformed fixture documents.
pub const NODE_FIXTURE_ERROR_MALFORMED_FIXTURE: &str = "malformed-fixture";
/// Contract error label for malformed or ragged tables.
pub const NODE_FIXTURE_ERROR_MALFORMED_TABLE: &str = "malformed-table";
/// Contract error label for missing node identifiers.
pub const NODE_FIXTURE_ERROR_MISSING_NODE_ID: &str = "missing-node-id";
/// Contract error label for missing columns.
pub const NODE_FIXTURE_ERROR_MISSING_COLUMN: &str = "missing-column";
/// Contract error label for invalid node operation parameters.
pub const NODE_FIXTURE_ERROR_INVALID_PARAMS: &str = "invalid-params";
/// Contract error label for forbidden shell/global side effects.
pub const NODE_FIXTURE_ERROR_SHELL_EFFECT: &str = "shell-effect-forbidden";
/// Runtime error label for unexpected success in a negative fixture.
pub const NODE_FIXTURE_ERROR_UNEXPECTED_SUCCESS: &str = "unexpected-success";
/// Runtime error label for fixture expectation mismatches.
pub const NODE_FIXTURE_ERROR_EXPECTATION_MISMATCH: &str = "expectation-mismatch";
/// Runtime error label for invalid uppercase input values.
pub const NODE_FIXTURE_ERROR_INVALID_CELL_TYPE: &str = "invalid-cell-type";
/// Runtime error label for required-value validation failures.
pub const NODE_FIXTURE_ERROR_REQUIRED_VALUE_MISSING: &str = "required-value-missing";
/// Runtime error label for missing join keys.
pub const NODE_FIXTURE_ERROR_JOIN_KEY_MISSING: &str = "join-key-missing";
/// Runtime error label for duplicate right-side join keys.
pub const NODE_FIXTURE_ERROR_JOIN_KEY_DUPLICATE: &str = "join-key-duplicate";
/// Runtime error label for unsupported node operations.
pub const NODE_FIXTURE_ERROR_UNSUPPORTED_NODE: &str = "unsupported-node";

const NODE_FIXTURE_MIN_TIMEOUT_MILLIS: u64 = 1;
const UPPERCASE_FIXTURE_ID: &str = "node-uppercase-positive";
const VALIDATION_FIXTURE_ID: &str = "node-validation-positive";
const JOIN_FIXTURE_ID: &str = "node-join-positive";
const EXPORT_FIXTURE_ID: &str = "node-export-preview-positive";
const NODE_ID_UPPERCASE: &str = "node-uppercase";
const NODE_ID_VALIDATION: &str = "node-validation";
const NODE_ID_JOIN: &str = "node-join";
const NODE_ID_EXPORT: &str = "node-export";
const COLUMN_NAME: &str = "name";
const COLUMN_STATUS: &str = "status";
const COLUMN_ID: &str = "id";
const COLUMN_SCORE: &str = "score";
const COLUMN_JOINED_SCORE: &str = "joined_score";
const EXPORT_FORMAT_JSON: &str = "json";
const FIXED_NODE_FIXTURE_TIMESTAMP: &str = "2026-07-02T00:00:00Z";
const DIAGNOSTIC_EXPORT_PREVIEW: &str = "export-preview";
const DIAGNOSTIC_REQUIRED_VALUE_MISSING: &str = "required-value-missing";

/// Pure per-node operation contract used by deterministic fixture tests.
#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
pub enum NodeFixtureOperation {
    /// Convert all text values in one column to uppercase.
    UppercaseColumn { column: String },
    /// Require one column to contain no null values.
    RequireNonNull { column: String },
    /// Join the primary table against a secondary table by key and append one column.
    JoinByKey {
        left_key: String,
        right_key: String,
        right_value_column: String,
        output_column: String,
    },
    /// Produce export metadata without writing files or touching browser state.
    ExportPreview { format: String },
    /// Fixture-owned unsupported operation for fail-closed tests.
    Unsupported { reason: String },
}

/// Node specification embedded in a per-node fixture.
#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
pub struct NodeFixtureSpec {
    /// Stable node identifier under test.
    pub id: String,
    /// Human-readable node label.
    pub label: String,
    /// Operation shape to evaluate in the deterministic fixture runner.
    pub operation: NodeFixtureOperation,
}

/// Explicit per-node execution options. The fixture runner does not read clocks or globals.
#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
pub struct NodeFixtureOptions {
    /// Caller-provided timestamp used only as report metadata.
    pub timestamp: String,
    /// Must be true for deterministic node fixtures.
    pub forbid_shell_effects: bool,
    /// Optional deterministic resource bound.
    pub timeout_millis: Option<u64>,
}

/// Stable diagnostic severity for fixture assertions.
#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
pub enum NodeFixtureDiagnosticSeverity {
    /// Informational diagnostic.
    Info,
    /// Warning diagnostic.
    Warning,
    /// Error diagnostic.
    Error,
}

/// Stable diagnostic fact emitted by the node fixture contract or runner.
#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
pub struct NodeFixtureDiagnostic {
    /// Stable diagnostic code.
    pub code: String,
    /// Severity suitable for tests and docs.
    pub severity: NodeFixtureDiagnosticSeverity,
    /// Human-readable deterministic message.
    pub message: String,
}

/// Expected outcome for a per-node fixture.
#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
pub enum NodeFixtureExpectation {
    /// Successful execution must produce the exact output and diagnostics.
    Positive {
        output: FixtureTable,
        diagnostics: Vec<NodeFixtureDiagnostic>,
    },
    /// Validation/execution must fail with the exact stable error label.
    Negative {
        error_label: String,
        diagnostics: Vec<NodeFixtureDiagnostic>,
    },
}

/// Complete per-node fixture descriptor.
#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
pub struct NodeFixture {
    /// Stable fixture identifier.
    pub id: String,
    /// Fixture contract version.
    pub version: u16,
    /// Node under test.
    pub node: NodeFixtureSpec,
    /// Primary input table.
    pub primary_input: FixtureTable,
    /// Optional secondary table for join-like nodes.
    pub secondary_input: Option<FixtureTable>,
    /// Explicit deterministic options.
    pub options: NodeFixtureOptions,
    /// Expected positive or negative outcome.
    pub expectation: NodeFixtureExpectation,
}

/// Normalized per-node fixture report.
#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
pub struct NodeFixtureReport {
    /// Fixture identifier.
    pub fixture_id: String,
    /// Node identifier.
    pub node_id: String,
    /// Caller-owned timestamp copied into the report.
    pub timestamp: String,
    /// Output table when execution succeeds.
    pub output: Option<FixtureTable>,
    /// Stable diagnostics emitted during validation or execution.
    pub diagnostics: Vec<NodeFixtureDiagnostic>,
    /// Stable error label when execution fails.
    pub error_label: Option<String>,
}

/// Structured per-node fixture failure.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NodeFixtureFailure {
    label: String,
    message: String,
}

impl NodeFixtureFailure {
    fn new(label: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            message: message.into(),
        }
    }

    /// Stable failure label for assertions and evidence.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Human-readable failure message.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl std::fmt::Display for NodeFixtureFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.label, self.message)
    }
}

impl std::error::Error for NodeFixtureFailure {}

/// Decode a JSON fixture document into the typed node fixture contract.
pub fn decode_node_fixture_json(source: &str) -> Result<NodeFixture, NodeFixtureFailure> {
    serde_json::from_str::<NodeFixture>(source).map_err(|error| {
        NodeFixtureFailure::new(
            NODE_FIXTURE_ERROR_MALFORMED_FIXTURE,
            format!("node fixture document is malformed: {error}"),
        )
    })
}

/// Validate only the typed fixture contract before running a node.
pub fn validate_node_fixture_contract(fixture: &NodeFixture) -> Result<(), NodeFixtureFailure> {
    validate_fixture_header(fixture)?;
    validate_table_shape("primary input", &fixture.primary_input)?;
    validate_secondary_shape(fixture)?;
    validate_expectation_shape(&fixture.expectation)?;
    validate_operation_contract(fixture)?;
    Ok(())
}

/// Run a fixture and return a normalized report. Use [`assert_node_fixture`] for pass/fail checks.
pub fn run_node_fixture(fixture: &NodeFixture) -> Result<NodeFixtureReport, NodeFixtureFailure> {
    validate_node_fixture_contract(fixture)?;
    let mut report = execute_node_operation(fixture);
    report.fixture_id.clone_from(&fixture.id);
    report.node_id.clone_from(&fixture.node.id);
    report.timestamp.clone_from(&fixture.options.timestamp);
    Ok(report)
}

/// Assert that a fixture's positive or negative expectation is satisfied.
pub fn assert_node_fixture(fixture: &NodeFixture) -> Result<NodeFixtureReport, NodeFixtureFailure> {
    match &fixture.expectation {
        NodeFixtureExpectation::Positive {
            output,
            diagnostics,
        } => assert_positive_node_fixture(fixture, output, diagnostics),
        NodeFixtureExpectation::Negative {
            error_label,
            diagnostics,
        } => assert_negative_node_fixture(fixture, error_label, diagnostics),
    }
}

include!("node/fixtures.rs");
include!("node/validation.rs");
include!("node/execution.rs");
include!("node/assertions.rs");
