//! Pure Studio projection functions for semantic table diffs, lineage chains, and Datalog contracts.

const CONTRACT_PROVIDER_LABEL: &str = "datalog-contracts";
const CONTRACT_SEVERITY_ERROR: &str = "error";

/// Project a runtime `TableDiffReport` into a serializable `StudioTableDiffSummary`.
pub fn project_table_diff_summary(
    report: &seaglass_runtime::diff::TableDiffReport,
) -> super::fifth::StudioTableDiffSummary {
    let type_changes: Vec<super::fifth::StudioColumnTypeDrift> = report
        .type_changes
        .iter()
        .map(|change| super::fifth::StudioColumnTypeDrift {
            column: change.column.clone(),
            left_type: change.left_type.clone(),
            right_type: change.right_type.clone(),
        })
        .collect();
    let sample_changes: Vec<super::fifth::StudioTableDiffSample> = report
        .sample_changes
        .iter()
        .map(|sample| super::fifth::StudioTableDiffSample {
            row_key_hash: sample.row_key_hash.clone(),
            column: sample.column.clone(),
            change_kind: sample.change_kind.as_str().to_string(),
            left_preview: sample.left_preview.clone(),
            right_preview: sample.right_preview.clone(),
        })
        .collect();
    debug_assert_eq!(type_changes.len(), report.type_changes.len());
    debug_assert_eq!(sample_changes.len(), report.sample_changes.len());
    super::fifth::StudioTableDiffSummary {
        schema_version: report.schema_version.clone(),
        has_drift: report.has_drift(),
        redact_values: report.redact_values,
        key_columns: report.key_columns.clone(),
        added_columns: report.added_columns.clone(),
        removed_columns: report.removed_columns.clone(),
        type_changes,
        left_rows: report.left_rows,
        right_rows: report.right_rows,
        added_rows: report.added_rows,
        removed_rows: report.removed_rows,
        modified_rows: report.modified_rows,
        unchanged_rows: report.unchanged_rows,
        column_mutation_counts: report.column_mutation_counts.clone(),
        sample_changes,
        receipt_digest_b3: report.receipt_digest_b3.clone(),
    }
}

/// Project upstream lineage edges for `target_column` into Studio lineage steps.
pub fn project_column_lineage_trace(
    graph: &seaglass_runtime::lineage::LineageGraph,
    target_column: &str,
) -> Vec<super::fifth::StudioLineageStep> {
    graph
        .trace_column_origins(target_column)
        .into_iter()
        .map(map_lineage_edge)
        .collect()
}

/// Project Datalog contract violations into redacted, cell-pinned `StudioCellDiagnostic` items.
pub fn project_contract_violations_to_cell_diagnostics(
    contracts: &seaglass_runtime::lineage::DatalogContractCheckResult,
) -> Vec<super::first::StudioCellDiagnostic> {
    contracts
        .violations
        .iter()
        .map(|violation| super::first::StudioCellDiagnostic {
            provider: CONTRACT_PROVIDER_LABEL.to_string(),
            operation: violation.rule_kind.clone(),
            phase: super::first::StudioDiagnosticPhase::Transform,
            severity: CONTRACT_SEVERITY_ERROR.to_string(),
            code: violation.rule_kind.clone(),
            message: violation.message.clone(),
            path: Some(violation.table.clone()),
            row_index: violation.row_index,
            column: violation.column.clone(),
            rule_id: Some(violation.contract_id.clone()),
            fix_hint: Some(fix_hint_for_rule_kind(&violation.rule_kind).to_string()),
        })
        .collect()
}

/// Project a unified lineage graph and Datalog contract check result into a Studio report.
pub fn project_lineage_contract_report(
    graph: &seaglass_runtime::lineage::LineageGraph,
    contracts: &seaglass_runtime::lineage::DatalogContractCheckResult,
) -> super::fifth::StudioLineageContractReport {
    let lineage_edges: Vec<super::fifth::StudioLineageStep> = graph
        .edges()
        .iter()
        .cloned()
        .map(map_lineage_edge)
        .collect();
    let pinned_diagnostics = project_contract_violations_to_cell_diagnostics(contracts);
    debug_assert_eq!(lineage_edges.len(), graph.edges().len());
    debug_assert_eq!(pinned_diagnostics.len(), contracts.violations.len());
    super::fifth::StudioLineageContractReport {
        schema_version: contracts.schema_version.clone(),
        passed: contracts.passed,
        evaluated_rule_count: contracts.evaluated_rule_count,
        violation_count: contracts.violation_count,
        lineage_edges,
        pinned_diagnostics,
        receipt_digest_b3: contracts.receipt_digest_b3.clone(),
    }
}

fn map_lineage_edge(
    edge: seaglass_runtime::lineage::LineageEdge,
) -> super::fifth::StudioLineageStep {
    super::fifth::StudioLineageStep {
        stage_id: edge.stage_id,
        source_column: edge.source_column,
        target_column: edge.target_column,
        operation: edge.operation,
        rule_id: edge.rule_id,
    }
}

fn fix_hint_for_rule_kind(rule_kind: &str) -> &'static str {
    match rule_kind {
        "foreign_key" => "ensure the referenced key exists in the parent snapshot",
        "unique" => "deduplicate rows sharing the same declared key tuple",
        "not_null" => "populate or filter missing values in the required column",
        "functional_dependency" => {
            "reconcile conflicting dependent values for the same determinant"
        }
        "acyclic_hierarchy" => "break the circular parent reference in the hierarchy",
        _ => "inspect the contract witness and upstream lineage",
    }
}
