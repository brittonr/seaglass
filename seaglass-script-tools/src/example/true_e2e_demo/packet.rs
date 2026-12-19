use seaglass_content_identity::{
    fingerprint_contract_validated_artifact, ContractValidatedArtifactFingerprintInput,
    DomainSeparatedFingerprint, FingerprintDomain,
};
use serde::Serialize;

pub const DEFAULT_OUTPUT_ROOT: &str = ".seaglass-test-tmp/true-e2e-demo";
pub const DEFAULT_OUTPUT_CSV: &str = ".seaglass-test-tmp/true-e2e-demo/output.csv";
pub const DEFAULT_REPORT_JSON: &str = ".seaglass-test-tmp/true-e2e-demo/report.json";
pub const DEFAULT_RECEIPT_JSON: &str = ".seaglass-test-tmp/true-e2e-demo/receipt.json";
pub const DEFAULT_PACKET_JSON: &str = ".seaglass-test-tmp/true-e2e-demo/packet.json";
pub const DEFAULT_PACKET_MARKDOWN: &str = ".seaglass-test-tmp/true-e2e-demo/packet.md";
pub const EXPECTED_OUTPUT_CSV: &str = "examples/true-e2e-demo/expected-output.csv";
pub const EXPECTED_REPORT_FACTS_JSON: &str = "examples/true-e2e-demo/expected-report-facts.json";
pub const FIXTURE_ID: &str = "true-e2e-demo";
pub const INPUT_CSV: &str = "examples/true-e2e-demo/input.csv";
pub const PIPELINE_NCL: &str = "examples/true-e2e-demo/pipeline.ncl";

const BROWSER_RAIL_NOT_RUN_REASON: &str = "browser rail not provided";
const CONTRACT_IDENTITY: &str = "examples/true-e2e-demo#evidence-packet-v1";
const EMPTY_DISPLAY: &str = "(none)";
const FIXTURE_DIR: &str = "examples/true-e2e-demo";
const JSON_CONTENT_TYPE: &str = "application/json";
const LOCAL_FIXTURE_BOUNDARY: &str = "local fixture only; not public production readiness";
const PACKET_SCHEMA_VERSION: u32 = 1;
const PATH_SEPARATOR: &str = "/";

const DEFAULT_ALLOWED_CLAIMS: &[&str] = &[
    "local-fixture-execution",
    "export-reload-confidence",
    "reviewer-handoff",
];
const OUT_OF_SCOPE_CLAIMS: &[&str] = &[
    "live connectors",
    "cloud deployment",
    "collaboration",
    "large-data stress",
    "broad browser/device support",
    "public production",
];

const FIELD_BACKEND: &str = "backend";
const FIELD_NODES_EXECUTED: &str = "nodes_executed";
const FIELD_OUTPUT_PATH: &str = "output_path";
const FIELD_PLAN_OUTCOME_STATUS: &str = "plan_outcome.status";
const FIELD_RECEIPT_AVAILABLE: &str = "receipt.available";
const FIELD_RECEIPT_KIND: &str = "receipt.kind";
const FIELD_SCHEMA_VERSION: &str = "schema_version";
const FIELD_STATUS: &str = "status";
const FIELD_VALIDATION_ERRORS: &str = "validation_errors";
const FIELD_VALIDATION_WARNINGS: &str = "validation_warnings";
const RECEIPT_FIELD_RUN_ID: &str = "run_id";
const RECEIPT_FIELD_OUTPUT_DIGEST_HEX: &str = "output_digest.hex";
const RECEIPT_SOURCE_ARTIFACT_FIELD: &str = "facts.file_artifacts.source.artifact_identity";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrowserEvidenceStatus {
    Missing,
    Present,
    Blocked,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowserEvidenceInput<'a> {
    pub status: BrowserEvidenceStatus,
    pub success_screenshot_path: Option<&'a str>,
    pub failure_bundle_path: Option<&'a str>,
    pub export_paths: Vec<&'a str>,
    pub browser_command: Option<&'a str>,
    pub blocked_reason: Option<&'a str>,
}

impl BrowserEvidenceInput<'_> {
    pub fn missing() -> Self {
        Self {
            status: BrowserEvidenceStatus::Missing,
            success_screenshot_path: None,
            failure_bundle_path: None,
            export_paths: Vec::new(),
            browser_command: None,
            blocked_reason: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct PacketInput<'a> {
    pub output_root: &'a str,
    pub input_csv_path: &'a str,
    pub pipeline_path: &'a str,
    pub expected_output_path: &'a str,
    pub expected_report_facts_path: &'a str,
    pub output_csv_path: &'a str,
    pub report_json_path: &'a str,
    pub receipt_json_path: Option<&'a str>,
    pub packet_json_path: &'a str,
    pub packet_markdown_path: &'a str,
    pub input_csv: &'a str,
    pub pipeline_ncl: &'a str,
    pub expected_output_csv: &'a str,
    pub expected_report_facts_json: &'a str,
    pub output_csv: &'a str,
    pub report_json: &'a str,
    pub receipt_json: Option<&'a str>,
    pub browser_evidence: BrowserEvidenceInput<'a>,
    pub support_claims: Vec<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PacketOutput {
    pub json: String,
    pub markdown: String,
    pub fingerprint: DomainSeparatedFingerprint,
}

#[derive(Debug, thiserror::Error)]
pub enum PacketError {
    #[error("path field {field} must not be empty")]
    EmptyPath { field: &'static str },
    #[error("content field {field} must not be empty")]
    EmptyContent { field: &'static str },
    #[error(
        "generated artifact {field} must not be written inside checked-in fixture directory: {path}"
    )]
    GeneratedArtifactInFixture { field: &'static str, path: String },
    #[error("generated artifact {field} must be under output root {output_root}: {path}")]
    ArtifactOutsideOutputRoot {
        field: &'static str,
        path: String,
        output_root: String,
    },
    #[error("generated output CSV is stale: actual_len={actual_len} expected_len={expected_len}")]
    OutputMismatch {
        actual_len: usize,
        expected_len: usize,
    },
    #[error("{field} contains malformed JSON: {source}")]
    MalformedJson {
        field: &'static str,
        source: serde_json::Error,
    },
    #[error("report field {field} mismatch: expected {expected}, got {actual}")]
    ReportMismatch {
        field: &'static str,
        expected: String,
        actual: String,
    },
    #[error("report field {field} is missing or empty")]
    MissingReportField { field: &'static str },
    #[error("receipt field {field} is missing or empty")]
    MissingReceiptField { field: &'static str },
    #[error("receipt source fixture mismatch: expected {expected}, got {actual}")]
    WrongFixtureIdentity { expected: String, actual: String },
    #[error("support claim is unsupported for this packet: {claim}")]
    UnsupportedClaim { claim: String },
    #[error("browser evidence status blocked requires a reason")]
    MissingBlockedReason,
    #[error("packet serialization failed: {0}")]
    Serialization(String),
    #[error("packet fingerprint failed: {0}")]
    Fingerprint(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PacketDocument {
    pub schema_version: u32,
    pub fixture_id: String,
    pub content_type: String,
    pub manifest: PacketManifest,
    pub fingerprint: DomainSeparatedFingerprint,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PacketManifest {
    pub support_boundary: String,
    pub checked_in_fixtures: CheckedInFixtures,
    pub generated_artifacts: GeneratedArtifacts,
    pub report_facts: ReportFacts,
    pub receipt: ReceiptFacts,
    pub browser: BrowserEvidence,
    pub allowed_claims: Vec<String>,
    pub out_of_scope_claims: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CheckedInFixtures {
    pub input_csv: String,
    pub pipeline_ncl: String,
    pub expected_output_csv: String,
    pub expected_report_facts_json: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct GeneratedArtifacts {
    pub output_root: String,
    pub output_csv: String,
    pub report_json: String,
    pub receipt_json: EvidenceField,
    pub packet_json: String,
    pub packet_markdown: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ReportFacts {
    pub schema_version: String,
    pub status: String,
    pub backend: String,
    pub nodes_executed: String,
    pub validation_errors: String,
    pub validation_warnings: String,
    pub plan_outcome_status: String,
    pub output_path: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ReceiptFacts {
    pub state: EvidenceState,
    pub path: Option<String>,
    pub run_id: Option<String>,
    pub output_digest_hex: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BrowserEvidence {
    pub status: EvidenceState,
    pub success_screenshot: EvidenceField,
    pub failure_bundle: EvidenceField,
    pub exports: Vec<EvidenceField>,
    pub browser_command: EvidenceField,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct EvidenceField {
    pub state: EvidenceState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceState {
    Present,
    Missing,
    Blocked,
}

pub fn build_packet(input: PacketInput<'_>) -> Result<PacketOutput, PacketError> {
    validate_paths(&input)?;
    validate_content("input_csv", input.input_csv)?;
    validate_content("pipeline_ncl", input.pipeline_ncl)?;
    validate_content("expected_output_csv", input.expected_output_csv)?;
    validate_output_matches(input.output_csv, input.expected_output_csv)?;
    let expected_report = parse_json(
        FIELD_EXPECTED_REPORT_FACTS_JSON,
        input.expected_report_facts_json,
    )?;
    let report = parse_json(FIELD_REPORT_JSON, input.report_json)?;
    let report_facts = validate_report(&report, &expected_report)?;
    let receipt = validate_receipt(input.receipt_json_path, input.receipt_json)?;
    let browser = validate_browser_evidence(&input.browser_evidence)?;
    let allowed_claims = validate_claims(&input.support_claims)?;

    let manifest = PacketManifest {
        support_boundary: LOCAL_FIXTURE_BOUNDARY.to_owned(),
        checked_in_fixtures: CheckedInFixtures {
            input_csv: input.input_csv_path.to_owned(),
            pipeline_ncl: input.pipeline_path.to_owned(),
            expected_output_csv: input.expected_output_path.to_owned(),
            expected_report_facts_json: input.expected_report_facts_path.to_owned(),
        },
        generated_artifacts: GeneratedArtifacts {
            output_root: input.output_root.to_owned(),
            output_csv: input.output_csv_path.to_owned(),
            report_json: input.report_json_path.to_owned(),
            receipt_json: evidence_path(input.receipt_json_path, "receipt was not requested"),
            packet_json: input.packet_json_path.to_owned(),
            packet_markdown: input.packet_markdown_path.to_owned(),
        },
        report_facts,
        receipt,
        browser,
        allowed_claims,
        out_of_scope_claims: OUT_OF_SCOPE_CLAIMS
            .iter()
            .map(ToString::to_string)
            .collect(),
    };
    let fingerprint = fingerprint_manifest(&manifest)?;
    let document = PacketDocument {
        schema_version: PACKET_SCHEMA_VERSION,
        fixture_id: FIXTURE_ID.to_owned(),
        content_type: JSON_CONTENT_TYPE.to_owned(),
        manifest,
        fingerprint: fingerprint.clone(),
    };
    let json = serde_json::to_string_pretty(&document)
        .map_err(|error| PacketError::Serialization(error.to_string()))?;
    let markdown = render_markdown(&document);
    Ok(PacketOutput {
        json,
        markdown,
        fingerprint,
    })
}

const FIELD_EXPECTED_REPORT_FACTS_JSON: &str = "expected_report_facts_json";
const FIELD_REPORT_JSON: &str = "report_json";

fn validate_paths(input: &PacketInput<'_>) -> Result<(), PacketError> {
    validate_path("output_root", input.output_root)?;
    validate_path("input_csv_path", input.input_csv_path)?;
    validate_path("pipeline_path", input.pipeline_path)?;
    validate_path("expected_output_path", input.expected_output_path)?;
    validate_path(
        "expected_report_facts_path",
        input.expected_report_facts_path,
    )?;
    validate_generated_path("output_csv_path", input.output_csv_path, input.output_root)?;
    validate_generated_path(
        "report_json_path",
        input.report_json_path,
        input.output_root,
    )?;
    validate_generated_path(
        "packet_json_path",
        input.packet_json_path,
        input.output_root,
    )?;
    validate_generated_path(
        "packet_markdown_path",
        input.packet_markdown_path,
        input.output_root,
    )?;
    if let Some(path) = input.receipt_json_path {
        validate_generated_path("receipt_json_path", path, input.output_root)?;
    }
    validate_optional_external_path(
        "success_screenshot_path",
        input.browser_evidence.success_screenshot_path,
    )?;
    validate_optional_external_path(
        "failure_bundle_path",
        input.browser_evidence.failure_bundle_path,
    )?;
    for path in &input.browser_evidence.export_paths {
        validate_optional_external_path("browser_export_path", Some(*path))?;
    }
    Ok(())
}

fn validate_path(field: &'static str, path: &str) -> Result<(), PacketError> {
    if normalize_path(path).is_empty() {
        return Err(PacketError::EmptyPath { field });
    }
    Ok(())
}

fn validate_content(field: &'static str, content: &str) -> Result<(), PacketError> {
    if content.trim().is_empty() {
        return Err(PacketError::EmptyContent { field });
    }
    Ok(())
}

fn validate_generated_path(
    field: &'static str,
    path: &str,
    output_root: &str,
) -> Result<(), PacketError> {
    validate_path(field, path)?;
    if is_in_fixture_dir(path) {
        return Err(PacketError::GeneratedArtifactInFixture {
            field,
            path: path.to_owned(),
        });
    }
    if !is_under_path(path, output_root) {
        return Err(PacketError::ArtifactOutsideOutputRoot {
            field,
            path: path.to_owned(),
            output_root: output_root.to_owned(),
        });
    }
    Ok(())
}

fn validate_optional_external_path(
    field: &'static str,
    path: Option<&str>,
) -> Result<(), PacketError> {
    let Some(path) = path else {
        return Ok(());
    };
    validate_path(field, path)?;
    if is_in_fixture_dir(path) {
        return Err(PacketError::GeneratedArtifactInFixture {
            field,
            path: path.to_owned(),
        });
    }
    Ok(())
}

fn normalize_path(path: &str) -> String {
    path.trim()
        .replace('\\', PATH_SEPARATOR)
        .trim_end_matches(PATH_SEPARATOR)
        .to_owned()
}

fn is_under_path(path: &str, root: &str) -> bool {
    let path = normalize_path(path);
    let root = normalize_path(root);
    path == root || path.starts_with(&format!("{root}{PATH_SEPARATOR}"))
}

fn is_in_fixture_dir(path: &str) -> bool {
    let path = normalize_path(path);
    path == FIXTURE_DIR
        || path.starts_with(&format!("{FIXTURE_DIR}{PATH_SEPARATOR}"))
        || path.contains(&format!("{PATH_SEPARATOR}{FIXTURE_DIR}{PATH_SEPARATOR}"))
}

fn validate_output_matches(actual: &str, expected: &str) -> Result<(), PacketError> {
    if actual == expected {
        return Ok(());
    }
    Err(PacketError::OutputMismatch {
        actual_len: actual.len(),
        expected_len: expected.len(),
    })
}

fn parse_json(field: &'static str, text: &str) -> Result<serde_json::Value, PacketError> {
    serde_json::from_str(text).map_err(|source| PacketError::MalformedJson { field, source })
}

fn validate_report(
    report: &serde_json::Value,
    expected: &serde_json::Value,
) -> Result<ReportFacts, PacketError> {
    compare_json_field(
        report,
        expected,
        FIELD_SCHEMA_VERSION,
        &[FIELD_SCHEMA_VERSION],
    )?;
    compare_json_field(report, expected, FIELD_STATUS, &[FIELD_STATUS])?;
    compare_json_field(report, expected, FIELD_BACKEND, &[FIELD_BACKEND])?;
    compare_json_field(
        report,
        expected,
        FIELD_NODES_EXECUTED,
        &[FIELD_NODES_EXECUTED],
    )?;
    compare_json_field(
        report,
        expected,
        FIELD_VALIDATION_ERRORS,
        &[FIELD_VALIDATION_ERRORS],
    )?;
    compare_json_field(
        report,
        expected,
        FIELD_VALIDATION_WARNINGS,
        &[FIELD_VALIDATION_WARNINGS],
    )?;
    compare_report_to_expected_scalar(
        report,
        &["plan_outcome", "status"],
        expected,
        &["plan_outcome_status"],
        FIELD_PLAN_OUTCOME_STATUS,
    )?;
    compare_report_to_expected_scalar(
        report,
        &["receipt", "available"],
        expected,
        &["receipt_available"],
        FIELD_RECEIPT_AVAILABLE,
    )?;
    compare_report_to_expected_scalar(
        report,
        &["receipt", "kind"],
        expected,
        &["receipt_kind"],
        FIELD_RECEIPT_KIND,
    )?;
    let output_path = required_string(report, &["output_path"], FIELD_OUTPUT_PATH)?;

    Ok(ReportFacts {
        schema_version: scalar_string(required_value(
            report,
            &[FIELD_SCHEMA_VERSION],
            FIELD_SCHEMA_VERSION,
        )?),
        status: scalar_string(required_value(report, &[FIELD_STATUS], FIELD_STATUS)?),
        backend: scalar_string(required_value(report, &[FIELD_BACKEND], FIELD_BACKEND)?),
        nodes_executed: scalar_string(required_value(
            report,
            &[FIELD_NODES_EXECUTED],
            FIELD_NODES_EXECUTED,
        )?),
        validation_errors: scalar_string(required_value(
            report,
            &[FIELD_VALIDATION_ERRORS],
            FIELD_VALIDATION_ERRORS,
        )?),
        validation_warnings: scalar_string(required_value(
            report,
            &[FIELD_VALIDATION_WARNINGS],
            FIELD_VALIDATION_WARNINGS,
        )?),
        plan_outcome_status: required_string(
            report,
            &["plan_outcome", "status"],
            FIELD_PLAN_OUTCOME_STATUS,
        )?,
        output_path,
    })
}

fn compare_json_field(
    report: &serde_json::Value,
    expected: &serde_json::Value,
    field: &'static str,
    path: &[&str],
) -> Result<(), PacketError> {
    compare_report_to_expected_scalar(report, path, expected, path, field)
}

fn compare_report_to_expected_scalar(
    report: &serde_json::Value,
    report_path: &[&str],
    expected: &serde_json::Value,
    expected_path: &[&str],
    field: &'static str,
) -> Result<(), PacketError> {
    let actual_value = required_value(report, report_path, field)?;
    let expected_value = required_value(expected, expected_path, field)?;
    let actual = scalar_string(actual_value);
    let expected = scalar_string(expected_value);
    if actual == expected {
        return Ok(());
    }
    Err(PacketError::ReportMismatch {
        field,
        expected,
        actual,
    })
}

fn required_value<'a>(
    value: &'a serde_json::Value,
    path: &[&str],
    field: &'static str,
) -> Result<&'a serde_json::Value, PacketError> {
    let mut cursor = value;
    for segment in path {
        cursor = cursor
            .get(*segment)
            .ok_or(PacketError::MissingReportField { field })?;
    }
    Ok(cursor)
}

fn required_string(
    value: &serde_json::Value,
    path: &[&str],
    field: &'static str,
) -> Result<String, PacketError> {
    let value = required_value(value, path, field)?;
    let Some(text) = value.as_str() else {
        return Err(PacketError::MissingReportField { field });
    };
    if text.trim().is_empty() {
        return Err(PacketError::MissingReportField { field });
    }
    Ok(text.to_owned())
}

fn scalar_string(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(text) => text.clone(),
        serde_json::Value::Bool(value) => value.to_string(),
        serde_json::Value::Number(value) => value.to_string(),
        serde_json::Value::Null => "null".to_owned(),
        other => other.to_string(),
    }
}

fn validate_receipt(
    path: Option<&str>,
    receipt_json: Option<&str>,
) -> Result<ReceiptFacts, PacketError> {
    let Some(path) = path else {
        return Ok(ReceiptFacts {
            state: EvidenceState::Missing,
            path: None,
            run_id: None,
            output_digest_hex: None,
        });
    };
    let Some(text) = receipt_json else {
        return Ok(ReceiptFacts {
            state: EvidenceState::Missing,
            path: Some(path.to_owned()),
            run_id: None,
            output_digest_hex: None,
        });
    };
    let receipt = parse_json("receipt_json", text)?;
    let run_id = required_receipt_string(&receipt, &["run_id"], RECEIPT_FIELD_RUN_ID)?;
    let output_digest_hex = required_receipt_string(
        &receipt,
        &["output_digest", "hex"],
        RECEIPT_FIELD_OUTPUT_DIGEST_HEX,
    )?;
    let source_artifact = source_fixture_artifact(&receipt)?;
    if source_artifact != INPUT_CSV {
        return Err(PacketError::WrongFixtureIdentity {
            expected: INPUT_CSV.to_owned(),
            actual: source_artifact,
        });
    }
    Ok(ReceiptFacts {
        state: EvidenceState::Present,
        path: Some(path.to_owned()),
        run_id: Some(run_id),
        output_digest_hex: Some(output_digest_hex),
    })
}

fn required_receipt_string(
    value: &serde_json::Value,
    path: &[&str],
    field: &'static str,
) -> Result<String, PacketError> {
    let mut cursor = value;
    for segment in path {
        cursor = cursor
            .get(*segment)
            .ok_or(PacketError::MissingReceiptField { field })?;
    }
    let Some(text) = cursor.as_str() else {
        return Err(PacketError::MissingReceiptField { field });
    };
    if text.trim().is_empty() {
        return Err(PacketError::MissingReceiptField { field });
    }
    Ok(text.to_owned())
}

fn source_fixture_artifact(receipt: &serde_json::Value) -> Result<String, PacketError> {
    let artifacts = receipt
        .get("facts")
        .and_then(|facts| facts.get("file_artifacts"))
        .and_then(serde_json::Value::as_array)
        .ok_or(PacketError::MissingReceiptField {
            field: RECEIPT_SOURCE_ARTIFACT_FIELD,
        })?;
    for artifact in artifacts {
        let direction = artifact
            .get("direction")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();
        if direction != "source" {
            continue;
        }
        let identity = artifact
            .get("artifact_identity")
            .and_then(serde_json::Value::as_str)
            .ok_or(PacketError::MissingReceiptField {
                field: RECEIPT_SOURCE_ARTIFACT_FIELD,
            })?;
        return Ok(identity.to_owned());
    }
    Err(PacketError::MissingReceiptField {
        field: RECEIPT_SOURCE_ARTIFACT_FIELD,
    })
}

fn validate_browser_evidence(
    input: &BrowserEvidenceInput<'_>,
) -> Result<BrowserEvidence, PacketError> {
    if input.status == BrowserEvidenceStatus::Blocked
        && input.blocked_reason.unwrap_or_default().trim().is_empty()
    {
        return Err(PacketError::MissingBlockedReason);
    }
    let status = evidence_state(input.status.clone());
    let fallback_reason = input.blocked_reason.unwrap_or(BROWSER_RAIL_NOT_RUN_REASON);
    let exports = if input.export_paths.is_empty() {
        vec![EvidenceField {
            state: status,
            path: None,
            value: None,
            reason: Some(fallback_reason.to_owned()),
        }]
    } else {
        input
            .export_paths
            .iter()
            .map(|path| EvidenceField {
                state: EvidenceState::Present,
                path: Some((*path).to_owned()),
                value: None,
                reason: None,
            })
            .collect()
    };
    Ok(BrowserEvidence {
        status,
        success_screenshot: evidence_path_or_reason(
            input.success_screenshot_path,
            status,
            fallback_reason,
        ),
        failure_bundle: evidence_path_or_reason(input.failure_bundle_path, status, fallback_reason),
        exports,
        browser_command: evidence_value_or_reason(input.browser_command, status, fallback_reason),
    })
}

fn evidence_state(status: BrowserEvidenceStatus) -> EvidenceState {
    match status {
        BrowserEvidenceStatus::Missing => EvidenceState::Missing,
        BrowserEvidenceStatus::Present => EvidenceState::Present,
        BrowserEvidenceStatus::Blocked => EvidenceState::Blocked,
    }
}

fn evidence_path(path: Option<&str>, missing_reason: &str) -> EvidenceField {
    path.map(|path| EvidenceField {
        state: EvidenceState::Present,
        path: Some(path.to_owned()),
        value: None,
        reason: None,
    })
    .unwrap_or_else(|| EvidenceField {
        state: EvidenceState::Missing,
        path: None,
        value: None,
        reason: Some(missing_reason.to_owned()),
    })
}

fn evidence_path_or_reason(
    path: Option<&str>,
    state: EvidenceState,
    reason: &str,
) -> EvidenceField {
    path.map(|path| EvidenceField {
        state: EvidenceState::Present,
        path: Some(path.to_owned()),
        value: None,
        reason: None,
    })
    .unwrap_or_else(|| EvidenceField {
        state,
        path: None,
        value: None,
        reason: Some(reason.to_owned()),
    })
}

fn evidence_value_or_reason(
    value: Option<&str>,
    state: EvidenceState,
    reason: &str,
) -> EvidenceField {
    value
        .map(|value| EvidenceField {
            state: EvidenceState::Present,
            path: None,
            value: Some(value.to_owned()),
            reason: None,
        })
        .unwrap_or_else(|| EvidenceField {
            state,
            path: None,
            value: None,
            reason: Some(reason.to_owned()),
        })
}

fn validate_claims(claims: &[&str]) -> Result<Vec<String>, PacketError> {
    let selected = if claims.is_empty() {
        DEFAULT_ALLOWED_CLAIMS.to_vec()
    } else {
        claims.to_vec()
    };
    for claim in &selected {
        if !DEFAULT_ALLOWED_CLAIMS.contains(claim) {
            return Err(PacketError::UnsupportedClaim {
                claim: (*claim).to_owned(),
            });
        }
    }
    Ok(selected.into_iter().map(str::to_owned).collect())
}

fn fingerprint_manifest(
    manifest: &PacketManifest,
) -> Result<DomainSeparatedFingerprint, PacketError> {
    let canonical = serde_json::to_vec(manifest)
        .map_err(|error| PacketError::Serialization(error.to_string()))?;
    fingerprint_contract_validated_artifact(ContractValidatedArtifactFingerprintInput {
        contract_identity: CONTRACT_IDENTITY,
        domain: FingerprintDomain::ContractValidatedArtifact,
        canonical_bytes: &canonical,
    })
    .map_err(|error| PacketError::Fingerprint(error.to_string()))
}

fn render_markdown(document: &PacketDocument) -> String {
    let manifest = &document.manifest;
    let mut output = String::new();
    output.push_str("# True E2E demo evidence packet\n\n");
    output.push_str(&format!("- fixture: `{}`\n", document.fixture_id));
    output.push_str(&format!("- scope: {}\n", manifest.support_boundary));
    output.push_str(&format!(
        "- fingerprint: `{}` `{}`\n\n",
        document.fingerprint.algorithm, document.fingerprint.digest
    ));
    output.push_str("## Checked-in fixtures\n\n");
    push_markdown_row(
        &mut output,
        "Input CSV",
        &manifest.checked_in_fixtures.input_csv,
    );
    push_markdown_row(
        &mut output,
        "Pipeline",
        &manifest.checked_in_fixtures.pipeline_ncl,
    );
    push_markdown_row(
        &mut output,
        "Expected output",
        &manifest.checked_in_fixtures.expected_output_csv,
    );
    push_markdown_row(
        &mut output,
        "Expected report facts",
        &manifest.checked_in_fixtures.expected_report_facts_json,
    );
    output.push_str("\n## Generated headless artifacts\n\n");
    push_markdown_row(
        &mut output,
        "Output root",
        &manifest.generated_artifacts.output_root,
    );
    push_markdown_row(
        &mut output,
        "Output CSV",
        &manifest.generated_artifacts.output_csv,
    );
    push_markdown_row(
        &mut output,
        "Report JSON",
        &manifest.generated_artifacts.report_json,
    );
    push_markdown_row(
        &mut output,
        "Receipt JSON",
        evidence_field_display(&manifest.generated_artifacts.receipt_json),
    );
    push_markdown_row(
        &mut output,
        "Packet JSON",
        &manifest.generated_artifacts.packet_json,
    );
    push_markdown_row(
        &mut output,
        "Packet Markdown",
        &manifest.generated_artifacts.packet_markdown,
    );
    output.push_str("\n## Report facts\n\n");
    push_markdown_row(&mut output, "Status", &manifest.report_facts.status);
    push_markdown_row(&mut output, "Backend", &manifest.report_facts.backend);
    push_markdown_row(
        &mut output,
        "Nodes executed",
        &manifest.report_facts.nodes_executed,
    );
    push_markdown_row(
        &mut output,
        "Validation errors",
        &manifest.report_facts.validation_errors,
    );
    push_markdown_row(
        &mut output,
        "Validation warnings",
        &manifest.report_facts.validation_warnings,
    );
    output.push_str("\n## Browser evidence\n\n");
    push_markdown_row(
        &mut output,
        "Success screenshot",
        evidence_field_display(&manifest.browser.success_screenshot),
    );
    push_markdown_row(
        &mut output,
        "Failure bundle",
        evidence_field_display(&manifest.browser.failure_bundle),
    );
    let exports = manifest
        .browser
        .exports
        .iter()
        .map(evidence_field_display)
        .collect::<Vec<_>>()
        .join(", ");
    push_markdown_row(&mut output, "Exports/downloads", &exports);
    output.push_str("\n## Boundary\n\n");
    output.push_str("This packet proves only local fixture execution, export/reload confidence, and reviewer handoff for the checked-in demo bundle. It does not prove live connectors, cloud deployment, collaboration, large-data stress, broad browser/device support, or public production readiness.\n");
    output
}

fn push_markdown_row(output: &mut String, label: &str, value: &str) {
    output.push_str("- ");
    output.push_str(label);
    output.push_str(": ");
    output.push_str(value);
    output.push('\n');
}

fn evidence_field_display(field: &EvidenceField) -> &str {
    field
        .path
        .as_deref()
        .or(field.value.as_deref())
        .or(field.reason.as_deref())
        .unwrap_or(EMPTY_DISPLAY)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXPECTED_OUTPUT: &str = "customer_id,name\n1001,ADA\n";
    const INPUT_TEXT: &str = "customer_id,name\n1001,Ada\n";
    const PIPELINE_TEXT: &str = "{ metadata = { name = \"True E2E Demo Readiness\" } }";
    const REPORT_JSON: &str = r#"{
  "schema_version": 1,
  "status": "success",
  "backend": "polars",
  "nodes_executed": 2,
  "validation_errors": 1,
  "validation_warnings": 0,
  "plan_outcome": {"status": "supported"},
  "output_path": ".seaglass-test-tmp/true-e2e-demo/output.csv",
  "receipt": {"available": true, "kind": "success"},
  "error": null
}"#;
    const EXPECTED_REPORT_JSON: &str = r#"{
  "schema_version": 1,
  "status": "success",
  "backend": "polars",
  "nodes_executed": 2,
  "validation_errors": 1,
  "validation_warnings": 0,
  "plan_outcome_status": "supported",
  "receipt_available": true,
  "receipt_kind": "success"
}"#;
    const RECEIPT_JSON: &str = r#"{
  "schema_version": 2,
  "run_id": "demo-run",
  "output_digest": {"algorithm": "blake3-256", "hex": "abc123"},
  "facts": {
    "file_artifacts": [
      {"direction": "sink", "artifact_identity": ".seaglass-test-tmp/true-e2e-demo/output.csv"},
      {"direction": "source", "artifact_identity": "examples/true-e2e-demo/input.csv"}
    ]
  }
}"#;
    const WRONG_FIXTURE_RECEIPT_JSON: &str = r#"{
  "run_id": "demo-run",
  "output_digest": {"hex": "abc123"},
  "facts": {"file_artifacts": [{"direction": "source", "artifact_identity": "examples/other/input.csv"}]}
}"#;

    #[test]
    fn builds_headless_packet_with_missing_browser_evidence() {
        let packet = build_packet(valid_input()).expect("valid packet builds");

        assert!(packet.json.contains("true-e2e-demo"));
        assert!(packet.json.contains("local-fixture-execution"));
        assert!(packet.json.contains("browser rail not provided"));
        assert!(packet.markdown.contains("True E2E demo evidence packet"));
        assert_eq!(packet.fingerprint.algorithm, "blake3-256");
    }

    #[test]
    fn records_browser_artifacts_when_supplied() {
        let mut input = valid_input();
        input.browser_evidence = BrowserEvidenceInput {
            status: BrowserEvidenceStatus::Present,
            success_screenshot_path: Some("target/test-artifacts/true_e2e_demo_success.png"),
            failure_bundle_path: None,
            export_paths: vec!["target/test-artifacts/true-e2e-demo.ncl"],
            browser_command: Some(
                "cargo nextest run -p seaglass-test-harness --test true_e2e_demo",
            ),
            blocked_reason: None,
        };

        let packet = build_packet(input).expect("browser packet builds");

        assert!(packet.json.contains("true_e2e_demo_success.png"));
        assert!(packet.json.contains("true-e2e-demo.ncl"));
    }

    #[test]
    fn rejects_stale_output() {
        let mut input = valid_input();
        input.output_csv = "customer_id,name\n1001,stale\n";

        let error = build_packet(input).expect_err("stale output fails");

        assert!(matches!(error, PacketError::OutputMismatch { .. }));
    }

    #[test]
    fn rejects_malformed_report_json() {
        let mut input = valid_input();
        input.report_json = "not-json";

        let error = build_packet(input).expect_err("malformed report fails");

        assert!(matches!(
            error,
            PacketError::MalformedJson {
                field: FIELD_REPORT_JSON,
                ..
            }
        ));
    }

    #[test]
    fn rejects_wrong_fixture_identity() {
        let mut input = valid_input();
        input.receipt_json = Some(WRONG_FIXTURE_RECEIPT_JSON);

        let error = build_packet(input).expect_err("wrong fixture fails");

        assert!(matches!(error, PacketError::WrongFixtureIdentity { .. }));
    }

    #[test]
    fn rejects_generated_artifacts_inside_fixture_directory() {
        let mut input = valid_input();
        input.output_csv_path = "examples/true-e2e-demo/output.csv";

        let error = build_packet(input).expect_err("fixture output path fails");

        assert!(matches!(
            error,
            PacketError::GeneratedArtifactInFixture { .. }
        ));
    }

    #[test]
    fn rejects_unsupported_support_claims() {
        let mut input = valid_input();
        input.support_claims = vec!["public-production"];

        let error = build_packet(input).expect_err("unsupported claim fails");

        assert!(matches!(error, PacketError::UnsupportedClaim { .. }));
    }

    #[test]
    fn rejects_blocked_browser_evidence_without_reason() {
        let mut input = valid_input();
        input.browser_evidence.status = BrowserEvidenceStatus::Blocked;

        let error = build_packet(input).expect_err("blocked browser evidence needs reason");

        assert!(matches!(error, PacketError::MissingBlockedReason));
    }

    fn valid_input() -> PacketInput<'static> {
        PacketInput {
            output_root: DEFAULT_OUTPUT_ROOT,
            input_csv_path: INPUT_CSV,
            pipeline_path: PIPELINE_NCL,
            expected_output_path: EXPECTED_OUTPUT_CSV,
            expected_report_facts_path: EXPECTED_REPORT_FACTS_JSON,
            output_csv_path: DEFAULT_OUTPUT_CSV,
            report_json_path: DEFAULT_REPORT_JSON,
            receipt_json_path: Some(DEFAULT_RECEIPT_JSON),
            packet_json_path: DEFAULT_PACKET_JSON,
            packet_markdown_path: DEFAULT_PACKET_MARKDOWN,
            input_csv: INPUT_TEXT,
            pipeline_ncl: PIPELINE_TEXT,
            expected_output_csv: EXPECTED_OUTPUT,
            expected_report_facts_json: EXPECTED_REPORT_JSON,
            output_csv: EXPECTED_OUTPUT,
            report_json: REPORT_JSON,
            receipt_json: Some(RECEIPT_JSON),
            browser_evidence: BrowserEvidenceInput::missing(),
            support_claims: Vec::new(),
        }
    }
}
