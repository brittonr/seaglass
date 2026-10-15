/// Stable identifier used by downstream tests to assert that the helper crate is wired.
pub const RUNTIME_FIXTURE_CRATE_ID: &str = "seaglass-runtime-fixtures";

const BASIC_FIXTURE_ID: &str = "basic-uppercase";
const BASIC_INPUT_COLUMN: &str = "name";
const BASIC_OUTPUT_COLUMN: &str = "name";
const BASIC_VALUE_A: &str = "ALICE";
const BASIC_VALUE_B: &str = "BOB";
const VALIDATION_SUMMARY_EMPTY_COUNT: usize = 0;

/// Runtime value shape shared across pipeline, runtime facade, and CLI assertions.
#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
pub enum FixtureValue {
    /// Null cell value.
    Null,
    /// Boolean cell value.
    Boolean(bool),
    /// Integer cell value.
    Integer(i64),
    /// Floating point cell value stored as bits for deterministic equality.
    FloatBits(u64),
    /// UTF-8 text cell value.
    Text(String),
}

/// Stable table representation for expected and actual observations.
#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
pub struct FixtureTable {
    /// Column names in display/order-sensitive order.
    pub columns: Vec<String>,
    /// Row-major values. Each row length must match `columns.len()`.
    pub rows: Vec<Vec<FixtureValue>>,
}

/// Normalized validation summary independent of concrete validation types.
#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
pub struct ValidationSummaryExpectation {
    /// Expected warning count.
    pub warnings: usize,
    /// Expected failure count.
    pub failures: usize,
}

/// Expected plan outcome for policy/downgrade assertions.
#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
pub struct PlanOutcomeExpectation {
    /// Whether the selected execution policy should be accepted.
    pub supported: bool,
    /// Optional stable downgrade reason.
    pub downgrade_reason: Option<String>,
}

/// Expected cache behavior for cache-aware fixture rows.
#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
pub struct CacheExpectation {
    /// Cache should report a lookup.
    pub lookup_performed: bool,
    /// Cache should report a hit.
    pub hit: bool,
    /// Cache should write an entry.
    pub write_performed: bool,
}

/// Expected memory budget behavior for fixture rows.
#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
pub struct BudgetExpectation {
    /// Execution should stay within budget.
    pub within_budget: bool,
    /// Optional stable failure label.
    pub failure_label: Option<String>,
}

/// Complete expected normalized observation for one fixture row.
#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
pub struct RuntimeObservation {
    /// Output table, when execution produces data.
    pub output: Option<FixtureTable>,
    /// Named retained outputs such as matched/unmatched split branches.
    pub retained_outputs: std::collections::BTreeMap<String, FixtureTable>,
    /// Validation summary expected from the row.
    pub validation: ValidationSummaryExpectation,
    /// Plan policy/downgrade expectation.
    pub plan: PlanOutcomeExpectation,
    /// Cache expectation.
    pub cache: CacheExpectation,
    /// Budget expectation.
    pub budget: BudgetExpectation,
    /// Stable structured error label, if this is a failure fixture.
    pub error_label: Option<String>,
}

/// Fixture descriptor consumed by entrypoint-specific test shells.
#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
pub struct RuntimeFixture {
    /// Stable matrix/fixture id.
    pub id: String,
    /// Human-readable scenario title.
    pub title: String,
    /// Input table for in-memory adapters.
    pub input: FixtureTable,
    /// Expected normalized observation.
    pub expected: RuntimeObservation,
}

/// Deterministic assertion error emitted by pure fixture helpers.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FixtureAssertionError {
    message: String,
}

impl FixtureAssertionError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }

    /// Stable error message for evidence and test failures.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl std::fmt::Display for FixtureAssertionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for FixtureAssertionError {}

/// Pure wiring check for dev-dependency smoke tests.
#[must_use]
pub fn runtime_fixture_crate_id() -> &'static str {
    RUNTIME_FIXTURE_CRATE_ID
}

/// Build a small positive fixture used across runtime entrypoint smoke tests.
#[must_use]
pub fn basic_uppercase_fixture() -> RuntimeFixture {
    RuntimeFixture {
        id: BASIC_FIXTURE_ID.to_string(),
        title: "Uppercase transform fixture".to_string(),
        input: FixtureTable {
            columns: vec![BASIC_INPUT_COLUMN.to_string()],
            rows: vec![
                vec![FixtureValue::Text("alice".to_string())],
                vec![FixtureValue::Text("bob".to_string())],
            ],
        },
        expected: RuntimeObservation {
            output: Some(FixtureTable {
                columns: vec![BASIC_OUTPUT_COLUMN.to_string()],
                rows: vec![
                    vec![FixtureValue::Text(BASIC_VALUE_A.to_string())],
                    vec![FixtureValue::Text(BASIC_VALUE_B.to_string())],
                ],
            }),
            retained_outputs: std::collections::BTreeMap::new(),
            validation: empty_validation_summary(),
            plan: PlanOutcomeExpectation {
                supported: true,
                downgrade_reason: None,
            },
            cache: CacheExpectation {
                lookup_performed: false,
                hit: false,
                write_performed: false,
            },
            budget: BudgetExpectation {
                within_budget: true,
                failure_label: None,
            },
            error_label: None,
        },
    }
}

/// Expected empty validation summary.
#[must_use]
pub fn empty_validation_summary() -> ValidationSummaryExpectation {
    ValidationSummaryExpectation {
        warnings: VALIDATION_SUMMARY_EMPTY_COUNT,
        failures: VALIDATION_SUMMARY_EMPTY_COUNT,
    }
}
