//! Pure display logic for pipeline execution controls.
//!
//! Functional core: computes button state, execution summaries,
//! per-step progress, and error formatting from runtime display facts.
//! No I/O, no mutations.

use crate::numeric_casts::usize_to_u64;
use seaglass_types::pipeline::node::Node;
use seaglass_types::pipeline::NodeExecutionState;
use serde_json::Value;
use std::fmt;

const DISPLAY_STEP_OFFSET: usize = 1;
const MILLIS_PER_SECOND: f64 = 1000.0;
const SUBSECOND_DURATION_LIMIT_MS: u64 = 1000;
const UNKNOWN_STEP_DURATION_MS: u64 = 0;
const DISPLAY_FACT_CORE_OWNER: &str = "display fact core";
const RUNTIME_EXTRACTION_ADAPTER_OWNER: &str = "runtime extraction adapter";
const DEMO_EVIDENCE_COMPLETE_STATUS: &str = "Complete";
const DEMO_EVIDENCE_MISSING_STATUS: &str = "Missing evidence";
const DEMO_EVIDENCE_AVAILABLE: &str = "available";
const DEMO_EVIDENCE_NOT_PRODUCED: &str = "not produced in browser";
const DEMO_EVIDENCE_OUTPUT_MISSING: &str = "output missing";
const DEMO_EVIDENCE_EXPORT_BLOCKED: &str = "export controls not proven";
const DEMO_EVIDENCE_RECEIPT_MISSING: &str = "receipt not produced in browser";
const DEMO_EVIDENCE_BOUNDARY: &str = "Local fixture only: proves checked-in input, validation, export controls, and reload confidence; not live connectors, cloud deployment, collaboration, or large-data stress.";

/// Whether the "Run" button should be enabled.
pub fn can_run_pipeline(file_loaded: bool, node_count: u64, any_running: bool) -> bool {
    file_loaded && node_count > 0 && !any_running
}

/// Label text for the run button.
pub fn run_button_label(any_running: bool) -> &'static str {
    if any_running {
        "⟳ Running…"
    } else {
        "▶ Run"
    }
}

/// Narrow execution status consumed by pipeline-run display cores.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeNodeDisplayStatus<'a> {
    Idle,
    Running,
    Completed,
    Cached,
    Error(&'a str),
}

impl<'a> RuntimeNodeDisplayStatus<'a> {
    fn from_execution_state(state: &'a NodeExecutionState) -> Self {
        match state {
            NodeExecutionState::Idle => Self::Idle,
            NodeExecutionState::Running => Self::Running,
            NodeExecutionState::Completed => Self::Completed,
            NodeExecutionState::Cached => Self::Cached,
            NodeExecutionState::Error(error) => Self::Error(error.as_str()),
        }
    }
}

/// Runtime/display facts needed by pipeline-run display cores.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeNodeDisplayFact<'a> {
    pub name: &'a str,
    pub status: RuntimeNodeDisplayStatus<'a>,
}

/// Explicit failures for checked runtime display fact adapters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeNodeDisplayFactError {
    MissingNodeName {
        index: usize,
    },
    ActiveStepOutOfBounds {
        current_step: u64,
        total_steps: usize,
    },
}

impl RuntimeNodeDisplayFactError {
    pub fn owner(&self) -> &'static str {
        match self {
            Self::MissingNodeName { .. } => DISPLAY_FACT_CORE_OWNER,
            Self::ActiveStepOutOfBounds { .. } => RUNTIME_EXTRACTION_ADAPTER_OWNER,
        }
    }
}

impl fmt::Display for RuntimeNodeDisplayFactError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingNodeName { index } => write!(
                formatter,
                "{} rejected missing node display fact name at step {}",
                self.owner(),
                index
            ),
            Self::ActiveStepOutOfBounds {
                current_step,
                total_steps,
            } => write!(
                formatter,
                "{} rejected active step {} without a matching node fact among {} steps",
                self.owner(),
                current_step,
                total_steps
            ),
        }
    }
}

impl std::error::Error for RuntimeNodeDisplayFactError {}

/// Adapter from full runtime `Node` shape to narrow display facts.
pub fn runtime_node_display_fact_from_node(node: &Node) -> RuntimeNodeDisplayFact<'_> {
    RuntimeNodeDisplayFact {
        name: node.name.as_str(),
        status: RuntimeNodeDisplayStatus::from_execution_state(&node.execution_state),
    }
}

/// Adapter from full runtime `Node` slices to narrow display facts.
pub fn runtime_node_display_facts_from_nodes(nodes: &[Node]) -> Vec<RuntimeNodeDisplayFact<'_>> {
    nodes
        .iter()
        .map(runtime_node_display_fact_from_node)
        .collect()
}

/// Whether any runtime display fact is currently executing.
pub fn any_node_running_from_facts(facts: &[RuntimeNodeDisplayFact<'_>]) -> bool {
    facts
        .iter()
        .any(|fact| matches!(fact.status, RuntimeNodeDisplayStatus::Running))
}

/// Compatibility wrapper for callers that still hold full runtime nodes.
pub fn any_node_running(nodes: &[Node]) -> bool {
    let facts = runtime_node_display_facts_from_nodes(nodes);
    any_node_running_from_facts(&facts)
}

/// Summary of execution results after a pipeline run.
#[derive(Debug, Clone, PartialEq)]
pub struct ExecutionSummary {
    pub total: usize,
    pub completed: usize,
    pub errored: usize,
    pub idle: usize,
}

/// Browser-retained failure receipt view for operator handoff.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserFailureReceiptView {
    /// Stable receipt identity shown in human diagnostics.
    pub receipt_id: String,
    /// Execution phase that rejected the run.
    pub failed_phase: String,
    /// Deterministic JSON export payload for copy/download actions.
    pub export_json: String,
}

/// Named inputs for browser failure receipt retention.
pub struct BrowserFailureReceiptInput<'a> {
    pub receipt_json: &'a Value,
}

/// Structured facts used to derive the local-demo operator evidence summary.
pub struct DemoOperatorEvidenceFacts<'a> {
    pub title: &'a str,
    pub local_fixture: bool,
    pub completed: bool,
    pub processed_rows: Option<usize>,
    pub validation_issues: Option<usize>,
    pub output_available: bool,
    pub export_available: bool,
    pub report_available: bool,
    pub receipt_kind: Option<&'a str>,
}

/// Bounded, redaction-safe operator summary shown by the demo UI shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DemoOperatorEvidenceSummary {
    pub title: String,
    pub completion_status: String,
    pub processed_rows: String,
    pub validation_issues: String,
    pub output_state: String,
    pub export_state: String,
    pub report_state: String,
    pub receipt_state: String,
    pub boundary: String,
}

/// Deterministic rejection reasons for malformed demo evidence facts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DemoOperatorEvidenceError {
    MissingTitle,
    NonLocalFixture,
}

impl fmt::Display for DemoOperatorEvidenceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingTitle => formatter.write_str("demo evidence title must not be blank"),
            Self::NonLocalFixture => {
                formatter.write_str("demo evidence is limited to local fixtures")
            }
        }
    }
}

impl std::error::Error for DemoOperatorEvidenceError {}

/// Summarize execution state from narrow runtime display facts.
pub fn summarize_execution_from_facts(facts: &[RuntimeNodeDisplayFact<'_>]) -> ExecutionSummary {
    let mut completed = 0usize;
    let mut errored = 0usize;
    let mut idle = 0usize;

    for fact in facts {
        match fact.status {
            RuntimeNodeDisplayStatus::Completed | RuntimeNodeDisplayStatus::Cached => {
                completed += 1;
            }
            RuntimeNodeDisplayStatus::Error(_) => {
                errored += 1;
            }
            RuntimeNodeDisplayStatus::Idle | RuntimeNodeDisplayStatus::Running => {
                idle += 1;
            }
        }
    }

    ExecutionSummary {
        total: facts.len(),
        completed,
        errored,
        idle,
    }
}

/// Compatibility wrapper for callers that still hold full runtime nodes.
pub fn summarize_execution(nodes: &[Node]) -> ExecutionSummary {
    let facts = runtime_node_display_facts_from_nodes(nodes);
    summarize_execution_from_facts(&facts)
}

// ---------------------------------------------------------------------------
// Execution display types
// ---------------------------------------------------------------------------

/// Top-level execution state for the entire pipeline run.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum ExecutionDisplayState {
    /// No run in progress or completed.
    #[default]
    Idle,
    /// Pipeline is running — tracks which step and how many total.
    Running {
        current_step: usize,
        step_name: String,
        total_steps: usize,
    },
    /// Pipeline completed successfully.
    Success {
        duration_ms: u64,
        output_rows: usize,
    },
    /// Pipeline failed at a specific step.
    Error {
        failed_step: usize,
        step_name: String,
        error_message: String,
        failure_receipt: Option<BrowserFailureReceiptView>,
    },
}

/// Retain a browser-safe failure receipt view from structured receipt JSON.
pub fn retain_browser_failure_receipt(
    input: BrowserFailureReceiptInput<'_>,
) -> Option<BrowserFailureReceiptView> {
    let failed_phase = input.receipt_json.get("failed_phase")?.as_str()?;
    let receipt_id = input
        .receipt_json
        .get("pipeline_digest")?
        .get("hex")?
        .as_str()?;
    let receipt_payload = serde_json::to_string_pretty(input.receipt_json).ok()?;

    if failed_phase.is_empty() || receipt_id.is_empty() || receipt_payload.is_empty() {
        return None;
    }

    Some(BrowserFailureReceiptView {
        receipt_id: receipt_id.to_string(),
        failed_phase: failed_phase.to_string(),
        export_json: receipt_payload,
    })
}

/// Deterministic export payload for copy/download affordances.
pub fn failure_receipt_export_json(receipt: &BrowserFailureReceiptView) -> &str {
    receipt.export_json.as_str()
}

/// Short operator-facing label for browser receipt actions.
pub fn failure_receipt_action_label(receipt: &BrowserFailureReceiptView) -> String {
    format!("Copy failure receipt {}", receipt.receipt_id)
}

/// Derive a bounded local-demo operator evidence summary from structured facts.
pub fn demo_operator_evidence_summary(
    facts: DemoOperatorEvidenceFacts<'_>,
) -> Result<DemoOperatorEvidenceSummary, DemoOperatorEvidenceError> {
    let title = facts.title.trim();
    if title.is_empty() {
        return Err(DemoOperatorEvidenceError::MissingTitle);
    }
    if !facts.local_fixture {
        return Err(DemoOperatorEvidenceError::NonLocalFixture);
    }

    Ok(DemoOperatorEvidenceSummary {
        title: title.to_string(),
        completion_status: demo_completion_status(facts.completed),
        processed_rows: demo_count_label(facts.processed_rows, "processed rows"),
        validation_issues: demo_count_label(facts.validation_issues, "validation issues"),
        output_state: demo_available_label(facts.output_available, DEMO_EVIDENCE_OUTPUT_MISSING),
        export_state: demo_available_label(facts.export_available, DEMO_EVIDENCE_EXPORT_BLOCKED),
        report_state: demo_available_label(facts.report_available, DEMO_EVIDENCE_NOT_PRODUCED),
        receipt_state: demo_receipt_label(facts.receipt_kind),
        boundary: DEMO_EVIDENCE_BOUNDARY.to_string(),
    })
}

fn demo_completion_status(completed: bool) -> String {
    if completed {
        DEMO_EVIDENCE_COMPLETE_STATUS.to_string()
    } else {
        DEMO_EVIDENCE_MISSING_STATUS.to_string()
    }
}

fn demo_count_label(count: Option<usize>, label: &str) -> String {
    match count {
        Some(value) => format!("{value} {label}"),
        None => format!("missing {label}"),
    }
}

fn demo_available_label(is_available: bool, missing_label: &str) -> String {
    if is_available {
        DEMO_EVIDENCE_AVAILABLE.to_string()
    } else {
        missing_label.to_string()
    }
}

fn demo_receipt_label(receipt_kind: Option<&str>) -> String {
    match receipt_kind.map(str::trim).filter(|kind| !kind.is_empty()) {
        Some(kind) => format!("{kind} receipt available"),
        None => DEMO_EVIDENCE_RECEIPT_MISSING.to_string(),
    }
}

/// Progress of a single pipeline step.
#[derive(Debug, Clone, PartialEq)]
pub struct StepProgress {
    pub index: usize,
    pub name: String,
    pub status: StepStatus,
}

/// Status of an individual step within a pipeline run.
#[derive(Debug, Clone, PartialEq)]
pub enum StepStatus {
    Pending,
    Running,
    Complete { duration_ms: u64 },
    Failed { error: String },
}

// ---------------------------------------------------------------------------
// Formatting helpers
// ---------------------------------------------------------------------------

/// Format duration: <1000ms → "Xms", ≥1000ms → "X.Ys"
fn format_duration(ms: u64) -> String {
    if ms < SUBSECOND_DURATION_LIMIT_MS {
        format!("{ms}ms")
    } else {
        let seconds = ms as f64 / MILLIS_PER_SECOND;
        format!("{seconds:.1}s")
    }
}

/// Human-readable status text for the current execution state.
pub fn format_execution_status(state: &ExecutionDisplayState) -> String {
    match state {
        ExecutionDisplayState::Idle => "Ready".to_string(),
        ExecutionDisplayState::Running {
            current_step,
            step_name,
            total_steps,
        } => {
            let display_step = current_step.saturating_add(DISPLAY_STEP_OFFSET);
            format!("Running step {display_step}/{total_steps}: {step_name}")
        }
        ExecutionDisplayState::Success {
            duration_ms,
            output_rows,
        } => {
            let dur = format_duration(*duration_ms);
            format!("Complete in {dur} \u{2014} {output_rows} rows")
        }
        ExecutionDisplayState::Error {
            failed_step,
            step_name,
            failure_receipt,
            ..
        } => {
            let display_step = failed_step.saturating_add(DISPLAY_STEP_OFFSET);
            match failure_receipt {
                Some(receipt) => format!(
                    "Failed at step {display_step}: {step_name} \
                     (phase: {}, receipt: {})",
                    receipt.failed_phase, receipt.receipt_id
                ),
                None => format!("Failed at step {display_step}: {step_name}"),
            }
        }
    }
}

fn validate_runtime_node_display_facts(
    facts: &[RuntimeNodeDisplayFact<'_>],
    current_step: Option<u64>,
) -> Result<(), RuntimeNodeDisplayFactError> {
    for (index, fact) in facts.iter().enumerate() {
        if fact.name.trim().is_empty() {
            return Err(RuntimeNodeDisplayFactError::MissingNodeName { index });
        }
    }

    if let Some(active_step) = current_step {
        let total_steps = usize_to_u64(facts.len(), "runtime node display fact count");
        if active_step >= total_steps {
            return Err(RuntimeNodeDisplayFactError::ActiveStepOutOfBounds {
                current_step: active_step,
                total_steps: facts.len(),
            });
        }
    }

    Ok(())
}

fn status_for_runtime_node_fact(
    node_index: u64,
    fact: RuntimeNodeDisplayFact<'_>,
    current_step: Option<u64>,
) -> StepStatus {
    match fact.status {
        RuntimeNodeDisplayStatus::Error(error) => StepStatus::Failed {
            error: error.to_string(),
        },
        RuntimeNodeDisplayStatus::Completed | RuntimeNodeDisplayStatus::Cached => {
            StepStatus::Complete {
                duration_ms: UNKNOWN_STEP_DURATION_MS,
            }
        }
        RuntimeNodeDisplayStatus::Idle | RuntimeNodeDisplayStatus::Running => match current_step {
            Some(active_step) if node_index == active_step => StepStatus::Running,
            Some(active_step) if node_index < active_step => StepStatus::Complete {
                duration_ms: UNKNOWN_STEP_DURATION_MS,
            },
            Some(_) | None => StepStatus::Pending,
        },
    }
}

/// Build per-step progress from narrow runtime display facts.
///
/// `current_step` is the 0-based index of the step currently executing.
/// Steps before it are marked `Complete` (duration unknown from this view),
/// the current step is `Running`, and later steps are `Pending`.
/// If a fact is in `Error` state, it is marked `Failed`.
pub fn compute_step_progress_from_facts(
    facts: &[RuntimeNodeDisplayFact<'_>],
    current_step: Option<u64>,
) -> Vec<StepProgress> {
    facts
        .iter()
        .enumerate()
        .map(|(index, fact)| {
            let node_index = usize_to_u64(index, "pipeline step index");
            let status = status_for_runtime_node_fact(node_index, *fact, current_step);
            StepProgress {
                index,
                name: fact.name.to_string(),
                status,
            }
        })
        .collect()
}

/// Checked fact-core entry point for adapters that need explicit diagnostics.
pub fn try_compute_step_progress_from_facts(
    facts: &[RuntimeNodeDisplayFact<'_>],
    current_step: Option<u64>,
) -> Result<Vec<StepProgress>, RuntimeNodeDisplayFactError> {
    validate_runtime_node_display_facts(facts, current_step)?;
    Ok(compute_step_progress_from_facts(facts, current_step))
}

/// Compatibility wrapper for callers that still hold full runtime nodes.
pub fn compute_step_progress(nodes: &[Node], current_step: Option<u64>) -> Vec<StepProgress> {
    let facts = runtime_node_display_facts_from_nodes(nodes);
    compute_step_progress_from_facts(&facts, current_step)
}

/// Named inputs for execution error formatting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExecutionErrorContext<'a> {
    pub step_name: &'a str,
    pub error: &'a str,
}

/// Format a rich error message that includes step context.
pub fn format_execution_error(context: ExecutionErrorContext<'_>) -> String {
    format!("Step '{}' failed: {}", context.step_name, context.error)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILTER_STEP_INDEX: u64 = 1;
    const OUT_OF_BOUNDS_STEP_INDEX: u64 = 4;
    const DEMO_TEST_PROCESSED_ROWS: usize = 3;
    const DEMO_TEST_VALIDATION_ISSUES: usize = 1;

    fn runtime_fact<'a>(
        name: &'a str,
        status: RuntimeNodeDisplayStatus<'a>,
    ) -> RuntimeNodeDisplayFact<'a> {
        RuntimeNodeDisplayFact { name, status }
    }

    #[test]
    fn can_run_requires_file_and_nodes() {
        assert!(!can_run_pipeline(false, 0, false));
        assert!(!can_run_pipeline(false, 3, false));
        assert!(!can_run_pipeline(true, 0, false));
        assert!(can_run_pipeline(true, 1, false));
        assert!(can_run_pipeline(true, 5, false));
    }

    #[test]
    fn can_run_disabled_while_running() {
        assert!(!can_run_pipeline(true, 3, true));
    }

    #[test]
    fn label_shows_running_state() {
        assert_eq!(run_button_label(false), "▶ Run");
        assert_eq!(run_button_label(true), "⟳ Running…");
    }

    #[test]
    fn any_running_detects_running_node() {
        let nodes = vec![
            make_node("a", NodeExecutionState::Completed),
            make_node("b", NodeExecutionState::Running),
        ];
        assert!(any_node_running(&nodes));
    }

    #[test]
    fn any_running_false_when_none_running() {
        let nodes = vec![
            make_node("a", NodeExecutionState::Completed),
            make_node("b", NodeExecutionState::Idle),
        ];
        assert!(!any_node_running(&nodes));
    }

    #[test]
    fn any_running_false_for_empty() {
        assert!(!any_node_running(&[]));
    }

    #[test]
    fn any_running_from_facts_does_not_need_nodes() {
        let facts = vec![
            runtime_fact("Import", RuntimeNodeDisplayStatus::Completed),
            runtime_fact("Filter", RuntimeNodeDisplayStatus::Running),
        ];

        assert!(any_node_running_from_facts(&facts));
    }

    #[test]
    fn node_fact_adapter_extracts_only_display_name_and_status() {
        let node = make_named_node(NamedNodeFixture {
            id: "node-a",
            name: "Display Name",
            state: NodeExecutionState::Error("bad column".into()),
        });
        let fact = runtime_node_display_fact_from_node(&node);

        assert_eq!(fact.name, "Display Name");
        assert!(matches!(
            fact.status,
            RuntimeNodeDisplayStatus::Error("bad column")
        ));
    }

    #[test]
    fn summarize_empty() {
        let summary = summarize_execution(&[]);
        assert_eq!(
            summary,
            ExecutionSummary {
                total: 0,
                completed: 0,
                errored: 0,
                idle: 0
            }
        );
    }

    #[test]
    fn summarize_all_completed() {
        let nodes = vec![
            make_node("a", NodeExecutionState::Completed),
            make_node("b", NodeExecutionState::Cached),
        ];
        let summary = summarize_execution(&nodes);
        assert_eq!(summary.total, 2);
        assert_eq!(summary.completed, 2);
        assert_eq!(summary.errored, 0);
        assert_eq!(summary.idle, 0);
    }

    #[test]
    fn summarize_mixed_states() {
        let nodes = vec![
            make_node("a", NodeExecutionState::Completed),
            make_node("b", NodeExecutionState::Error("fail".into())),
            make_node("c", NodeExecutionState::Idle),
            make_node("d", NodeExecutionState::Error("also fail".into())),
        ];
        let summary = summarize_execution(&nodes);
        assert_eq!(summary.total, 4);
        assert_eq!(summary.completed, 1);
        assert_eq!(summary.errored, 2);
        assert_eq!(summary.idle, 1);
    }

    #[test]
    fn summarize_from_facts_matches_node_compatibility() {
        let nodes = vec![
            make_node("a", NodeExecutionState::Completed),
            make_node("b", NodeExecutionState::Cached),
            make_node("c", NodeExecutionState::Running),
        ];
        let facts = runtime_node_display_facts_from_nodes(&nodes);

        assert_eq!(
            summarize_execution_from_facts(&facts),
            summarize_execution(&nodes)
        );
    }

    fn make_node(id: &str, state: NodeExecutionState) -> Node {
        let mut node = Node::new((id).try_into().expect("valid fixture ID"), id);
        node.execution_state = state;
        node
    }

    struct NamedNodeFixture<'a> {
        id: &'a str,
        name: &'a str,
        state: NodeExecutionState,
    }

    fn make_named_node(fixture: NamedNodeFixture<'_>) -> Node {
        let mut node = Node::new(
            (fixture.id).try_into().expect("valid fixture ID"),
            fixture.name,
        );
        node.execution_state = fixture.state;
        node
    }

    // --- ExecutionDisplayState formatting ---

    #[test]
    fn format_idle() {
        let s = format_execution_status(&ExecutionDisplayState::Idle);
        assert_eq!(s, "Ready");
    }

    #[test]
    fn format_running_step() {
        let s = format_execution_status(&ExecutionDisplayState::Running {
            current_step: 2,
            step_name: "UpperCase".into(),
            total_steps: 5,
        });
        assert_eq!(s, "Running step 3/5: UpperCase");
    }

    #[test]
    fn format_success_subsecond() {
        let s = format_execution_status(&ExecutionDisplayState::Success {
            duration_ms: 450,
            output_rows: 100,
        });
        assert_eq!(s, "Complete in 450ms \u{2014} 100 rows");
    }

    #[test]
    fn format_success_seconds() {
        let s = format_execution_status(&ExecutionDisplayState::Success {
            duration_ms: 1234,
            output_rows: 500,
        });
        assert_eq!(s, "Complete in 1.2s \u{2014} 500 rows");
    }

    #[test]
    fn format_error_step() {
        let s = format_execution_status(&ExecutionDisplayState::Error {
            failed_step: 2,
            step_name: "Filter".into(),
            error_message: "bad column".into(),
            failure_receipt: None,
        });
        assert_eq!(s, "Failed at step 3: Filter");
    }

    #[test]
    fn retains_browser_failure_receipt_for_export() {
        let receipt_json = serde_json::json!({
            "schema_version": 1,
            "failed_phase": "validation",
            "error": "cell value secret-token must not appear in status",
            "pipeline_digest": {
                "algorithm": "blake3-256",
                "hex": "abc123"
            }
        });

        let receipt = retain_browser_failure_receipt(BrowserFailureReceiptInput {
            receipt_json: &receipt_json,
        })
        .expect("structured receipt should produce a browser view");
        let state = ExecutionDisplayState::Error {
            failed_step: 0,
            step_name: "Validate".into(),
            error_message: "cell value secret-token must not appear in status".into(),
            failure_receipt: Some(receipt.clone()),
        };
        let status = format_execution_status(&state);

        assert_eq!(receipt.receipt_id, "abc123");
        assert_eq!(receipt.failed_phase, "validation");
        assert!(failure_receipt_export_json(&receipt).contains("abc123"));
        assert_eq!(
            failure_receipt_action_label(&receipt),
            "Copy failure receipt abc123"
        );
        assert!(status.contains("validation"));
        assert!(status.contains("abc123"));
        assert!(!status.contains("secret-token"));
    }

    #[test]
    fn rejects_browser_failure_receipt_with_missing_receipt_fields() {
        let receipt_json = serde_json::json!({
            "schema_version": 1,
            "failed_phase": "validation",
            "pipeline_digest": {}
        });

        assert_eq!(
            retain_browser_failure_receipt(BrowserFailureReceiptInput {
                receipt_json: &receipt_json,
            }),
            None
        );
    }

    #[test]
    fn demo_operator_evidence_summary_formats_local_fixture_facts() {
        let summary = demo_operator_evidence_summary(DemoOperatorEvidenceFacts {
            title: " True E2E Demo Readiness ",
            local_fixture: true,
            completed: true,
            processed_rows: Some(DEMO_TEST_PROCESSED_ROWS),
            validation_issues: Some(DEMO_TEST_VALIDATION_ISSUES),
            output_available: true,
            export_available: true,
            report_available: false,
            receipt_kind: None,
        })
        .expect("valid local demo facts should summarize");

        assert_eq!(summary.title, "True E2E Demo Readiness");
        assert_eq!(summary.completion_status, "Complete");
        assert_eq!(summary.processed_rows, "3 processed rows");
        assert_eq!(summary.validation_issues, "1 validation issues");
        assert_eq!(summary.output_state, "available");
        assert_eq!(summary.export_state, "available");
        assert_eq!(summary.report_state, "not produced in browser");
        assert!(summary.boundary.contains("Local fixture only"));
        assert!(summary.boundary.contains("not live connectors"));
    }

    #[test]
    fn demo_operator_evidence_rejects_blank_title() {
        let error = demo_operator_evidence_summary(DemoOperatorEvidenceFacts {
            title: " ",
            local_fixture: true,
            completed: true,
            processed_rows: Some(DEMO_TEST_PROCESSED_ROWS),
            validation_issues: Some(DEMO_TEST_VALIDATION_ISSUES),
            output_available: true,
            export_available: true,
            report_available: true,
            receipt_kind: Some("success"),
        })
        .expect_err("blank demo title should be rejected");

        assert_eq!(error, DemoOperatorEvidenceError::MissingTitle);
    }

    #[test]
    fn demo_operator_evidence_rejects_non_local_claims() {
        let error = demo_operator_evidence_summary(DemoOperatorEvidenceFacts {
            title: "Cloud production demo",
            local_fixture: false,
            completed: true,
            processed_rows: Some(DEMO_TEST_PROCESSED_ROWS),
            validation_issues: Some(DEMO_TEST_VALIDATION_ISSUES),
            output_available: true,
            export_available: true,
            report_available: true,
            receipt_kind: Some("success"),
        })
        .expect_err("non-local demo claims should be rejected");

        assert_eq!(error, DemoOperatorEvidenceError::NonLocalFixture);
    }

    // --- format_execution_error ---

    #[test]
    fn format_error_detail() {
        let s = format_execution_error(ExecutionErrorContext {
            step_name: "Filter",
            error: "column 'age' not found",
        });
        assert_eq!(s, "Step 'Filter' failed: column 'age' not found");
    }

    // --- compute_step_progress ---

    #[test]
    fn step_progress_all_pending_when_no_active() {
        let nodes = vec![
            make_named_node(NamedNodeFixture {
                id: "a",
                name: "Import",
                state: NodeExecutionState::Idle,
            }),
            make_named_node(NamedNodeFixture {
                id: "b",
                name: "Filter",
                state: NodeExecutionState::Idle,
            }),
        ];
        let progress = compute_step_progress(&nodes, None);
        assert_eq!(progress.len(), 2);
        assert_eq!(progress[0].status, StepStatus::Pending);
        assert_eq!(progress[1].status, StepStatus::Pending);
    }

    #[test]
    fn step_progress_mid_execution() {
        let nodes = vec![
            make_named_node(NamedNodeFixture {
                id: "a",
                name: "Import",
                state: NodeExecutionState::Completed,
            }),
            make_named_node(NamedNodeFixture {
                id: "b",
                name: "Filter",
                state: NodeExecutionState::Running,
            }),
            make_named_node(NamedNodeFixture {
                id: "c",
                name: "Export",
                state: NodeExecutionState::Idle,
            }),
        ];
        let progress = compute_step_progress(&nodes, Some(1));
        assert!(matches!(progress[0].status, StepStatus::Complete { .. }));
        assert_eq!(progress[1].status, StepStatus::Running);
        assert_eq!(progress[2].status, StepStatus::Pending);
    }

    #[test]
    fn step_progress_with_error() {
        let nodes = vec![
            make_named_node(NamedNodeFixture {
                id: "a",
                name: "Import",
                state: NodeExecutionState::Completed,
            }),
            make_named_node(NamedNodeFixture {
                id: "b",
                name: "Filter",
                state: NodeExecutionState::Error("bad".into()),
            }),
        ];
        let progress = compute_step_progress(&nodes, Some(1));
        assert!(matches!(progress[0].status, StepStatus::Complete { .. }));
        assert!(matches!(&progress[1].status, StepStatus::Failed { error } if error == "bad"));
    }

    #[test]
    fn step_progress_names_preserved() {
        let nodes = vec![make_named_node(NamedNodeFixture {
            id: "n1",
            name: "CSV Import",
            state: NodeExecutionState::Idle,
        })];
        let progress = compute_step_progress(&nodes, None);
        assert_eq!(progress[0].name, "CSV Import");
        assert_eq!(progress[0].index, 0);
    }

    #[test]
    fn step_progress_from_facts_matches_node_compatibility() {
        let nodes = vec![
            make_named_node(NamedNodeFixture {
                id: "a",
                name: "Import",
                state: NodeExecutionState::Completed,
            }),
            make_named_node(NamedNodeFixture {
                id: "b",
                name: "Filter",
                state: NodeExecutionState::Running,
            }),
        ];
        let facts = runtime_node_display_facts_from_nodes(&nodes);

        assert_eq!(
            compute_step_progress_from_facts(&facts, Some(FILTER_STEP_INDEX)),
            compute_step_progress(&nodes, Some(FILTER_STEP_INDEX))
        );
    }

    #[test]
    fn checked_step_progress_rejects_missing_node_fact_name() {
        let facts = vec![runtime_fact("", RuntimeNodeDisplayStatus::Idle)];
        let error = try_compute_step_progress_from_facts(&facts, None).unwrap_err();

        assert_eq!(
            error,
            RuntimeNodeDisplayFactError::MissingNodeName { index: 0 }
        );
        assert_eq!(error.owner(), DISPLAY_FACT_CORE_OWNER);
        assert!(error.to_string().contains("missing node display fact name"));
    }

    #[test]
    fn checked_step_progress_rejects_active_step_without_fact() {
        let facts = vec![runtime_fact("Import", RuntimeNodeDisplayStatus::Completed)];
        let error = try_compute_step_progress_from_facts(&facts, Some(OUT_OF_BOUNDS_STEP_INDEX))
            .unwrap_err();

        assert_eq!(error.owner(), RUNTIME_EXTRACTION_ADAPTER_OWNER);
        assert!(matches!(
            error,
            RuntimeNodeDisplayFactError::ActiveStepOutOfBounds { .. }
        ));
        assert!(error.to_string().contains("without a matching node fact"));
    }

    // --- format_duration ---

    #[test]
    fn duration_millis() {
        assert_eq!(format_duration(0), "0ms");
        assert_eq!(format_duration(999), "999ms");
    }

    #[test]
    fn duration_seconds() {
        assert_eq!(format_duration(1000), "1.0s");
        assert_eq!(format_duration(2500), "2.5s");
    }

    // --- default ---

    #[test]
    fn default_is_idle() {
        assert_eq!(
            ExecutionDisplayState::default(),
            ExecutionDisplayState::Idle
        );
    }
}
