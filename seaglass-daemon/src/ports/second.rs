//! Redacted cell-pinned diagnostic projection and preview table formatting for the daemon.

const fn default_none<T>() -> Option<T> {
    None
}

/// Redacted, cell-pinned provider diagnostic projected from an execution receipt.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LivePreviewDiagnostic {
    pub provider: String,
    pub operation: String,
    pub phase: String,
    pub severity: String,
    pub code: String,
    pub message: String,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub row_index: Option<u64>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub column: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub fix_hint: Option<String>,
}

/// Cross-boundary column provenance edge projected from an execution receipt.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LivePreviewProvenanceEdge {
    pub source_column: String,
    pub target_column: String,
    pub derivation_op: String,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
}

/// Extract cross-boundary cell provenance edges from a completed execution receipt.
pub fn extract_receipt_provenance(
    receipt: &seaglass_runtime::executor_compat::ExecutionReceipt,
) -> Vec<LivePreviewProvenanceEdge> {
    receipt
        .provenance_edges
        .iter()
        .map(|edge| LivePreviewProvenanceEdge {
            source_column: edge.source_column.clone(),
            target_column: edge.target_column.clone(),
            derivation_op: edge.derivation_op.clone(),
            rule_id: edge.rule_id.clone(),
        })
        .collect()
}

struct DiagnosticOrigin<'a> {
    provider: &'a str,
    operation: &'a str,
    phase: &'static str,
}

/// Convert a `RuntimeValue` into JSON for live preview responses.
pub fn runtime_value_to_json(value: &seaglass_runtime::RuntimeValue) -> serde_json::Value {
    match value {
        seaglass_runtime::RuntimeValue::Null => serde_json::Value::Null,
        seaglass_runtime::RuntimeValue::Boolean(flag) => serde_json::Value::Bool(*flag),
        seaglass_runtime::RuntimeValue::Integer(integer) => serde_json::json!(integer),
        seaglass_runtime::RuntimeValue::Float(float) => serde_json::json!(float),
        seaglass_runtime::RuntimeValue::Text(text) => serde_json::Value::String(text.clone()),
    }
}

/// Format a `RuntimeDataType` as a stable lowercase label.
pub fn format_runtime_data_type(data_type: seaglass_runtime::RuntimeDataType) -> String {
    match data_type {
        seaglass_runtime::RuntimeDataType::Null => "null",
        seaglass_runtime::RuntimeDataType::Boolean => "boolean",
        seaglass_runtime::RuntimeDataType::Integer => "integer",
        seaglass_runtime::RuntimeDataType::Float => "float",
        seaglass_runtime::RuntimeDataType::Text => "text",
    }
    .to_string()
}

/// Project rows of a bounded `RuntimeTable` (capped by `max_row_count`) into JSON object maps.
pub fn project_table_rows(
    table: &seaglass_runtime::RuntimeTable,
    max_row_count: u16,
) -> Vec<std::collections::BTreeMap<String, serde_json::Value>> {
    let columns = table.columns();
    let row_count = bounded_row_len(table.row_count(), max_row_count);
    debug_assert!(row_count <= usize::from(max_row_count));
    debug_assert_eq!(
        columns.len(),
        usize::try_from(table.column_count()).unwrap_or(columns.len())
    );
    (0..row_count)
        .map(|row_idx| project_single_row(columns, row_idx))
        .collect()
}

fn project_single_row(
    columns: &[seaglass_runtime::RuntimeColumn],
    row_idx: usize,
) -> std::collections::BTreeMap<String, serde_json::Value> {
    columns
        .iter()
        .map(|column| {
            let value = column
                .values()
                .get(row_idx)
                .map(runtime_value_to_json)
                .unwrap_or(serde_json::Value::Null);
            (column.name().to_string(), value)
        })
        .collect()
}

pub(crate) fn bounded_row_len(row_count: u32, max_row_count: u16) -> usize {
    let capped = row_count.min(u32::from(max_row_count));
    match u16::try_from(capped) {
        Ok(value) => usize::from(value),
        Err(_) => usize::from(max_row_count),
    }
}

/// Extract redacted cell-pinned diagnostics from a completed execution receipt.
pub fn extract_receipt_diagnostics(
    receipt: &seaglass_runtime::executor_compat::ExecutionReceipt,
) -> Vec<LivePreviewDiagnostic> {
    collect_all_provider_diagnostics(
        &receipt.provider_sources,
        &receipt.provider_transforms,
        &receipt.provider_sinks,
    )
}

/// Extract redacted cell-pinned diagnostics retained on a failed execution receipt.
pub fn extract_failure_diagnostics(
    receipt: &seaglass_runtime::executor_compat::ExecutionFailureReceipt,
) -> Vec<LivePreviewDiagnostic> {
    collect_all_provider_diagnostics(
        &receipt.provider_sources,
        &receipt.provider_transforms,
        &receipt.provider_sinks,
    )
}

fn collect_all_provider_diagnostics(
    sources: &[seaglass_runtime::executor_compat::ProviderSourceReceipt],
    transforms: &[seaglass_runtime::executor_compat::ProviderTransformReceipt],
    sinks: &[seaglass_runtime::executor_compat::ProviderSinkReceipt],
) -> Vec<LivePreviewDiagnostic> {
    let source_iter = sources.iter().flat_map(|source| {
        let origin = DiagnosticOrigin {
            provider: &source.provider,
            operation: &source.operation,
            phase: "source",
        };
        map_provider_diagnostics(origin, &source.diagnostics)
    });
    let transform_iter = transforms.iter().flat_map(|transform| {
        let origin = DiagnosticOrigin {
            provider: &transform.provider,
            operation: &transform.operation,
            phase: "transform",
        };
        map_provider_diagnostics(origin, &transform.diagnostics)
    });
    let sink_iter = sinks.iter().flat_map(|sink| {
        let origin = DiagnosticOrigin {
            provider: &sink.provider,
            operation: &sink.operation,
            phase: "sink",
        };
        map_provider_diagnostics(origin, &sink.diagnostics)
    });
    let diagnostics: Vec<LivePreviewDiagnostic> =
        source_iter.chain(transform_iter).chain(sink_iter).collect();
    debug_assert!(diagnostics.len() >= sinks.iter().map(|s| s.diagnostics.len()).sum::<usize>());
    debug_assert!(diagnostics.len() >= sources.iter().map(|s| s.diagnostics.len()).sum::<usize>());
    diagnostics
}

fn map_provider_diagnostics(
    origin: DiagnosticOrigin<'_>,
    items: &[seaglass_runtime::executor_compat::ProviderDiagnosticReceipt],
) -> Vec<LivePreviewDiagnostic> {
    items
        .iter()
        .map(|item| LivePreviewDiagnostic {
            provider: origin.provider.to_string(),
            operation: origin.operation.to_string(),
            phase: origin.phase.to_string(),
            severity: item.severity.clone(),
            code: item.code.clone(),
            message: item.message.clone(),
            path: item.path.clone(),
            row_index: item.row_index,
            column: item.column.clone(),
            rule_id: item.rule_id.clone(),
            fix_hint: item.fix_hint.clone(),
        })
        .collect()
}
