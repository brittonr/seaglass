use crate::driver::BrowserDriver;






/// Standard timeout for UI element waits.
///
/// 10 seconds accommodates slower SearchableSelect dropdown renders
/// (e.g. "ValueMap" in a long transformation list) in the browser.
const UI_WAIT: std::time::Duration = crate::wait_profiles::UI_READY;
const FAST_SEARCHABLE_OPTION_WAIT: std::time::Duration = crate::wait_profiles::FAST_SEARCHABLE_OPTION;
const SAMPLE_ROW_COUNT_TEXT: &str = "50 rows";
const DEFAULT_ACTIVE_TRANSFORM_COUNT: u32 = 1;
const DISABLED_ATTRIBUTE: &str = "disabled";
const DISABLED_CONTROL_ERROR: &str = "control is disabled";
const FAST_SEARCHABLE_TYPED_RESULT: &str = "typed";
const FAST_SEARCHABLE_SELECTED_RESULT: &str = "true";
const COLUMN_CONVERSION_MENU_MISMATCH: &str = "column conversion menu did not match plan";
const COLUMN_NAME_SPACE: char = ' ';
const TEST_ID_WORD_SEPARATOR: &str = "-";

/// Timeout for command palette open/close transitions.
///
/// Use the standard UI wait budget because broad browser interaction sweeps can
/// schedule palette rendering more slowly than focused single-test reruns.
const COMMAND_PALETTE_WAIT: std::time::Duration = UI_WAIT;

/// Minimum node count needed to create a flow connection.
const FLOW_CONNECTION_NODE_COUNT: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShortcutModifiers {
    pub is_ctrl_pressed: bool,
    pub is_shift_pressed: bool,
    pub is_alt_pressed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SearchableSelectTarget<'a> {
    pub test_id: &'a str,
    pub value: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuItemTarget<'a> {
    pub menu_test_id: &'a str,
    pub item_test_id: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommandPaletteCommand<'a> {
    pub query: &'a str,
    pub item_test_id: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextFileUpload<'a> {
    pub input_test_id: &'a str,
    pub file_name: &'a str,
    pub mime_type: &'a str,
    pub contents: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlowConnectionTarget {
    pub source_index: usize,
    pub target_index: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyboardShortcut<'a> {
    pub key: &'a str,
    pub code: &'a str,
    pub modifiers: ShortcutModifiers,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct ColumnConversionMenuExpectation {
    pub row_id: String,
    pub preview_text: String,
    pub invalid_sample: Option<String>,
    pub option_test_id: String,
    pub format_test_id: Option<String>,
    pub expected_disabled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColumnConversionMenuPlan {
    pub column_name: String,
    pub column_suffix: String,
    pub trigger_test_id: String,
    pub menu_test_id: String,
    pub expectations: Vec<ColumnConversionMenuExpectation>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ColumnConversionPlanError {
    EmptyRows,
    EmptyColumnName,
    MixedColumns { expected: String, found: String },
    EmptyRowId { column_name: String },
    EmptyPreviewText { row_id: String },
    EmptyOptionTestId { row_id: String },
    EmptyFormatTestId { row_id: String },
}

impl std::fmt::Display for ColumnConversionPlanError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyRows => write!(formatter, "column conversion plan needs at least one row"),
            Self::EmptyColumnName => {
                write!(formatter, "column conversion row has empty column name")
            }
            Self::MixedColumns { expected, found } => write!(
                formatter,
                "column conversion rows mix columns: expected {expected}, found {found}"
            ),
            Self::EmptyRowId { column_name } => write!(
                formatter,
                "column conversion row for {column_name} has empty id"
            ),
            Self::EmptyPreviewText { row_id } => write!(
                formatter,
                "column conversion row {row_id} has empty preview text"
            ),
            Self::EmptyOptionTestId { row_id } => write!(
                formatter,
                "column conversion row {row_id} has empty option test id"
            ),
            Self::EmptyFormatTestId { row_id } => write!(
                formatter,
                "column conversion row {row_id} has empty format test id"
            ),
        }
    }
}

impl std::error::Error for ColumnConversionPlanError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CoordinateField<'a> {
    key: &'a str,
    context: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CoordinateParseTarget<'a> {
    coords: &'a str,
    context: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct NestedCoordinateParseTarget<'a> {
    parsed: &'a serde_json::Value,
    field: &'static str,
    context: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SearchableSelectJson<'a> {
    id_json: &'a str,
    value_json: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SearchableInputTarget<'a> {
    id_json: &'a str,
    test_id: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SearchableValueTarget<'a> {
    id_json: &'a str,
    value: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SearchableOptionWait<'a> {
    json: SearchableSelectJson<'a>,
    select: SearchableSelectTarget<'a>,
    timeout: std::time::Duration,
}

/// Create a fresh `WebTestHarness<OmpDriver>` with its own tab, ready for interaction.
///
/// Performs:
/// 1. Load test config (compiled defaults + optional user overrides)
/// 2. Create OmpDriver and health-check the OMP Eval bridge
/// 3. Open a new tab navigated to the app URL
/// 4. Wait for WASM to become ready (polls for `ready_selector`)
///
/// Returns `HarnessError` if setup fails — E2E tests are `#[ignore]` so
/// callers can still bubble infrastructure failures explicitly.
pub async fn setup_harness() -> Result<crate::harness::WebTestHarness<crate::drivers::omp::OmpDriver>, crate::harness::HarnessError> {
    let config = crate::config::load_test_config_auto().map_err(|error| {
        crate::harness::HarnessError::Driver(crate::driver::DriverError::Other(format!(
            "failed to load test config: {error}"
        )))
    })?;
    let driver = crate::drivers::omp::OmpDriver::new(&config.driver_url).map_err(crate::harness::HarnessError::Driver)?;
    driver.health_check().await?;

    let harness = crate::harness::WebTestHarness::new(driver, config).await?;
    harness.wait_for_ready().await?;
    Ok(harness)
}

// ── Seaglass-specific interaction helpers ─────────────────────────

fn column_conversion_plan_error(error: ColumnConversionPlanError) -> crate::harness::HarnessError {
    crate::harness::HarnessError::Driver(crate::driver::DriverError::Other(error.to_string()))
}

fn driver_other(message: impl Into<String>) -> crate::harness::HarnessError {
    crate::harness::HarnessError::Driver(crate::driver::DriverError::Other(message.into()))
}

fn column_suffix(column_name: &str) -> String {
    column_name
        .to_lowercase()
        .replace(COLUMN_NAME_SPACE, TEST_ID_WORD_SEPARATOR)
}
