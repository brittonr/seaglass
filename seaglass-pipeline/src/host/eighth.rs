//! Redaction-safe projection of provider sink receipts for audit receipts and reports.
//!
//! This module is pure functional core: it converts host-verified ABI
//! `ExecutionReceipt` values into deterministic, redaction-checked receipt
//! metadata without reading clocks, paths, or process state.

pub use super::ninth::{
    collect_provider_provenance_edges, ProviderDiagnosticReceipt, ProviderProvenanceEdgeReceipt,
    ProviderSinkReceipt, ProviderSourceReceipt, ProviderTransformReceipt,
};

type ProviderReceipt = seaglass_registry_model::ExecutionReceipt;

const BLAKE3_HEX_DIGEST_LEN: usize = 64;

/// Project all source-mode provider receipts into redaction-safe audit receipt entries.
pub fn project_provider_source_receipts(
    receipts: &[ProviderReceipt],
) -> Vec<ProviderSourceReceipt> {
    receipts
        .iter()
        .filter(|receipt| receipt.mode == seaglass_registry_model::ExecutionMode::SourceRead)
        .map(project_provider_source_receipt)
        .collect()
}

/// Project one provider source receipt through Seaglass's redaction gate.
pub fn project_provider_source_receipt(receipt: &ProviderReceipt) -> ProviderSourceReceipt {
    ProviderSourceReceipt {
        provider: crate::executor::audit_receipt::redacted_receipt_diagnostic(&receipt.provider),
        operation: crate::executor::audit_receipt::redacted_receipt_diagnostic(&receipt.operation),
        status: receipt_status_name(receipt.status).to_string(),
        endpoint_ref: project_endpoint_ref(receipt.endpoint_ref.as_deref()),
        output_data_hash: project_output_data_hash(receipt.output_data_hash.as_deref()),
        diagnostics: receipt
            .diagnostics
            .iter()
            .map(project_provider_diagnostic)
            .collect(),
        provenance_edges: receipt
            .provenance_edges
            .iter()
            .map(project_provider_provenance_edge)
            .collect(),
        batches_processed: None,
        handoff_transport: None,
        projected_columns_count: None,
    }
}

/// Project all sink-mode provider receipts into redaction-safe audit receipt entries.
pub fn project_provider_sink_receipts(receipts: &[ProviderReceipt]) -> Vec<ProviderSinkReceipt> {
    receipts
        .iter()
        .filter(|receipt| receipt.mode == seaglass_registry_model::ExecutionMode::SinkWrite)
        .map(project_provider_sink_receipt)
        .collect()
}

/// Project one provider sink receipt through Seaglass's redaction gate.
pub fn project_provider_sink_receipt(receipt: &ProviderReceipt) -> ProviderSinkReceipt {
    ProviderSinkReceipt {
        provider: crate::executor::audit_receipt::redacted_receipt_diagnostic(&receipt.provider),
        operation: crate::executor::audit_receipt::redacted_receipt_diagnostic(&receipt.operation),
        status: receipt_status_name(receipt.status).to_string(),
        endpoint_ref: project_endpoint_ref(receipt.endpoint_ref.as_deref()),
        output_data_hash: project_output_data_hash(receipt.output_data_hash.as_deref()),
        idempotency_key: receipt
            .idempotency_key
            .as_deref()
            .filter(|value| !value.trim().is_empty())
            .map(|value| redact_provider_field(value, IDEMPOTENCY_DOMAIN)),
        transaction_ref: receipt
            .transaction_ref
            .as_deref()
            .filter(|value| !value.trim().is_empty())
            .map(|value| redact_provider_field(value, TRANSACTION_DOMAIN)),
        diagnostics: receipt
            .diagnostics
            .iter()
            .map(project_provider_diagnostic)
            .collect(),
        provenance_edges: receipt
            .provenance_edges
            .iter()
            .map(project_provider_provenance_edge)
            .collect(),
        batches_processed: None,
        handoff_transport: None,
        projected_columns_count: None,
    }
}

/// Project all transform-mode provider receipts into redaction-safe audit receipt entries.
pub fn project_provider_transform_receipts(
    receipts: &[ProviderReceipt],
) -> Vec<ProviderTransformReceipt> {
    receipts
        .iter()
        .filter(|receipt| receipt.mode == seaglass_registry_model::ExecutionMode::TransformExecute)
        .map(project_provider_transform_receipt)
        .collect()
}

/// Project one provider transform receipt through Seaglass's redaction gate.
pub fn project_provider_transform_receipt(receipt: &ProviderReceipt) -> ProviderTransformReceipt {
    ProviderTransformReceipt {
        provider: crate::executor::audit_receipt::redacted_receipt_diagnostic(&receipt.provider),
        operation: crate::executor::audit_receipt::redacted_receipt_diagnostic(&receipt.operation),
        status: receipt_status_name(receipt.status).to_string(),
        endpoint_ref: project_endpoint_ref(receipt.endpoint_ref.as_deref()),
        output_data_hash: project_output_data_hash(receipt.output_data_hash.as_deref()),
        diagnostics: receipt
            .diagnostics
            .iter()
            .map(project_provider_diagnostic)
            .collect(),
        provenance_edges: receipt
            .provenance_edges
            .iter()
            .map(project_provider_provenance_edge)
            .collect(),
        batches_processed: None,
        handoff_transport: None,
        projected_columns_count: None,
    }
}

fn project_endpoint_ref(value: Option<&str>) -> Option<String> {
    value
        .filter(|text| !text.trim().is_empty())
        .map(redact_endpoint_ref)
}

fn project_output_data_hash(value: Option<&str>) -> Option<String> {
    value
        .filter(|digest| is_canonical_blake3_digest(digest))
        .map(str::to_string)
}

fn sanitize_optional_diagnostic_field(value: Option<&str>) -> Option<String> {
    value.filter(|text| !text.trim().is_empty()).map(|text| {
        let masked = seaglass_kernel::redaction::redact_cell_values(text);
        crate::executor::audit_receipt::redacted_receipt_diagnostic(&masked)
    })
}

fn sanitize_provenance_field(value: &str) -> String {
    let masked = seaglass_kernel::redaction::redact_cell_values(value);
    crate::executor::audit_receipt::redacted_receipt_diagnostic(&masked)
}

fn project_provider_provenance_edge(
    edge: &seaglass_registry_model::AbiProvenanceEdge,
) -> ProviderProvenanceEdgeReceipt {
    ProviderProvenanceEdgeReceipt {
        source_column: sanitize_provenance_field(&edge.source_column),
        target_column: sanitize_provenance_field(&edge.target_column),
        derivation_op: sanitize_provenance_field(&edge.derivation_op),
        rule_id: sanitize_optional_diagnostic_field(edge.rule_id.as_deref()),
    }
}

fn project_provider_diagnostic(
    diagnostic: &seaglass_registry_model::AbiDiagnostic,
) -> ProviderDiagnosticReceipt {
    let masked_message = seaglass_kernel::redaction::redact_cell_values(&diagnostic.message);
    ProviderDiagnosticReceipt {
        severity: diagnostic_severity_name(diagnostic.severity).to_string(),
        code: crate::executor::audit_receipt::redacted_receipt_diagnostic(&diagnostic.code),
        message: crate::executor::audit_receipt::redacted_receipt_diagnostic(&masked_message),
        path: diagnostic
            .path
            .as_deref()
            .filter(|value| !value.trim().is_empty())
            .map(crate::executor::audit_receipt::redacted_receipt_diagnostic),
        row_index: diagnostic.row_index,
        column: sanitize_optional_diagnostic_field(diagnostic.column.as_deref()),
        rule_id: sanitize_optional_diagnostic_field(diagnostic.rule_id.as_deref()),
        fix_hint: sanitize_optional_diagnostic_field(diagnostic.fix_hint.as_deref()),
    }
}

#[derive(Clone, Copy)]
struct RedactionDomain(&'static str);

const IDEMPOTENCY_DOMAIN: RedactionDomain = RedactionDomain("provider_idempotency");
const TRANSACTION_DOMAIN: RedactionDomain = RedactionDomain("provider_transaction");

impl RedactionDomain {
    const fn as_str(self) -> &'static str {
        self.0
    }
}

fn redact_endpoint_ref(raw: &str) -> String {
    if crate::executor::audit_receipt::is_receipt_safe_text(raw) && !raw.contains('@') {
        raw.to_string()
    } else {
        format!(
            "redacted:provider_endpoint:{}",
            blake3::hash(raw.as_bytes()).to_hex()
        )
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "calls non-const receipt text, credential, and plugin sensitivity classifiers"
    )
)]
fn is_safe_provider_field(raw: &str) -> bool {
    let has_safe_syntax = crate::executor::audit_receipt::is_receipt_safe_text(raw)
        && !raw.contains('@')
        && !raw.chars().any(char::is_control);
    if !has_safe_syntax {
        return false;
    }
    let has_credentials =
        seaglass_kernel::pipeline::config::ProviderEndpointSpec::value_contains_inline_credentials(
            raw,
        );
    let is_classified_safe = seaglass_registry_model::classify_plugin_sensitive_value(raw)
        == seaglass_registry_model::PluginSensitiveValueClass::Safe;
    !has_credentials && is_classified_safe
}

fn redact_provider_field(raw: &str, domain: RedactionDomain) -> String {
    if is_safe_provider_field(raw) {
        raw.to_string()
    } else {
        format!(
            "redacted:{}:{}",
            domain.as_str(),
            blake3::hash(raw.as_bytes()).to_hex()
        )
    }
}

const fn is_canonical_blake3_digest(digest: &str) -> bool {
    let bytes = digest.as_bytes();
    if bytes.len() != BLAKE3_HEX_DIGEST_LEN {
        return false;
    }
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        let is_hex = byte.is_ascii_digit() || (byte >= b'a' && byte <= b'f');
        if !is_hex {
            return false;
        }
        index = index.saturating_add(1);
    }
    true
}

const fn receipt_status_name(
    status: seaglass_registry_model::ExecutionReceiptStatus,
) -> &'static str {
    match status {
        seaglass_registry_model::ExecutionReceiptStatus::Planned => "planned",
        seaglass_registry_model::ExecutionReceiptStatus::Succeeded => "succeeded",
        seaglass_registry_model::ExecutionReceiptStatus::Failed => "failed",
        seaglass_registry_model::ExecutionReceiptStatus::Denied => "denied",
    }
}

const fn diagnostic_severity_name(
    severity: seaglass_registry_model::DiagnosticSeverity,
) -> &'static str {
    match severity {
        seaglass_registry_model::DiagnosticSeverity::Info => "info",
        seaglass_registry_model::DiagnosticSeverity::Warning => "warning",
        seaglass_registry_model::DiagnosticSeverity::Error => "error",
    }
}

#[cfg(test)]
mod tests;
