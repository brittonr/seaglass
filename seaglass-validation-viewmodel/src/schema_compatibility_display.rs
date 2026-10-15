//! UI-ready schema compatibility diagnostics.
//!
//! Functional core: converts pure compatibility decisions into deterministic
//! compact/full diagnostic facts. Browser shells own rendering and DOM effects.

use seaglass_ui_model::Severity;
use seaglass_validation_core::validation::{
    schema_compatibility_reason_label, SchemaCompatibilityDecision, SchemaCompatibilityReason,
    SchemaCompatibilityReasonCode, SchemaCompatibilityStatus,
};

const SELECTOR_COMPATIBLE: &str = "schema-compatibility-compatible";
const SELECTOR_WARNING: &str = "schema-compatibility-warning";
const SELECTOR_UNKNOWN: &str = "schema-compatibility-unknown";
const SELECTOR_INCOMPATIBLE: &str = "schema-compatibility-incompatible";
const COMPACT_COMPATIBLE: &str = "Schema compatible";
const COMPACT_WARNING: &str = "Schema compatibility warning";
const COMPACT_UNKNOWN: &str = "Schema compatibility unknown";
const COMPACT_INCOMPATIBLE: &str = "Schema incompatible";
const DETAIL_COMPATIBLE: &str = "Connection schema compatibility was proven from current facts.";
const DETAIL_PREFIX_WARNING: &str = "Compatibility should be reviewed";
const DETAIL_PREFIX_UNKNOWN: &str = "Current schema compatibility could not be proven";
const DETAIL_PREFIX_INCOMPATIBLE: &str = "Connection schema compatibility failed";

/// Deterministic diagnostic fact for node cards, connection rows, or dialogs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchemaCompatibilityDiagnosticFact {
    /// Stable selector/test id for frontend shells.
    pub selector: &'static str,
    /// Presentation severity.
    pub severity: Severity,
    /// Compact message for badges or summaries.
    pub compact_message: &'static str,
    /// Full accessible message for details panels or aria descriptions.
    pub full_message: String,
    /// Original compatibility status.
    pub status: SchemaCompatibilityStatus,
    /// Stable reason codes for filtering or telemetry.
    pub reason_codes: Vec<SchemaCompatibilityReasonCode>,
    /// True only when current facts prove compatibility.
    pub proven_compatible: bool,
}

/// Convert a pure compatibility decision into UI-ready diagnostic facts.
pub fn present_schema_compatibility_decision(
    decision: &SchemaCompatibilityDecision,
) -> SchemaCompatibilityDiagnosticFact {
    let selector = selector_for_status(decision.status);
    let severity = severity_for_status(decision.status);
    let compact_message = compact_message_for_status(decision.status);
    let full_message = full_message_for_decision(decision);
    let reason_codes = decision
        .reasons
        .iter()
        .map(|reason| reason.code)
        .collect::<Vec<_>>();

    SchemaCompatibilityDiagnosticFact {
        selector,
        severity,
        compact_message,
        full_message,
        status: decision.status,
        reason_codes,
        proven_compatible: decision.is_proven_compatible(),
    }
}

fn selector_for_status(status: SchemaCompatibilityStatus) -> &'static str {
    match status {
        SchemaCompatibilityStatus::Compatible => SELECTOR_COMPATIBLE,
        SchemaCompatibilityStatus::Warning => SELECTOR_WARNING,
        SchemaCompatibilityStatus::Unknown => SELECTOR_UNKNOWN,
        SchemaCompatibilityStatus::Incompatible => SELECTOR_INCOMPATIBLE,
    }
}

fn severity_for_status(status: SchemaCompatibilityStatus) -> Severity {
    match status {
        SchemaCompatibilityStatus::Compatible => Severity::Info,
        SchemaCompatibilityStatus::Warning => Severity::Warning,
        SchemaCompatibilityStatus::Unknown => Severity::Warning,
        SchemaCompatibilityStatus::Incompatible => Severity::Error,
    }
}

fn compact_message_for_status(status: SchemaCompatibilityStatus) -> &'static str {
    match status {
        SchemaCompatibilityStatus::Compatible => COMPACT_COMPATIBLE,
        SchemaCompatibilityStatus::Warning => COMPACT_WARNING,
        SchemaCompatibilityStatus::Unknown => COMPACT_UNKNOWN,
        SchemaCompatibilityStatus::Incompatible => COMPACT_INCOMPATIBLE,
    }
}

fn full_message_for_decision(decision: &SchemaCompatibilityDecision) -> String {
    match decision.status {
        SchemaCompatibilityStatus::Compatible => DETAIL_COMPATIBLE.to_string(),
        SchemaCompatibilityStatus::Warning => {
            format!(
                "{DETAIL_PREFIX_WARNING}: {}",
                format_reasons(&decision.reasons)
            )
        }
        SchemaCompatibilityStatus::Unknown => {
            format!(
                "{DETAIL_PREFIX_UNKNOWN}: {}",
                format_reasons(&decision.reasons)
            )
        }
        SchemaCompatibilityStatus::Incompatible => {
            format!(
                "{DETAIL_PREFIX_INCOMPATIBLE}: {}",
                format_reasons(&decision.reasons)
            )
        }
    }
}

fn format_reasons(reasons: &[SchemaCompatibilityReason]) -> String {
    reasons
        .iter()
        .map(format_reason)
        .collect::<Vec<_>>()
        .join("; ")
}

fn format_reason(reason: &SchemaCompatibilityReason) -> String {
    let label = schema_compatibility_reason_label(reason.code);
    match (&reason.column, &reason.expected_type, &reason.actual_type) {
        (Some(column), Some(expected_type), Some(actual_type)) => {
            format!("{label}: {column} expected {expected_type} but found {actual_type}")
        }
        (Some(column), _, _) => format!("{label}: {column}"),
        (None, _, _) => label.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use seaglass_validation_core::validation::{
        evaluate_connection_schema_compatibility, ConnectionSchemaCompatibilityRequest,
        ConnectionSchemaRequirement, DiscoveryColumn, DiscoveryTableSchema, TableSchemaFact,
        TargetSchemaRequirement,
    };

    const AMOUNT_COLUMN: &str = "amount";
    const MISSING_COLUMN: &str = "missing";
    const FLOAT64_TYPE: &str = "float64";
    const INT64_TYPE: &str = "int64";
    const UNKNOWN_REASON: &str = "source schema unavailable";
    const EXPECTED_REASON_CODES: usize = 1;

    fn column(name: &str, data_type: &str) -> DiscoveryColumn {
        DiscoveryColumn {
            name: name.to_string(),
            data_type: data_type.to_string(),
            nullable: false,
        }
    }

    fn schema() -> DiscoveryTableSchema {
        DiscoveryTableSchema {
            schema_fingerprint: None,
            columns: vec![column(AMOUNT_COLUMN, FLOAT64_TYPE)],
        }
    }

    #[test]
    fn presenter_marks_proven_compatible_with_stable_metadata() {
        let decision =
            evaluate_connection_schema_compatibility(&ConnectionSchemaCompatibilityRequest::new(
                TableSchemaFact::current(schema()),
                TargetSchemaRequirement::known(ConnectionSchemaRequirement::new(
                    vec![column(AMOUNT_COLUMN, FLOAT64_TYPE)],
                    Vec::new(),
                )),
            ));

        let diagnostic = present_schema_compatibility_decision(&decision);

        assert_eq!(diagnostic.selector, SELECTOR_COMPATIBLE);
        assert_eq!(diagnostic.severity, Severity::Info);
        assert!(diagnostic.proven_compatible);
        assert_eq!(diagnostic.reason_codes.len(), EXPECTED_REASON_CODES);
        assert!(diagnostic
            .full_message
            .contains("proven from current facts"));
    }

    #[test]
    fn presenter_does_not_imply_success_for_unknown_facts() {
        let decision =
            evaluate_connection_schema_compatibility(&ConnectionSchemaCompatibilityRequest::new(
                TableSchemaFact::unknown(UNKNOWN_REASON),
                TargetSchemaRequirement::known(ConnectionSchemaRequirement::new(
                    vec![column(AMOUNT_COLUMN, FLOAT64_TYPE)],
                    Vec::new(),
                )),
            ));

        let diagnostic = present_schema_compatibility_decision(&decision);

        assert_eq!(diagnostic.selector, SELECTOR_UNKNOWN);
        assert_eq!(diagnostic.severity, Severity::Warning);
        assert!(!diagnostic.proven_compatible);
        assert!(diagnostic.full_message.contains("could not be proven"));
    }

    #[test]
    fn presenter_explains_incompatible_columns_accessibly() {
        let decision =
            evaluate_connection_schema_compatibility(&ConnectionSchemaCompatibilityRequest::new(
                TableSchemaFact::current(schema()),
                TargetSchemaRequirement::known(ConnectionSchemaRequirement::new(
                    vec![column(MISSING_COLUMN, INT64_TYPE)],
                    Vec::new(),
                )),
            ));

        let diagnostic = present_schema_compatibility_decision(&decision);

        assert_eq!(diagnostic.selector, SELECTOR_INCOMPATIBLE);
        assert_eq!(diagnostic.severity, Severity::Error);
        assert!(!diagnostic.proven_compatible);
        assert!(diagnostic.full_message.contains(MISSING_COLUMN));
        assert!(diagnostic.full_message.contains("failed"));
    }
}
