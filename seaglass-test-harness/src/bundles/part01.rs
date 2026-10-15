/// Number of bytes in one KiB for artifact size limits.
const BYTES_PER_KIB: usize = 1024;

/// Maximum DOM HTML snapshot size in KiB.
const MAX_DOM_SIZE_KIB: usize = 128;

/// Maximum page text snapshot size in KiB.
const MAX_PAGE_TEXT_SIZE_KIB: usize = 64;

/// Maximum localStorage JSON dump size in KiB.
const MAX_STORAGE_SIZE_KIB: usize = 64;

/// Maximum summary size in KiB.
const MAX_SUMMARY_SIZE_KIB: usize = 16;

/// Maximum size for one enrichment JSON artifact in KiB.
const MAX_ENRICHMENT_SIZE_KIB: usize = 32;

/// Maximum size for DOM HTML snapshot.
const MAX_DOM_SIZE: usize = MAX_DOM_SIZE_KIB.saturating_mul(BYTES_PER_KIB);

/// Maximum size for page text snapshot.
const MAX_PAGE_TEXT_SIZE: usize = MAX_PAGE_TEXT_SIZE_KIB.saturating_mul(BYTES_PER_KIB);

/// Maximum size for localStorage JSON dump.
const MAX_STORAGE_SIZE: usize = MAX_STORAGE_SIZE_KIB.saturating_mul(BYTES_PER_KIB);

/// Maximum size for the redacted Markdown summary.
const MAX_SUMMARY_SIZE: usize = MAX_SUMMARY_SIZE_KIB.saturating_mul(BYTES_PER_KIB);

/// Maximum size for one redacted enrichment artifact.
const MAX_ENRICHMENT_SIZE: usize = MAX_ENRICHMENT_SIZE_KIB.saturating_mul(BYTES_PER_KIB);

/// Marker written when failure-bundle text contains secret-looking content.
const REDACTED_ARTIFACT_TEXT: &str = "[REDACTED]";

/// Suffix appended when an artifact is truncated.
const TRUNCATION_NOTICE: &str = "\n... [truncated]";

/// Failure-bundle screenshot artifact filename.
const SCREENSHOT_ARTIFACT_NAME: &str = "screenshot.png";

/// Failure-bundle console log artifact filename.
const CONSOLE_ARTIFACT_NAME: &str = "console.json";

/// Failure-bundle page text artifact filename.
const PAGE_TEXT_ARTIFACT_NAME: &str = "page-text.txt";

/// Failure-bundle DOM artifact filename.
const DOM_ARTIFACT_NAME: &str = "dom.html";

/// Failure-bundle URL artifact filename.
const URL_ARTIFACT_NAME: &str = "url.txt";

/// Failure-bundle localStorage artifact filename.
const LOCAL_STORAGE_ARTIFACT_NAME: &str = "local-storage.json";

/// Failure-bundle read-only app-state hook response filename.
const APP_STATE_ARTIFACT_NAME: &str = "app-state.json";

/// Failure-bundle read-only app-idle hook response filename.
const APP_IDLE_ARTIFACT_NAME: &str = "app-idle.json";

/// Failure-bundle read-only app-readiness hook response filename.
const APP_READINESS_ARTIFACT_NAME: &str = "app-readiness.json";

/// Failure-bundle timing slice artifact filename.
const TIMING_ARTIFACT_NAME: &str = "timing.json";

/// Failure-bundle retry attempt artifact filename.
const RETRY_ARTIFACT_NAME: &str = "retry-attempt.json";

/// Failure-bundle selector/query context artifact filename.
const SELECTOR_CONTEXT_ARTIFACT_NAME: &str = "selector-context.json";

/// Failure-bundle storage diff artifact filename.
const STORAGE_DIFF_ARTIFACT_NAME: &str = "storage-diff.json";

/// Failure-bundle bounded browser preflight context filename.
const PREFLIGHT_CONTEXT_ARTIFACT_NAME: &str = "preflight-context.json";

/// Failure-bundle step trace artifact filename.
const STEPS_ARTIFACT_NAME: &str = "steps.json";

/// Failure-bundle redacted summary artifact filename.
const SUMMARY_ARTIFACT_NAME: &str = "summary.md";

/// POSIX path separator rejected from artifact filenames.
const POSIX_PATH_SEPARATOR: char = '/';

/// Windows path separator rejected from artifact filenames.
const WINDOWS_PATH_SEPARATOR: char = '\\';

/// Summary value used when optional facts are unavailable.
const SUMMARY_EMPTY_VALUE: &str = "(none)";

/// Summary phase used when the shell does not provide a phase.
const SUMMARY_UNKNOWN_PHASE: &str = "unknown";

/// Summary diagnostic used for malformed artifact references.
const SUMMARY_INVALID_ARTIFACT_REFERENCE: &str = "[invalid artifact reference]";

/// Case-insensitive markers that should never be copied into text artifacts.
const SENSITIVE_MARKERS: &[&str] = &[
    "authorization",
    "api_key",
    "apikey",
    "password",
    "secret",
    "token",
];

/// First generated bundle directory ID.
const FIRST_BUNDLE_ID: u64 = 1;

/// Monotonic failure bundle directory IDs.
static NEXT_BUNDLE_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(FIRST_BUNDLE_ID);

/// A recorded test step with timestamp.
#[derive(Debug, Clone, serde::Serialize)]
pub struct StepRecord {
    /// Step label provided by the test.
    pub label: String,
    /// Milliseconds since the test started.
    pub elapsed_ms: u64,
}

/// Shell-owned context for the redacted failure-bundle summary.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FailureSummaryContext {
    /// Lifecycle phase where the failure surfaced.
    pub failure_phase: Option<String>,
    /// App-idle pending labels already reported by the harness error.
    pub app_idle_pending_labels: Vec<String>,
    /// In-memory timing records for the failing test attempt.
    pub timing_records: Vec<crate::timing::TimingRecord>,
    /// Retry attempt metadata for the failing attempt, when the retry shell owns it.
    pub retry_context: Option<FailureRetryContext>,
    /// Safe selector/test-id/query labels known from the failing helper.
    pub selector_contexts: Vec<FailureSelectorContext>,
    /// Storage isolation facts for storage-sensitive failures.
    pub storage_context: Option<FailureStorageContext>,
    /// Bounded prerequisite facts that help triage environment failures.
    pub preflight_context: Option<FailurePreflightContext>,
}

/// Bounded browser preflight context captured in failure bundles.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FailurePreflightContext {
    pub app_url: String,
    pub driver_url: String,
    pub ready_selector: String,
    pub prerequisite_only: bool,
}

/// Retry attempt metadata captured for one failing attempt.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FailureRetryContext {
    pub attempt: u32,
    pub max_attempts: u32,
    pub failure_class: String,
    pub elapsed_ms: u128,
}

/// Safe selector/query context for a failing harness helper.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FailureSelectorContext {
    pub source: String,
    pub label: String,
    pub expected: String,
    pub last_observed: Option<String>,
}

/// Storage isolation context used to render a seed/current key diff.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FailureStorageContext {
    pub isolation_mode: String,
    pub seeded_keys: Vec<String>,
}

/// Contents of a failure bundle, collected before writing.
#[derive(Debug, Default)]
pub struct FailureBundle {
    pub screenshot_png: Option<Vec<u8>>,
    pub console_logs: Vec<crate::driver::ConsoleEntry>,
    pub page_text: Option<String>,
    pub dom_html: Option<String>,
    pub url: Option<String>,
    pub local_storage_json: Option<String>,
    pub app_state_json: Option<String>,
    pub app_idle_json: Option<String>,
    pub app_readiness_json: Option<String>,
    pub steps: Vec<StepRecord>,
    pub error_message: String,
    /// Errors encountered while capturing individual artifacts.
    /// Non-empty when some captures failed but others succeeded.
    pub capture_errors: Vec<String>,
    /// Additional already-known facts for the summary artifact.
    pub summary_context: FailureSummaryContext,
}

/// Driver-neutral facts needed to render the redacted failure summary.
#[derive(Debug)]
pub struct FailureSummaryFacts<'a> {
    pub error_message: &'a str,
    pub failure_phase: Option<&'a str>,
    pub steps: &'a [StepRecord],
    pub console_logs: &'a [crate::driver::ConsoleEntry],
    pub app_idle_pending_labels: &'a [String],
    pub timing_records: &'a [crate::timing::TimingRecord],
    pub retry_context: Option<&'a FailureRetryContext>,
    pub selector_contexts: &'a [FailureSelectorContext],
    pub storage_context: Option<&'a FailureStorageContext>,
    pub preflight_context: Option<&'a FailurePreflightContext>,
    pub capture_errors: &'a [String],
    pub artifact_file_names: Vec<&'a str>,
}

/// One artifact selected by the pure failure-bundle manifest planner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedFailureArtifact {
    /// File name relative to the failure-bundle directory.
    pub file_name: String,
    /// Already-redacted bytes to write.
    pub contents: Vec<u8>,
}

/// Pure manifest of failure-bundle artifacts to write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailureArtifactManifest {
    /// Ordered artifact list preserving the historical failure-bundle filenames.
    pub artifacts: Vec<PlannedFailureArtifact>,
}

/// Driver-neutral facts needed to plan one redacted text artifact.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextArtifactFacts<'a> {
    pub file_name: &'a str,
    pub text: &'a str,
    pub max_bytes: u64,
}

/// Errors returned by the artifact manifest core before any filesystem writes.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FailureArtifactManifestError {
    #[error("artifact filename must not be empty")]
    EmptyFileName,
    #[error("artifact filename must be a single relative path segment: {0}")]
    UnsafeFileName(String),
    #[error("artifact byte limit must be greater than zero")]
    EmptyByteLimit,
    #[error("artifact byte limit {max_bytes} does not fit the current platform")]
    ByteLimitTooLarge { max_bytes: u64 },
    #[error("artifact content serialization failed for {artifact}: {message}")]
    SerializationFailed { artifact: String, message: String },
}
