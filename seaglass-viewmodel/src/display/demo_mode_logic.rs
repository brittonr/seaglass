//! Pure display logic for the true E2E demo guide, story, and evidence bundle.
//!
//! Functional core: deterministic models derived from explicit demo facts. Browser
//! downloads, clipboard writes, timestamps, storage resets, and URL reads stay in
//! the web shell.

use serde::Serialize;
use std::fmt;

const DEMO_BUNDLE_SCHEMA_VERSION: u32 = 1;
const DEMO_BUNDLE_HASH_ALGORITHM: &str = "BLAKE3";
const DEMO_BUNDLE_RUN_COMPLETE: &str = "complete";
const DEMO_BUNDLE_RUN_MISSING: &str = "missing";
const DEMO_EVIDENCE_AVAILABLE: &str = "available";
const DEMO_EVIDENCE_NOT_PRODUCED: &str = "not produced in browser";
const DEMO_EVIDENCE_OUTPUT_MISSING: &str = "output missing";
const DEMO_EVIDENCE_EXPORT_BLOCKED: &str = "export controls not proven";
const DEMO_EVIDENCE_RECEIPT_MISSING: &str = "receipt not produced in browser";
const DEMO_BOUNDARY_TEXT: &str = "Local fixture only: proves checked-in input, validation, export controls, and reload confidence; not live connectors, cloud deployment, collaboration, or large-data stress.";
const DEMO_GUIDE_TITLE: &str = "True E2E demo guide";
const DEMO_DATA_STORY_TITLE: &str = "True E2E data story";
const DEMO_DATA_STORY_PENDING_REASON: &str =
    "Run the demo to compare checked-in input with transformed output.";
const DEMO_DATA_STORY_LABEL_REASON: &str = "Story labels need refresh.";
const DEMO_DATA_STORY_HIGHLIGHT_REASON: &str = "Story facts need refresh: highlight is incomplete.";
const DEMO_DATA_STORY_VALIDATION_REASON: &str =
    "Story facts need refresh: validation callout is unavailable.";
const DEMO_DATA_STORY_BUDGET_REASON: &str =
    "Story facts exceed the named preview budget; refresh fixture metadata.";
const DEMO_DATA_STORY_OUTPUT_REASON: &str = "Transformed output facts are unavailable.";
const DEMO_STATUS_NOT_STARTED: &str = "not-started";
const DEMO_STATUS_READY: &str = "ready";
const DEMO_STATUS_ACTIVE: &str = "active";
const DEMO_STATUS_COMPLETE: &str = "complete";
const DEMO_STATUS_BLOCKED: &str = "blocked";
const DEMO_STATUS_FAILED: &str = "failed";
const DEMO_STEP_LOAD_ID: &str = "load";
const DEMO_STEP_INSPECT_ID: &str = "inspect";
const DEMO_STEP_RUN_ID: &str = "run";
const DEMO_STEP_VALIDATION_ID: &str = "validation";
const DEMO_STEP_EXPORT_ID: &str = "export";
const DEMO_STEP_EVIDENCE_ID: &str = "evidence";
const DEMO_STEP_RELOAD_ID: &str = "reload";
const DEMO_STEP_LOAD_LABEL: &str = "Load canonical fixture";
const DEMO_STEP_INSPECT_LABEL: &str = "Inspect dirty input";
const DEMO_STEP_RUN_LABEL: &str = "Run visible pipeline";
const DEMO_STEP_VALIDATION_LABEL: &str = "Observe validation moment";
const DEMO_STEP_EXPORT_LABEL: &str = "Export demo artifacts";
const DEMO_STEP_EVIDENCE_LABEL: &str = "Review operator evidence";
const DEMO_STEP_RELOAD_LABEL: &str = "Reload and verify state";
const DEMO_HINT_LOAD_READY: &str = "Open ?seaglass_demo=true to load the checked-in fixture.";
const DEMO_HINT_LOAD_COMPLETE: &str = "Canonical local fixture is loaded.";
const DEMO_HINT_INSPECT_BLOCKED: &str = "Load the fixture before inspecting input facts.";
const DEMO_HINT_INSPECT_READY: &str =
    "Review whitespace, mixed-case email, status, region, and notes fields.";
const DEMO_HINT_INSPECT_COMPLETE: &str = "Dirty input and normalization steps are visible.";
const DEMO_HINT_RUN_BLOCKED: &str = "Inspect the fixture before running the visible Flow control.";
const DEMO_HINT_RUN_READY: &str = "Click Run Pipeline in Flow view.";
const DEMO_HINT_RUN_COMPLETE: &str = "Pipeline completed through the visible run control.";
const DEMO_HINT_RUN_FAILED: &str =
    "Pipeline run failed; inspect the visible error before continuing.";
const DEMO_HINT_VALIDATION_BLOCKED: &str = "Run the pipeline before claiming validation evidence.";
const DEMO_HINT_VALIDATION_COMPLETE: &str = "Intentional local validation issue is visible.";
const DEMO_HINT_VALIDATION_MISSING: &str =
    "Validation fact is missing; rerun or refresh fixture metadata.";
const DEMO_HINT_EXPORT_BLOCKED: &str = "Run evidence is required before export confidence.";
const DEMO_HINT_EXPORT_READY: &str = "Use File export controls for Nickel and JSON artifacts.";
const DEMO_HINT_EXPORT_COMPLETE: &str = "Export controls have been exercised for the demo.";
const DEMO_HINT_EVIDENCE_BLOCKED: &str =
    "Run evidence is required before operator evidence review.";
const DEMO_HINT_EVIDENCE_READY: &str =
    "Review status, rows, validation, output, export, report, and receipt states.";
const DEMO_HINT_EVIDENCE_COMPLETE: &str = "Operator evidence summary is available.";
const DEMO_HINT_RELOAD_BLOCKED: &str =
    "Export or evidence confidence is required before reload proof.";
const DEMO_HINT_RELOAD_READY: &str =
    "Reload the canonical demo URL and confirm the same project remains visible.";
const DEMO_HINT_RELOAD_COMPLETE: &str = "Reload still shows the canonical demo fixture.";
const DEMO_HINT_RELOAD_FAILED: &str = "Reloaded state did not match the canonical demo fixture.";

const FORBIDDEN_ENDPOINT_MARKERS: &[&str] = &[
    "http://",
    "https://",
    "postgres://",
    "postgresql://",
    "mysql://",
    "s3://",
];
const FORBIDDEN_TOKEN_MARKERS: &[&str] = &[
    "api_key",
    "apikey",
    "bearer ",
    "secret",
    "token",
    "x-api-key",
];
const ALLOWED_DEMO_CLAIMS: &[&str] = &[
    "local-fixture",
    "execution",
    "validation",
    "export",
    "reload",
];

/// Structured facts used to produce a shareable local-demo evidence bundle.
pub struct DemoEvidenceBundleFacts<'a> {
    pub fixture_id: &'a str,
    pub title: &'a str,
    pub run_state: &'a str,
    pub processed_rows: Option<usize>,
    pub validation_issues: Option<usize>,
    pub output_available: bool,
    pub export_available: bool,
    pub report_available: bool,
    pub receipt_kind: Option<&'a str>,
    pub claims: &'a [&'a str],
    pub diagnostic: Option<&'a str>,
}

/// Deterministic manifest fields included in browser-presenter handoff JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DemoEvidenceBundleManifest {
    pub schema_version: u32,
    pub fixture_id: String,
    pub title: String,
    pub run_state: String,
    pub processed_rows: String,
    pub validation_issues: String,
    pub output_state: String,
    pub export_state: String,
    pub report_state: String,
    pub receipt_state: String,
    pub boundary: String,
    pub claims: Vec<String>,
    pub fingerprint_algorithm: String,
}

/// Fully prepared evidence bundle. Web shells decide whether to copy or download it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DemoEvidenceBundle {
    pub manifest: DemoEvidenceBundleManifest,
    pub fingerprint: String,
    pub export_json: String,
    pub copy_summary: String,
}

/// Deterministic rejection reasons for malformed or unsafe evidence bundles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DemoEvidenceBundleError {
    MissingFixtureId,
    MissingTitle,
    UnknownRunState,
    EndpointLikeValue { field: &'static str },
    TokenLikeValue { field: &'static str },
    UnsupportedClaim,
    FreeFormDiagnostics,
    Serialization,
}

impl fmt::Display for DemoEvidenceBundleError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingFixtureId => {
                formatter.write_str("demo evidence fixture id must not be blank")
            }
            Self::MissingTitle => formatter.write_str("demo evidence title must not be blank"),
            Self::UnknownRunState => {
                formatter.write_str("demo evidence run state is not supported")
            }
            Self::EndpointLikeValue { field } => {
                write!(
                    formatter,
                    "demo evidence field {field} contains an endpoint-like value"
                )
            }
            Self::TokenLikeValue { field } => {
                write!(
                    formatter,
                    "demo evidence field {field} contains a token-like value"
                )
            }
            Self::UnsupportedClaim => {
                formatter.write_str("demo evidence contains an unsupported readiness claim")
            }
            Self::FreeFormDiagnostics => {
                formatter.write_str("demo evidence bundles reject free-form diagnostics")
            }
            Self::Serialization => formatter.write_str("demo evidence bundle serialization failed"),
        }
    }
}

impl std::error::Error for DemoEvidenceBundleError {}

#[derive(Serialize)]
struct DemoEvidenceBundleExport<'a> {
    manifest: &'a DemoEvidenceBundleManifest,
    fingerprint: &'a str,
}

/// Ordered state facts for the presenter-visible guide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DemoGuideFacts {
    pub fixture_loaded: bool,
    pub input_inspected: bool,
    pub run_completed: bool,
    pub run_failed: bool,
    pub validation_available: bool,
    pub export_available: bool,
    pub evidence_available: bool,
    pub reload_verified: bool,
    pub reload_mismatch: bool,
}

/// Status of one visible presenter-guide step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DemoGuideStepStatus {
    NotStarted,
    Ready,
    Active,
    Complete,
    Blocked,
    Failed,
}

impl DemoGuideStepStatus {
    pub const fn label(self) -> &'static str {
        match self {
            Self::NotStarted => DEMO_STATUS_NOT_STARTED,
            Self::Ready => DEMO_STATUS_READY,
            Self::Active => DEMO_STATUS_ACTIVE,
            Self::Complete => DEMO_STATUS_COMPLETE,
            Self::Blocked => DEMO_STATUS_BLOCKED,
            Self::Failed => DEMO_STATUS_FAILED,
        }
    }
}

/// One rendered guide step derived from explicit demo facts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DemoGuideStep {
    pub id: &'static str,
    pub label: &'static str,
    pub status: DemoGuideStepStatus,
    pub hint: &'static str,
}

/// Presenter guide shown only by the web shell in explicit demo mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DemoGuideModel {
    pub title: &'static str,
    pub steps: Vec<DemoGuideStep>,
}

/// One canonical before/after highlight fact used by the data story model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DemoStoryHighlightFact<'a> {
    pub field: &'a str,
    pub before: &'a str,
    pub after: &'a str,
    pub explanation: &'a str,
}

/// Canonical validation callout fact used by the data story model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DemoValidationCalloutFact<'a> {
    pub title: &'a str,
    pub field: &'a str,
    pub message: &'a str,
}

/// Structured facts for the demo-only before/after story surface.
pub struct DemoDataStoryFacts<'a> {
    pub run_completed: bool,
    pub input_label: &'a str,
    pub output_label: &'a str,
    pub input_rows: usize,
    pub output_rows: Option<usize>,
    pub preview_budget: usize,
    pub highlights: &'a [DemoStoryHighlightFact<'a>],
    pub validation_callout: Option<DemoValidationCalloutFact<'a>>,
}

/// Availability of the data-story surface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DemoDataStoryState {
    Available,
    Unavailable { reason: String },
}

/// Render-ready data-story surface. An unavailable state is explicit and bounded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DemoDataStoryModel {
    pub title: &'static str,
    pub state: DemoDataStoryState,
    pub input_label: String,
    pub output_label: String,
    pub row_summary: String,
    pub highlights: Vec<DemoStoryHighlight>,
    pub validation_callout: Option<DemoValidationCallout>,
    pub boundary: String,
}

/// Render-ready before/after highlight.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DemoStoryHighlight {
    pub field: String,
    pub before: String,
    pub after: String,
    pub explanation: String,
}

/// Render-ready validation callout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DemoValidationCallout {
    pub title: String,
    pub field: String,
    pub message: String,
}

/// Build a deterministic evidence bundle with canonical BLAKE3 fingerprinting.
pub fn demo_evidence_bundle(
    facts: DemoEvidenceBundleFacts<'_>,
) -> Result<DemoEvidenceBundle, DemoEvidenceBundleError> {
    validate_bundle_facts(&facts)?;
    let manifest = demo_evidence_bundle_manifest(&facts);
    let canonical_json =
        serde_json::to_string(&manifest).map_err(|_| DemoEvidenceBundleError::Serialization)?;
    let fingerprint = blake3::hash(canonical_json.as_bytes()).to_hex().to_string();
    let export = DemoEvidenceBundleExport {
        manifest: &manifest,
        fingerprint: fingerprint.as_str(),
    };
    let export_json = serde_json::to_string_pretty(&export)
        .map_err(|_| DemoEvidenceBundleError::Serialization)?;
    let copy_summary = demo_evidence_copy_summary(&manifest, fingerprint.as_str());

    Ok(DemoEvidenceBundle {
        manifest,
        fingerprint,
        export_json,
        copy_summary,
    })
}

/// Derive ordered presenter guide steps from structured demo facts.
pub fn demo_guide_model(facts: DemoGuideFacts) -> DemoGuideModel {
    DemoGuideModel {
        title: DEMO_GUIDE_TITLE,
        steps: vec![
            demo_load_step(facts),
            demo_inspect_step(facts),
            demo_run_step(facts),
            demo_validation_step(facts),
            demo_export_step(facts),
            demo_evidence_step(facts),
            demo_reload_step(facts),
        ],
    }
}

/// Derive a bounded data-story model from canonical story and run facts.
pub fn demo_data_story_model(facts: DemoDataStoryFacts<'_>) -> DemoDataStoryModel {
    if !facts.run_completed {
        return unavailable_data_story(facts, DEMO_DATA_STORY_PENDING_REASON);
    }
    if facts.input_label.trim().is_empty() || facts.output_label.trim().is_empty() {
        return unavailable_data_story(facts, DEMO_DATA_STORY_LABEL_REASON);
    }
    if facts.output_rows.is_none() {
        return unavailable_data_story(facts, DEMO_DATA_STORY_OUTPUT_REASON);
    }
    if facts.highlights.is_empty() || facts.highlights.len() > facts.preview_budget {
        return unavailable_data_story(facts, DEMO_DATA_STORY_BUDGET_REASON);
    }
    for highlight in facts.highlights {
        if highlight.field.trim().is_empty()
            || highlight.before.trim().is_empty()
            || highlight.after.trim().is_empty()
            || highlight.explanation.trim().is_empty()
        {
            return unavailable_data_story(facts, DEMO_DATA_STORY_HIGHLIGHT_REASON);
        }
    }
    let Some(callout) = facts.validation_callout else {
        return unavailable_data_story(facts, DEMO_DATA_STORY_VALIDATION_REASON);
    };
    if callout.title.trim().is_empty()
        || callout.field.trim().is_empty()
        || callout.message.trim().is_empty()
    {
        return unavailable_data_story(facts, DEMO_DATA_STORY_VALIDATION_REASON);
    }

    let output_rows = facts.output_rows.unwrap_or_default();
    DemoDataStoryModel {
        title: DEMO_DATA_STORY_TITLE,
        state: DemoDataStoryState::Available,
        input_label: facts.input_label.trim().to_string(),
        output_label: facts.output_label.trim().to_string(),
        row_summary: format!(
            "{} checked-in rows → {output_rows} transformed rows",
            facts.input_rows
        ),
        highlights: facts
            .highlights
            .iter()
            .map(|highlight| DemoStoryHighlight {
                field: highlight.field.trim().to_string(),
                before: highlight.before.trim().to_string(),
                after: highlight.after.trim().to_string(),
                explanation: highlight.explanation.trim().to_string(),
            })
            .collect(),
        validation_callout: Some(DemoValidationCallout {
            title: callout.title.trim().to_string(),
            field: callout.field.trim().to_string(),
            message: callout.message.trim().to_string(),
        }),
        boundary: DEMO_BOUNDARY_TEXT.to_string(),
    }
}

fn demo_evidence_bundle_manifest(
    facts: &DemoEvidenceBundleFacts<'_>,
) -> DemoEvidenceBundleManifest {
    let mut claims = facts
        .claims
        .iter()
        .map(|claim| claim.trim().to_string())
        .collect::<Vec<_>>();
    claims.sort_unstable();

    DemoEvidenceBundleManifest {
        schema_version: DEMO_BUNDLE_SCHEMA_VERSION,
        fixture_id: facts.fixture_id.trim().to_string(),
        title: facts.title.trim().to_string(),
        run_state: facts.run_state.trim().to_string(),
        processed_rows: demo_count_label(facts.processed_rows, "processed rows"),
        validation_issues: demo_count_label(facts.validation_issues, "validation issues"),
        output_state: demo_available_label(facts.output_available, DEMO_EVIDENCE_OUTPUT_MISSING),
        export_state: demo_available_label(facts.export_available, DEMO_EVIDENCE_EXPORT_BLOCKED),
        report_state: demo_available_label(facts.report_available, DEMO_EVIDENCE_NOT_PRODUCED),
        receipt_state: demo_receipt_label(facts.receipt_kind),
        boundary: DEMO_BOUNDARY_TEXT.to_string(),
        claims,
        fingerprint_algorithm: DEMO_BUNDLE_HASH_ALGORITHM.to_string(),
    }
}

fn validate_bundle_facts(
    facts: &DemoEvidenceBundleFacts<'_>,
) -> Result<(), DemoEvidenceBundleError> {
    validate_required_text(
        facts.fixture_id,
        "fixture_id",
        DemoEvidenceBundleError::MissingFixtureId,
    )?;
    validate_required_text(facts.title, "title", DemoEvidenceBundleError::MissingTitle)?;
    validate_run_state(facts.run_state)?;
    validate_optional_text(facts.receipt_kind, "receipt_kind")?;
    if facts.diagnostic.is_some() {
        return Err(DemoEvidenceBundleError::FreeFormDiagnostics);
    }
    validate_claims(facts.claims)
}

fn validate_required_text(
    value: &str,
    field: &'static str,
    missing_error: DemoEvidenceBundleError,
) -> Result<(), DemoEvidenceBundleError> {
    if value.trim().is_empty() {
        return Err(missing_error);
    }
    validate_sensitive_text(value, field)
}

fn validate_optional_text(
    value: Option<&str>,
    field: &'static str,
) -> Result<(), DemoEvidenceBundleError> {
    match value {
        Some(text) => validate_sensitive_text(text, field),
        None => Ok(()),
    }
}

fn validate_sensitive_text(
    value: &str,
    field: &'static str,
) -> Result<(), DemoEvidenceBundleError> {
    let lowered = value.to_ascii_lowercase();
    if FORBIDDEN_ENDPOINT_MARKERS
        .iter()
        .any(|marker| lowered.contains(marker))
    {
        return Err(DemoEvidenceBundleError::EndpointLikeValue { field });
    }
    if FORBIDDEN_TOKEN_MARKERS
        .iter()
        .any(|marker| lowered.contains(marker))
    {
        return Err(DemoEvidenceBundleError::TokenLikeValue { field });
    }
    Ok(())
}

fn validate_run_state(run_state: &str) -> Result<(), DemoEvidenceBundleError> {
    match run_state.trim() {
        DEMO_BUNDLE_RUN_COMPLETE | DEMO_BUNDLE_RUN_MISSING => Ok(()),
        _ => Err(DemoEvidenceBundleError::UnknownRunState),
    }
}

fn validate_claims(claims: &[&str]) -> Result<(), DemoEvidenceBundleError> {
    for claim in claims {
        let normalized = claim.trim();
        validate_sensitive_text(normalized, "claim")?;
        if !ALLOWED_DEMO_CLAIMS.contains(&normalized) {
            return Err(DemoEvidenceBundleError::UnsupportedClaim);
        }
    }
    Ok(())
}

fn demo_evidence_copy_summary(manifest: &DemoEvidenceBundleManifest, fingerprint: &str) -> String {
    format!(
        "{} evidence bundle: run {}, {}, {}, output {}, export {}, report {}, receipt {}, fingerprint {} {}. {}",
        manifest.title,
        manifest.run_state,
        manifest.processed_rows,
        manifest.validation_issues,
        manifest.output_state,
        manifest.export_state,
        manifest.report_state,
        manifest.receipt_state,
        manifest.fingerprint_algorithm,
        fingerprint,
        manifest.boundary
    )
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

fn demo_load_step(facts: DemoGuideFacts) -> DemoGuideStep {
    if facts.fixture_loaded {
        demo_step(
            DEMO_STEP_LOAD_ID,
            DEMO_STEP_LOAD_LABEL,
            DemoGuideStepStatus::Complete,
            DEMO_HINT_LOAD_COMPLETE,
        )
    } else {
        demo_step(
            DEMO_STEP_LOAD_ID,
            DEMO_STEP_LOAD_LABEL,
            DemoGuideStepStatus::Ready,
            DEMO_HINT_LOAD_READY,
        )
    }
}

fn demo_inspect_step(facts: DemoGuideFacts) -> DemoGuideStep {
    if !facts.fixture_loaded {
        return demo_step(
            DEMO_STEP_INSPECT_ID,
            DEMO_STEP_INSPECT_LABEL,
            DemoGuideStepStatus::Blocked,
            DEMO_HINT_INSPECT_BLOCKED,
        );
    }
    if facts.input_inspected {
        demo_step(
            DEMO_STEP_INSPECT_ID,
            DEMO_STEP_INSPECT_LABEL,
            DemoGuideStepStatus::Complete,
            DEMO_HINT_INSPECT_COMPLETE,
        )
    } else {
        demo_step(
            DEMO_STEP_INSPECT_ID,
            DEMO_STEP_INSPECT_LABEL,
            DemoGuideStepStatus::Ready,
            DEMO_HINT_INSPECT_READY,
        )
    }
}

fn demo_run_step(facts: DemoGuideFacts) -> DemoGuideStep {
    if facts.run_failed {
        return demo_step(
            DEMO_STEP_RUN_ID,
            DEMO_STEP_RUN_LABEL,
            DemoGuideStepStatus::Failed,
            DEMO_HINT_RUN_FAILED,
        );
    }
    if facts.run_completed {
        return demo_step(
            DEMO_STEP_RUN_ID,
            DEMO_STEP_RUN_LABEL,
            DemoGuideStepStatus::Complete,
            DEMO_HINT_RUN_COMPLETE,
        );
    }
    if facts.input_inspected {
        demo_step(
            DEMO_STEP_RUN_ID,
            DEMO_STEP_RUN_LABEL,
            DemoGuideStepStatus::Active,
            DEMO_HINT_RUN_READY,
        )
    } else {
        demo_step(
            DEMO_STEP_RUN_ID,
            DEMO_STEP_RUN_LABEL,
            DemoGuideStepStatus::Blocked,
            DEMO_HINT_RUN_BLOCKED,
        )
    }
}

fn demo_validation_step(facts: DemoGuideFacts) -> DemoGuideStep {
    if facts.validation_available {
        return demo_step(
            DEMO_STEP_VALIDATION_ID,
            DEMO_STEP_VALIDATION_LABEL,
            DemoGuideStepStatus::Complete,
            DEMO_HINT_VALIDATION_COMPLETE,
        );
    }
    if facts.run_completed {
        demo_step(
            DEMO_STEP_VALIDATION_ID,
            DEMO_STEP_VALIDATION_LABEL,
            DemoGuideStepStatus::Blocked,
            DEMO_HINT_VALIDATION_MISSING,
        )
    } else {
        demo_step(
            DEMO_STEP_VALIDATION_ID,
            DEMO_STEP_VALIDATION_LABEL,
            DemoGuideStepStatus::Blocked,
            DEMO_HINT_VALIDATION_BLOCKED,
        )
    }
}

fn demo_export_step(facts: DemoGuideFacts) -> DemoGuideStep {
    if facts.export_available {
        return demo_step(
            DEMO_STEP_EXPORT_ID,
            DEMO_STEP_EXPORT_LABEL,
            DemoGuideStepStatus::Complete,
            DEMO_HINT_EXPORT_COMPLETE,
        );
    }
    if facts.run_completed {
        demo_step(
            DEMO_STEP_EXPORT_ID,
            DEMO_STEP_EXPORT_LABEL,
            DemoGuideStepStatus::Ready,
            DEMO_HINT_EXPORT_READY,
        )
    } else {
        demo_step(
            DEMO_STEP_EXPORT_ID,
            DEMO_STEP_EXPORT_LABEL,
            DemoGuideStepStatus::Blocked,
            DEMO_HINT_EXPORT_BLOCKED,
        )
    }
}

fn demo_evidence_step(facts: DemoGuideFacts) -> DemoGuideStep {
    if facts.evidence_available {
        return demo_step(
            DEMO_STEP_EVIDENCE_ID,
            DEMO_STEP_EVIDENCE_LABEL,
            DemoGuideStepStatus::Complete,
            DEMO_HINT_EVIDENCE_COMPLETE,
        );
    }
    if facts.run_completed {
        demo_step(
            DEMO_STEP_EVIDENCE_ID,
            DEMO_STEP_EVIDENCE_LABEL,
            DemoGuideStepStatus::Ready,
            DEMO_HINT_EVIDENCE_READY,
        )
    } else {
        demo_step(
            DEMO_STEP_EVIDENCE_ID,
            DEMO_STEP_EVIDENCE_LABEL,
            DemoGuideStepStatus::Blocked,
            DEMO_HINT_EVIDENCE_BLOCKED,
        )
    }
}

fn demo_reload_step(facts: DemoGuideFacts) -> DemoGuideStep {
    if facts.reload_mismatch {
        return demo_step(
            DEMO_STEP_RELOAD_ID,
            DEMO_STEP_RELOAD_LABEL,
            DemoGuideStepStatus::Failed,
            DEMO_HINT_RELOAD_FAILED,
        );
    }
    if facts.reload_verified {
        return demo_step(
            DEMO_STEP_RELOAD_ID,
            DEMO_STEP_RELOAD_LABEL,
            DemoGuideStepStatus::Complete,
            DEMO_HINT_RELOAD_COMPLETE,
        );
    }
    if facts.export_available || facts.evidence_available {
        demo_step(
            DEMO_STEP_RELOAD_ID,
            DEMO_STEP_RELOAD_LABEL,
            DemoGuideStepStatus::Ready,
            DEMO_HINT_RELOAD_READY,
        )
    } else {
        demo_step(
            DEMO_STEP_RELOAD_ID,
            DEMO_STEP_RELOAD_LABEL,
            DemoGuideStepStatus::Blocked,
            DEMO_HINT_RELOAD_BLOCKED,
        )
    }
}

fn demo_step(
    id: &'static str,
    label: &'static str,
    status: DemoGuideStepStatus,
    hint: &'static str,
) -> DemoGuideStep {
    DemoGuideStep {
        id,
        label,
        status,
        hint,
    }
}

fn unavailable_data_story(
    facts: DemoDataStoryFacts<'_>,
    reason: &'static str,
) -> DemoDataStoryModel {
    DemoDataStoryModel {
        title: DEMO_DATA_STORY_TITLE,
        state: DemoDataStoryState::Unavailable {
            reason: reason.to_string(),
        },
        input_label: facts.input_label.trim().to_string(),
        output_label: facts.output_label.trim().to_string(),
        row_summary: demo_data_story_row_summary(facts.input_rows, facts.output_rows),
        highlights: Vec::new(),
        validation_callout: None,
        boundary: DEMO_BOUNDARY_TEXT.to_string(),
    }
}

fn demo_data_story_row_summary(input_rows: usize, output_rows: Option<usize>) -> String {
    match output_rows {
        Some(value) => format!("{input_rows} checked-in rows → {value} transformed rows"),
        None => format!("{input_rows} checked-in rows → transformed output unavailable"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE_ID: &str = "true-e2e-demo";
    const DEMO_TITLE: &str = "True E2E Demo Readiness";
    const PROCESSED_ROWS: usize = 3;
    const VALIDATION_ISSUES: usize = 1;
    const BLAKE3_HEX_LENGTH: usize = 64;
    const PREVIEW_BUDGET: usize = 3;
    const INPUT_ROWS: usize = 3;
    const OUTPUT_ROWS: usize = 3;
    const FIRST_HIGHLIGHT_FIELD: &str = "name";

    fn complete_bundle_facts() -> DemoEvidenceBundleFacts<'static> {
        DemoEvidenceBundleFacts {
            fixture_id: FIXTURE_ID,
            title: DEMO_TITLE,
            run_state: DEMO_BUNDLE_RUN_COMPLETE,
            processed_rows: Some(PROCESSED_ROWS),
            validation_issues: Some(VALIDATION_ISSUES),
            output_available: true,
            export_available: true,
            report_available: false,
            receipt_kind: None,
            claims: &[
                "local-fixture",
                "execution",
                "validation",
                "export",
                "reload",
            ],
            diagnostic: None,
        }
    }

    fn guide_facts() -> DemoGuideFacts {
        DemoGuideFacts {
            fixture_loaded: true,
            input_inspected: true,
            run_completed: true,
            run_failed: false,
            validation_available: true,
            export_available: true,
            evidence_available: true,
            reload_verified: true,
            reload_mismatch: false,
        }
    }

    fn story_highlights() -> Vec<DemoStoryHighlightFact<'static>> {
        vec![
            DemoStoryHighlightFact {
                field: FIRST_HIGHLIGHT_FIELD,
                before: " Ada Lovelace ",
                after: "ADA LOVELACE",
                explanation: "Whitespace is removed and names become scan-friendly.",
            },
            DemoStoryHighlightFact {
                field: "email",
                before: " ADA@Example.COM ",
                after: "ada@example.com",
                explanation: "Email addresses are trimmed and lowercased before export.",
            },
            DemoStoryHighlightFact {
                field: "status",
                before: " inactive ",
                after: "inactive",
                explanation: "The inactive status remains visible for validation review.",
            },
        ]
    }

    fn validation_callout() -> DemoValidationCalloutFact<'static> {
        DemoValidationCalloutFact {
            title: "Intentional inactive-status handoff",
            field: "status",
            message: "One inactive customer remains as the local validation moment.",
        }
    }

    fn data_story_facts<'a>(
        highlights: &'a [DemoStoryHighlightFact<'static>],
    ) -> DemoDataStoryFacts<'a> {
        DemoDataStoryFacts {
            run_completed: true,
            input_label: "Dirty checked-in input",
            output_label: "Transformed local output",
            input_rows: INPUT_ROWS,
            output_rows: Some(OUTPUT_ROWS),
            preview_budget: PREVIEW_BUDGET,
            highlights,
            validation_callout: Some(validation_callout()),
        }
    }

    #[test]
    fn evidence_bundle_is_deterministic_and_bounded() {
        let first = demo_evidence_bundle(complete_bundle_facts())
            .expect("complete local demo facts should bundle");
        let second = demo_evidence_bundle(complete_bundle_facts())
            .expect("same local demo facts should bundle again");
        let parsed: serde_json::Value = serde_json::from_str(&first.export_json)
            .expect("bundle export should be parseable JSON");

        assert_eq!(first.fingerprint, second.fingerprint);
        assert_eq!(first.fingerprint.len(), BLAKE3_HEX_LENGTH);
        assert_eq!(
            first.manifest.fingerprint_algorithm,
            DEMO_BUNDLE_HASH_ALGORITHM
        );
        assert_eq!(first.manifest.report_state, DEMO_EVIDENCE_NOT_PRODUCED);
        assert!(first.manifest.boundary.contains("Local fixture only"));
        assert_eq!(parsed["manifest"]["fixture_id"], FIXTURE_ID);
        assert_eq!(parsed["fingerprint"], first.fingerprint);
        assert!(first.copy_summary.contains(DEMO_BUNDLE_HASH_ALGORITHM));
        assert!(!first.export_json.contains("live-connector"));
    }

    #[test]
    fn evidence_bundle_records_missing_report_and_receipt_states() {
        let bundle = demo_evidence_bundle(complete_bundle_facts())
            .expect("missing browser report and receipt are explicit states");

        assert_eq!(bundle.manifest.report_state, DEMO_EVIDENCE_NOT_PRODUCED);
        assert_eq!(bundle.manifest.receipt_state, DEMO_EVIDENCE_RECEIPT_MISSING);
        assert!(bundle.copy_summary.contains(DEMO_EVIDENCE_RECEIPT_MISSING));
    }

    #[test]
    fn evidence_bundle_rejects_blank_fixture_identity() {
        let mut facts = complete_bundle_facts();
        facts.fixture_id = " ";

        let error = demo_evidence_bundle(facts).expect_err("blank fixture id should fail");

        assert_eq!(error, DemoEvidenceBundleError::MissingFixtureId);
    }

    #[test]
    fn evidence_bundle_rejects_unknown_run_state() {
        let mut facts = complete_bundle_facts();
        facts.run_state = "success-ish";

        let error = demo_evidence_bundle(facts).expect_err("unknown run state should fail");

        assert_eq!(error, DemoEvidenceBundleError::UnknownRunState);
    }

    #[test]
    fn evidence_bundle_rejects_endpoint_like_values() {
        let mut facts = complete_bundle_facts();
        facts.title = "Demo at https://example.invalid";

        let error = demo_evidence_bundle(facts).expect_err("endpoint-like text should fail");

        assert!(matches!(
            error,
            DemoEvidenceBundleError::EndpointLikeValue { field } if field == "title"
        ));
    }

    #[test]
    fn evidence_bundle_rejects_token_like_values() {
        let mut facts = complete_bundle_facts();
        facts.receipt_kind = Some("success token handoff");

        let error = demo_evidence_bundle(facts).expect_err("token-like text should fail");

        assert!(matches!(
            error,
            DemoEvidenceBundleError::TokenLikeValue { field } if field == "receipt_kind"
        ));
    }

    #[test]
    fn evidence_bundle_rejects_unsupported_live_readiness_claims() {
        let mut facts = complete_bundle_facts();
        facts.claims = &["local-fixture", "live-connector"];

        let error = demo_evidence_bundle(facts).expect_err("live claim should fail");

        assert_eq!(error, DemoEvidenceBundleError::UnsupportedClaim);
    }

    #[test]
    fn evidence_bundle_rejects_free_form_diagnostics() {
        let mut facts = complete_bundle_facts();
        facts.diagnostic = Some("free-form stack trace or raw page text");

        let error = demo_evidence_bundle(facts).expect_err("diagnostic text should fail");

        assert_eq!(error, DemoEvidenceBundleError::FreeFormDiagnostics);
    }

    #[test]
    fn guide_model_marks_completed_demo_path() {
        let guide = demo_guide_model(guide_facts());

        assert_eq!(guide.title, DEMO_GUIDE_TITLE);
        assert!(guide
            .steps
            .iter()
            .all(|step| { matches!(step.status, DemoGuideStepStatus::Complete) }));
        assert!(guide
            .steps
            .iter()
            .any(|step| step.id == DEMO_STEP_RELOAD_ID));
    }

    #[test]
    fn guide_model_blocks_later_steps_without_fixture() {
        let guide = demo_guide_model(DemoGuideFacts {
            fixture_loaded: false,
            input_inspected: false,
            run_completed: false,
            run_failed: false,
            validation_available: false,
            export_available: false,
            evidence_available: false,
            reload_verified: false,
            reload_mismatch: false,
        });

        let load = guide.steps.iter().find(|step| step.id == DEMO_STEP_LOAD_ID);
        let run = guide.steps.iter().find(|step| step.id == DEMO_STEP_RUN_ID);

        assert!(matches!(load, Some(step) if step.status == DemoGuideStepStatus::Ready));
        assert!(matches!(run, Some(step) if step.status == DemoGuideStepStatus::Blocked));
    }

    #[test]
    fn guide_model_fails_closed_for_failed_run_and_reload_mismatch() {
        let guide = demo_guide_model(DemoGuideFacts {
            run_failed: true,
            reload_mismatch: true,
            reload_verified: false,
            ..guide_facts()
        });
        let run = guide.steps.iter().find(|step| step.id == DEMO_STEP_RUN_ID);
        let reload = guide
            .steps
            .iter()
            .find(|step| step.id == DEMO_STEP_RELOAD_ID);

        assert!(matches!(run, Some(step) if step.status == DemoGuideStepStatus::Failed));
        assert!(matches!(reload, Some(step) if step.status == DemoGuideStepStatus::Failed));
    }

    #[test]
    fn data_story_model_renders_canonical_before_after_and_validation() {
        let highlights = story_highlights();
        let story = demo_data_story_model(data_story_facts(&highlights));

        assert_eq!(story.title, DEMO_DATA_STORY_TITLE);
        assert!(matches!(story.state, DemoDataStoryState::Available));
        assert!(story.row_summary.contains("3 checked-in rows"));
        assert_eq!(story.highlights.len(), highlights.len());
        assert_eq!(
            story.highlights.first().map(|item| item.field.as_str()),
            Some(FIRST_HIGHLIGHT_FIELD)
        );
        assert!(matches!(story.validation_callout, Some(callout) if callout.field == "status"));
    }

    #[test]
    fn data_story_model_fails_closed_until_run_completes() {
        let highlights = story_highlights();
        let story = demo_data_story_model(DemoDataStoryFacts {
            run_completed: false,
            ..data_story_facts(&highlights)
        });

        assert!(matches!(
            story.state,
            DemoDataStoryState::Unavailable { ref reason }
                if reason == DEMO_DATA_STORY_PENDING_REASON
        ));
        assert!(story.highlights.is_empty());
    }

    #[test]
    fn data_story_model_rejects_missing_columns_or_malformed_rows() {
        let mut highlights = story_highlights();
        let first = highlights
            .first_mut()
            .expect("test highlight fixture should be present");
        first.field = " ";

        let story = demo_data_story_model(data_story_facts(&highlights));

        assert!(matches!(
            story.state,
            DemoDataStoryState::Unavailable { ref reason }
                if reason == DEMO_DATA_STORY_HIGHLIGHT_REASON
        ));
    }

    #[test]
    fn data_story_model_rejects_absent_validation_details() {
        let highlights = story_highlights();
        let story = demo_data_story_model(DemoDataStoryFacts {
            validation_callout: None,
            ..data_story_facts(&highlights)
        });

        assert!(matches!(
            story.state,
            DemoDataStoryState::Unavailable { ref reason }
                if reason == DEMO_DATA_STORY_VALIDATION_REASON
        ));
    }

    #[test]
    fn data_story_model_rejects_preview_budget_overflow() {
        let highlights = story_highlights();
        let story = demo_data_story_model(DemoDataStoryFacts {
            preview_budget: VALIDATION_ISSUES,
            ..data_story_facts(&highlights)
        });

        assert!(matches!(
            story.state,
            DemoDataStoryState::Unavailable { ref reason }
                if reason == DEMO_DATA_STORY_BUDGET_REASON
        ));
    }
}
