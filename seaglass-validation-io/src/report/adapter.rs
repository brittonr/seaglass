//! Validation report formatting and publication boundary.
//!
//! r[impl validation.pipeline-report-effect-boundary]

use std::{borrow::Cow, io::Write};

use seaglass_platform::download::escape_csv_formula_field;
use seaglass_platform_core::download::payload::CsvFormulaPolicy;

const CSV_HEADER: [&str; 9] = [
    "node_id",
    "node_name",
    "column",
    "row",
    "original_row",
    "value",
    "condition",
    "message",
    "rule",
];

/// A deterministic validation report payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportPayload {
    bytes: Vec<u8>,
    csv_formula_policy: Option<CsvFormulaPolicy>,
}

impl ReportPayload {
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn csv_formula_policy(&self) -> Option<CsvFormulaPolicy> {
        self.csv_formula_policy
    }
}

/// Format a report as the supported key-value payload.
pub fn format_kv_report(
    report: &seaglass_types::pipeline::ValidationReport,
    timestamp: &str,
) -> ReportPayload {
    ReportPayload {
        bytes: report.format_kv(timestamp).into_bytes(),
        csv_formula_policy: None,
    }
}

/// Format a report as the supported CSV payload.
pub fn format_csv_report(
    report: &seaglass_types::pipeline::ValidationReport,
) -> Result<ReportPayload, ReportFormatError> {
    let mut writer = csv::WriterBuilder::new().from_writer(Vec::new());
    writer
        .write_record(CSV_HEADER)
        .map_err(ReportFormatError::from_csv)?;
    for error in &report.errors {
        let fields = csv_row(error);
        writer
            .write_record(fields.iter().map(|field| field.as_bytes()))
            .map_err(ReportFormatError::from_csv)?;
    }
    for warning in &report.warnings {
        let fields = warning_row(warning);
        writer
            .write_record(fields.iter().map(|field| field.as_bytes()))
            .map_err(ReportFormatError::from_csv)?;
    }
    let bytes = writer
        .into_inner()
        .map_err(|error| ReportFormatError::from_io(error.into_error()))?;
    Ok(ReportPayload {
        bytes,
        csv_formula_policy: Some(CsvFormulaPolicy::Escape),
    })
}

/// A `warn`-mode finding is recorded as text; split out the row and column it names so the
/// CSV columns mean the same thing in every mode. Unrecognized text stays message-only.
fn warning_row(warning: &str) -> [Cow<'_, str>; 9] {
    match seaglass_types::pipeline::validation_report::parse_failed_row_warning(warning) {
        Some(parsed) => {
            let row = parsed.row.to_string();
            [
                Cow::Borrowed(""),
                Cow::Borrowed(""),
                escape_csv_formula_field(parsed.column),
                Cow::Owned(row.clone()),
                Cow::Owned(row),
                Cow::Borrowed(""),
                Cow::Borrowed(""),
                escape_csv_formula_field(parsed.message),
                escape_csv_formula_field(parsed.rule_name),
            ]
        }
        None => {
            let rule = seaglass_types::pipeline::validation_report::parse_warning_rule_name(
                warning,
            )
            .map_or_else(|| Cow::Borrowed(""), escape_csv_formula_field);
            [
                Cow::Borrowed(""),
                Cow::Borrowed(""),
                Cow::Borrowed(""),
                Cow::Borrowed(""),
                Cow::Borrowed(""),
                Cow::Borrowed(""),
                Cow::Borrowed(""),
                escape_csv_formula_field(warning),
                rule,
            ]
        }
    }
}

fn csv_row(
    error: &seaglass_types::pipeline::validation_error::ValidationErrorRecord,
) -> [Cow<'_, str>; 9] {
    match error {
        seaglass_types::pipeline::validation_error::ValidationErrorRecord::RowLevel {
            node_id,
            node_name,
            column,
            row,
            original_row,
            value,
            condition,
            message,
            ..
        } => [
            escape_csv_formula_field(node_id),
            escape_csv_formula_field(node_name),
            escape_csv_formula_field(column),
            row.map_or_else(|| Cow::Borrowed(""), |value| Cow::Owned(value.to_string())),
            original_row.map_or_else(|| Cow::Borrowed(""), |value| Cow::Owned(value.to_string())),
            value
                .as_deref()
                .map_or(Cow::Borrowed("N/A"), escape_csv_formula_field),
            escape_csv_formula_field(condition),
            escape_csv_formula_field(message),
            Cow::Borrowed(""),
        ],
        seaglass_types::pipeline::validation_error::ValidationErrorRecord::AggregateLevel {
            node_id,
            node_name,
            condition,
            message,
            ..
        } => [
            escape_csv_formula_field(node_id),
            escape_csv_formula_field(node_name),
            Cow::Borrowed("aggregate"),
            Cow::Borrowed(""),
            Cow::Borrowed(""),
            Cow::Borrowed("aggregate"),
            escape_csv_formula_field(condition),
            escape_csv_formula_field(message),
            Cow::Borrowed(""),
        ],
    }
}

/// A report publication request with an admitted destination and payload.
pub struct ReportPublicationRequest<'a> {
    pub destination: &'a std::path::Path,
    pub payload: &'a ReportPayload,
}

/// Publication operation that failed before observed completion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportPublicationStage {
    Create,
    Write,
    Flush,
    Commit,
}

/// Structured report publication failure.
#[derive(thiserror::Error, Debug, Clone, PartialEq, Eq)]
#[error("validation report publication {stage:?} failed for {destination}: {reason}")]
pub struct ReportPublicationError {
    pub stage: ReportPublicationStage,
    pub destination: std::path::PathBuf,
    pub reason: String,
}

impl ReportPublicationError {
    fn new(stage: ReportPublicationStage, destination: &std::path::Path, reason: String) -> Self {
        Self {
            stage,
            destination: destination.to_path_buf(),
            reason,
        }
    }
}

/// Report payload formatting failure.
#[derive(thiserror::Error, Debug)]
#[error("validation report formatting failed: {reason}")]
pub struct ReportFormatError {
    reason: String,
}

impl ReportFormatError {
    fn from_csv(error: csv::Error) -> Self {
        Self {
            reason: error.to_string(),
        }
    }

    fn from_io(error: std::io::Error) -> Self {
        Self {
            reason: error.to_string(),
        }
    }
}

/// Handle for staged report publication.
pub trait ReportPublicationHandle {
    fn write_payload(&mut self, bytes: &[u8]) -> Result<(), String>;
    fn flush_payload(&mut self) -> Result<(), String>;
    fn commit_payload(&mut self) -> Result<(), String>;
}

/// Adapter that creates one staged report publication handle.
pub trait ReportPublicationPort {
    type Handle: ReportPublicationHandle;

    fn create_report(&mut self, destination: &std::path::Path) -> Result<Self::Handle, String>;
}

/// Publish through an explicit report adapter.
pub fn publish_report_with_port<P: ReportPublicationPort>(
    port: &mut P,
    request: ReportPublicationRequest<'_>,
) -> Result<(), ReportPublicationError> {
    let mut handle = port.create_report(request.destination).map_err(|reason| {
        ReportPublicationError::new(ReportPublicationStage::Create, request.destination, reason)
    })?;
    handle
        .write_payload(request.payload.as_bytes())
        .map_err(|reason| {
            ReportPublicationError::new(ReportPublicationStage::Write, request.destination, reason)
        })?;
    handle.flush_payload().map_err(|reason| {
        ReportPublicationError::new(ReportPublicationStage::Flush, request.destination, reason)
    })?;
    handle.commit_payload().map_err(|reason| {
        ReportPublicationError::new(ReportPublicationStage::Commit, request.destination, reason)
    })
}

/// Native filesystem report publication adapter.
#[derive(Debug, Default)]
pub struct NativeReportPublicationPort;

impl ReportPublicationPort for NativeReportPublicationPort {
    type Handle = NativeReportPublicationHandle;

    fn create_report(&mut self, destination: &std::path::Path) -> Result<Self::Handle, String> {
        std::fs::File::create(destination)
            .map(|file| NativeReportPublicationHandle { file })
            .map_err(|error| error.to_string())
    }
}

pub struct NativeReportPublicationHandle {
    file: std::fs::File,
}

impl ReportPublicationHandle for NativeReportPublicationHandle {
    fn write_payload(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.file
            .write_all(bytes)
            .map_err(|error| error.to_string())
    }

    fn flush_payload(&mut self) -> Result<(), String> {
        self.file.flush().map_err(|error| error.to_string())
    }

    fn commit_payload(&mut self) -> Result<(), String> {
        self.file.sync_all().map_err(|error| error.to_string())
    }
}

/// Publish through the native filesystem adapter.
pub fn publish_report(request: ReportPublicationRequest<'_>) -> Result<(), ReportPublicationError> {
    publish_report_with_port(&mut NativeReportPublicationPort, request)
}

#[cfg(test)]
include!("adapter/tests.rs");

