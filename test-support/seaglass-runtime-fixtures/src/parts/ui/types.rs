#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
pub struct DogfoodUiExpectation {
    /// Stable test step or DOM assertion name.
    pub name: String,
    /// UI text that must be visible for this expectation.
    pub visible_text: String,
}

/// Browser dogfood smoke contract shared by native/headless and UI tests.
#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
pub struct DogfoodUiSmokeContract {
    /// Runtime fixture id the UI dogfood smoke is bound to.
    pub runtime_fixture_id: String,
    /// Stable workflow steps that browser/e2e tests must exercise.
    pub workflow_steps: Vec<String>,
    /// Expected native/headless observation for the bound runtime fixture.
    pub native_observation: RuntimeObservation,
    /// Expected validation failures visible in the UI.
    pub validation_failures: usize,
    /// UI-visible expectations derived from the runtime fixture.
    pub expectations: Vec<DogfoodUiExpectation>,
    /// Unsupported browser differences that are intentionally out of parity scope.
    pub unsupported_browser_differences: Vec<String>,
}

/// One browser-visible fail-closed case for unsupported or invalid UI actions.
#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
pub struct DogfoodUiNegativeCase {
    /// Stable negative scenario id.
    pub id: String,
    /// User-visible action being rejected.
    pub action: String,
    /// Deterministic UI status/error text expected from the rejection.
    pub visible_error: String,
    /// Whether the failed action must preserve the current pipeline state.
    pub preserves_pipeline: bool,
    /// Stable receipt/status marker expected after redaction.
    pub redacted_receipt_marker: String,
    /// Unsupported support claim or unsafe input class kept out of UI support.
    pub unsupported_claim: String,
}

/// Shared contract for negative UI dogfood fail-closed coverage.
#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
pub struct DogfoodUiNegativeContract {
    /// Negative cases that browser/UI tests must assert.
    pub cases: Vec<DogfoodUiNegativeCase>,
    /// Secret-like markers that must never appear in copied/exported receipts.
    pub redacted_secret_markers: Vec<String>,
}

/// One deterministic keyboard/accessibility rail row for browser dogfood coverage.
#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
pub struct DogfoodUiAccessibilityRow {
    /// Stable accessibility/keyboard scenario id.
    pub id: String,
    /// UI surface the keyboard action targets.
    pub surface: String,
    /// Keyboard path that must be covered by the rail.
    pub keyboard_path: String,
    /// Stable selector or role/label marker expected for the target surface.
    pub selector_or_label: String,
    /// Expected focus or recovery behavior after the keyboard path runs.
    pub expected_focus_behavior: String,
    /// Whether Escape or equivalent recovery must be available.
    pub escape_recovers: bool,
}

/// Shared contract for bounded UI accessibility/keyboard dogfood coverage.
#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
pub struct DogfoodUiAccessibilityContract {
    /// Keyboard/accessibility rows that browser/UI tests must assert.
    pub rows: Vec<DogfoodUiAccessibilityRow>,
    /// Surfaces intentionally outside this bounded accessibility rail.
    pub unsupported_surfaces: Vec<String>,
}

/// One deterministic persistence/migration rail row for browser dogfood coverage.
#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
pub struct DogfoodUiPersistenceRow {
    /// Stable persistence/migration scenario id.
    pub id: String,
    /// Saved payload shape exercised by this row.
    pub payload: String,
    /// UI-visible state that must be restored or preserved.
    pub restored_state: Vec<String>,
    /// Expected result for stale/malformed payloads or current payload reloads.
    pub expected_result: String,
    /// Whether the row must preserve the current pipeline on failure.
    pub preserves_pipeline: bool,
}

/// Shared contract for bounded UI persistence/migration dogfood coverage.
#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
pub struct DogfoodUiPersistenceContract {
    /// Persistence/migration rows that browser/UI tests must assert.
    pub rows: Vec<DogfoodUiPersistenceRow>,
    /// Surfaces intentionally outside this bounded persistence rail.
    pub unsupported_surfaces: Vec<String>,
}

/// One deterministic column-type conversion dropdown row for browser dogfood coverage.
#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
pub struct DogfoodUiColumnConversionRow {
    /// Stable conversion scenario id.
    pub id: String,
    /// Data column selected in the table header.
    pub column_name: String,
    /// Starting UI type badge expected for the column.
    pub current_type: String,
    /// Target type shown by the conversion dropdown.
    pub target_type: String,
    /// Stable preview text fragment expected before conversion.
    pub preview_text: String,
    /// Invalid sample value that must be visible before the action is disabled.
    pub invalid_sample: Option<String>,
    /// Whether the conversion button should be enabled for the visible sample.
    pub can_apply: bool,
    /// Stable selector used by the browser harness.
    pub selector_or_test_id: String,
    /// Optional stable parse-format input selector used by date/datetime conversions.
    pub format_test_id: Option<String>,
}

/// Shared contract for bounded column-type conversion dropdown coverage.
#[derive(Clone, Debug, serde::Deserialize, Eq, PartialEq, serde::Serialize)]
pub struct DogfoodUiColumnConversionContract {
    /// Rows that browser/UI tests must assert in the conversion dropdown.
    pub rows: Vec<DogfoodUiColumnConversionRow>,
    /// Surfaces intentionally outside this bounded dropdown rail.
    pub unsupported_surfaces: Vec<String>,
}
