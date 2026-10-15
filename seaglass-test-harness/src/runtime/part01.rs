/// First generated failure screenshot ID.
const FIRST_FAILURE_CAPTURE_ID: u64 = 1;

/// Browser app-state snapshot schema supported by this harness.
const APP_STATE_SCHEMA_VERSION: u32 = 1;

/// Browser app-readiness snapshot schema supported by this harness.
const APP_READINESS_SCHEMA_VERSION: u32 = 1;

/// Browser app-readiness generation supported by this harness.
const APP_READINESS_GENERATION: u64 = 1;

/// Maximum retry attempts for flaky tests.
pub(crate) const MAX_RETRY_COUNT: u32 = 3;

/// Maximum number of retry evidence records kept for one bounded run.
pub(crate) const MAX_RETRY_ATTEMPT_COUNT: usize = 4;

/// Compatibility name for callers that use the legacy unnamed retry helper.
const DEFAULT_RETRY_TEST_NAME: &str = "unnamed_retry_test";

/// File suffix for pixel-diff PNG artifacts.
const VISUAL_DIFF_SUFFIX: &str = "_diff.png";

/// File suffix for visual-diff Markdown reports.
const VISUAL_REPORT_SUFFIX: &str = "_report.md";

/// Fallback rationale for legacy whole-page captures not yet in the inventory.
const DEFAULT_WHOLE_PAGE_RATIONALE: &str =
    "legacy whole-page compatibility capture; prefer assert_visual_region for new focused coverage";

/// Namespaced key used only for browser preflight storage capability probing.
const PREFLIGHT_STORAGE_PROBE_KEY: &str = "__seaglass_preflight_storage_probe__";

/// Namespaced value used only for browser preflight storage capability probing.
const PREFLIGHT_STORAGE_PROBE_VALUE: &str = "ok";

/// Visible data-table test id used as a readiness backstop.
const DATA_TABLE_TEST_ID: &str = "data-table";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct VisualSourceTest {
    baseline_name: &'static str,
    source_test: &'static str,
}

const VISUAL_SOURCE_TESTS: &[VisualSourceTest] = &[
    VisualSourceTest {
        baseline_name: "pipeline_editor",
        source_test: "visual_pipeline_editor",
    },
    VisualSourceTest {
        baseline_name: "flow_view",
        source_test: "visual_flow_view",
    },
    VisualSourceTest {
        baseline_name: "visual_empty_pipeline",
        source_test: "visual_empty_pipeline",
    },
    VisualSourceTest {
        baseline_name: "visual_connected_pipeline",
        source_test: "visual_connected_pipeline",
    },
    VisualSourceTest {
        baseline_name: "visual_sql_editor_open",
        source_test: "visual_sql_editor_open",
    },
    VisualSourceTest {
        baseline_name: "columns_tab",
        source_test: "visual_columns_tab",
    },
    VisualSourceTest {
        baseline_name: "validation_panel",
        source_test: "visual_validation_panel",
    },
    VisualSourceTest {
        baseline_name: "region_data_table",
        source_test: "visual_data_table_region",
    },
    VisualSourceTest {
        baseline_name: "region_status_bar",
        source_test: "visual_status_bar_region",
    },
    VisualSourceTest {
        baseline_name: "region_transformation_controls",
        source_test: "visual_transformation_controls_region",
    },
    VisualSourceTest {
        baseline_name: "post_apply",
        source_test: "visual_post_apply",
    },
];

/// Monotonic failure screenshot IDs.
static NEXT_FAILURE_CAPTURE_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(FIRST_FAILURE_CAPTURE_ID);

/// Errors from harness operations.
#[derive(Debug, thiserror::Error)]
pub enum HarnessError {
    /// A driver operation failed.
    #[error("Driver error: {0}")]
    Driver(#[from] crate::driver::DriverError),

    /// WASM app did not become ready within the configured timeout.
    #[error("App not ready after {0:?}")]
    Timeout(std::time::Duration),

    /// A CSS selector + text combination matched no visible element.
    #[error("Element not found: selector={selector}, text={text}")]
    ElementNotFound { selector: String, text: String },

    /// Page text contains a panic indicator.
    #[error("Panic detected: {0}")]
    PanicDetected(String),

    /// App-idle test hook is unavailable or malformed.
    #[error("App idle hook unavailable: {reason}")]
    AppIdleUnavailable { reason: String },

    /// App-idle wait timed out with pending work still reported.
    #[error(
        "App not idle after {timeout:?}: pending_total={pending_total}, pending_labels={pending_labels:?}"
    )]
    AppIdleTimeout {
        timeout: std::time::Duration,
        pending_total: u64,
        pending_labels: Vec<String>,
    },

    /// App state reset hook is unavailable or malformed.
    #[error("App state reset hook unavailable: {reason}")]
    AppStateResetUnavailable { reason: String },

    /// Read-only app state hook is unavailable or malformed.
    #[error("App state hook unavailable: {reason}")]
    AppStateUnavailable { reason: String },

    /// Read-only app state hook returned an unsupported schema version.
    #[error("App state hook schema unsupported: version={version}")]
    AppStateUnsupportedVersion { version: u32 },

    /// App-state wait timed out before a structured condition became true.
    #[error(
        "App state wait timed out after {timeout:?}: condition={condition}, node_count={node_count:?}, selected_node_id={selected_node_id:?}, pending_labels={pending_labels:?}"
    )]
    AppStateTimeout {
        timeout: std::time::Duration,
        condition: String,
        node_count: Option<u64>,
        selected_node_id: Option<String>,
        pending_labels: Vec<String>,
    },

    /// Read-only app readiness hook is unavailable or malformed.
    #[error("App readiness hook unavailable: {reason}")]
    AppReadinessUnavailable { reason: String },

    /// Read-only app readiness hook returned an unsupported schema version.
    #[error("App readiness hook schema unsupported: version={version}")]
    AppReadinessUnsupportedVersion { version: u32 },

    /// Read-only app readiness hook returned a stale generation.
    #[error("App readiness hook generation stale: generation={generation}")]
    AppReadinessStaleGeneration { generation: u64 },

    /// App readiness reported an application error for the requested milestone.
    #[error("App readiness error: milestone={milestone}, detail={detail}, errors={errors:?}")]
    AppReadinessError {
        milestone: String,
        detail: String,
        errors: Vec<String>,
    },

    /// App-readiness wait timed out before the requested milestone became ready.
    #[error(
        "App readiness wait timed out after {timeout:?}: milestone={milestone}, last_state={last_state:?}, errors={errors:?}"
    )]
    AppReadinessTimeout {
        timeout: std::time::Duration,
        milestone: String,
        last_state: Option<String>,
        errors: Vec<String>,
    },

    /// App state reset hook returned a failure response.
    #[error("App state reset failed: {reason}")]
    AppStateResetFailed { reason: String },

    /// Text assertion failed.
    #[error("Text not found: expected {expected:?} in page")]
    TextNotFound { expected: String },

    /// WASM boot time exceeded the configured ceiling.
    #[error("Boot time {actual:?} exceeds ceiling {ceiling:?}")]
    BootTimeCeiling { actual: std::time::Duration, ceiling: std::time::Duration },

    /// Visual regression exceeded the pixel threshold.
    #[error("Visual mismatch for '{name}': {diff_pixels} pixels differ (threshold: {threshold})")]
    VisualMismatch {
        name: String,
        diff_pixels: u32,
        threshold: u32,
    },

    /// Visual report metadata was incomplete or unsafe.
    #[error("Visual metadata invalid for '{name}': {diagnostics}")]
    VisualMetadata { name: String, diagnostics: String },

    /// Baseline image is missing.
    #[error("Baseline not found: {0}")]
    BaselineNotFound(std::path::PathBuf),

    /// Image processing error.
    #[error("Assertion error: {0}")]
    Assertion(#[from] crate::assertions::AssertionError),

    /// File I/O error.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

/// Bounding rectangle of a DOM element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElementRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Bounded viewport facts used by the browser preflight doctor.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct ViewportSnapshot {
    pub width: u32,
    pub height: u32,
    #[serde(rename = "deviceScaleFactor")]
    pub device_scale_factor: String,
}

impl ElementRect {
    /// Center point of the rectangle.
    pub fn center(&self) -> (u32, u32) {
        let cx = (self.x + self.width as i32 / 2).max(0) as u32;
        let cy = (self.y + self.height as i32 / 2).max(0) as u32;
        (cx, cy)
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "the pinned compiler rejects const evaluation because this helper implements a trait or calls non-const library operations"))]
fn duration_millis_u64(duration: std::time::Duration) -> u64 {
    match u64::try_from(duration.as_millis()) {
        Ok(milliseconds) => milliseconds,
        Err(_) => u64::MAX,
    }
}

fn next_failure_capture_id() -> u64 {
    NEXT_FAILURE_CAPTURE_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}
