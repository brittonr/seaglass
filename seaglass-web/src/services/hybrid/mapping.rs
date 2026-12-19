//! Pure response mappers from daemon offload & workbench DTOs into `seaglass-ui` Studio state.

/// Map a hybrid offload decision and optional daemon execution response into Studio UI state.
pub fn map_offload_status_to_studio(
    decision: &super::routing::OffloadDecision,
    response: Option<&super::wire::DaemonOffloadExecuteResponseDto>,
) -> seaglass_ui::components::studio::HybridOffloadStatusDto {
    let execution_mode = if matches!(decision.target, super::routing::ExecutionTarget::LocalWasm) {
        seaglass_ui::components::studio::OffloadExecutionMode::LocalWasm
    } else {
        seaglass_ui::components::studio::OffloadExecutionMode::DaemonOffload
    };
    let receipt_digest_b3 = response
        .map(|resp| resp.receipt_digest_b3.as_str())
        .filter(|digest| !digest.is_empty())
        .map(str::to_string);
    debug_assert_ne!(decision.reason, "");
    debug_assert_ne!(decision.policy_mode.as_str(), "");
    seaglass_ui::components::studio::HybridOffloadStatusDto {
        execution_mode,
        policy_mode: decision.policy_mode.as_str().to_string(),
        payload_bytes: decision.payload_bytes,
        threshold_bytes: decision.threshold_bytes,
        is_daemon_reachable: decision.is_daemon_reachable,
        is_out_of_core_active: response.is_some_and(|resp| resp.out_of_core_active),
        chunks_processed: response
            .filter(|resp| resp.chunks_processed > 0)
            .map(|resp| resp.chunks_processed),
        rows_out: response.map(|resp| resp.rows_out),
        receipt_digest_b3,
        reason: decision.reason.clone(),
    }
}

/// Map a daemon `POST /offload/execute` response into Studio streaming telemetry badges.
pub fn map_offload_streaming_telemetry(
    response: &super::wire::DaemonOffloadExecuteResponseDto,
) -> seaglass_ui::components::studio::StudioStreamingTelemetryDto {
    let transport = if response.out_of_core_active {
        "arrow_ipc_ooc"
    } else {
        "arrow_ipc_daemon"
    };
    seaglass_ui::components::studio::StudioStreamingTelemetryDto {
        batches_processed: Some(response.chunks_processed.max(1)),
        handoff_transport: Some(transport.to_string()),
        projected_columns_count: if response.columns.is_empty() {
            None
        } else {
            Some(usize_to_u64(response.columns.len()))
        },
    }
}

/// Map a daemon `POST /diff` response into a `seaglass-ui` semantic table diff summary DTO.
pub fn map_diff_response_to_studio(
    response: &super::wire::DaemonTableDiffResponseDto,
) -> seaglass_ui::components::studio::TableDiffSummaryDto {
    let type_changes: Vec<seaglass_ui::components::studio::TableDiffTypeChangeDto> = response
        .type_changes
        .iter()
        .map(
            |change| seaglass_ui::components::studio::TableDiffTypeChangeDto {
                column: change.column.clone(),
                left_type: change.left_type.clone(),
                right_type: change.right_type.clone(),
            },
        )
        .collect();
    debug_assert_eq!(type_changes.len(), response.type_changes.len());
    let receipt_digest_b3 = non_empty_string_option(&response.receipt_digest_b3);
    debug_assert_ne!(
        receipt_digest_b3.is_some(),
        response.receipt_digest_b3.is_empty()
    );
    seaglass_ui::components::studio::TableDiffSummaryDto {
        schema_version: response.schema_version.clone(),
        left_rows: response.left_rows,
        right_rows: response.right_rows,
        added_rows: response.added_rows,
        removed_rows: response.removed_rows,
        modified_rows: response.modified_rows,
        unchanged_rows: response.unchanged_rows,
        added_columns: response.added_columns.clone(),
        removed_columns: response.removed_columns.clone(),
        type_changes,
        column_mutation_counts: response.column_mutation_counts.clone(),
        are_values_redacted: response.values_redacted,
        receipt_digest_b3,
    }
}

/// Build a Datalog contract & provenance summary for Studio from preview diagnostics and lineage.
pub fn build_datalog_summary_from_preview(
    preview: &seaglass_ui::components::studio::StudioLivePreviewDto,
) -> seaglass_ui::components::studio::DatalogContractSummaryDto {
    let violations: Vec<seaglass_ui::components::studio::DatalogContractViolationDto> = preview
        .diagnostics
        .iter()
        .filter(|diag| diag.severity.eq_ignore_ascii_case("error"))
        .map(
            |diag| seaglass_ui::components::studio::DatalogContractViolationDto {
                rule_id: diag.rule_id.clone().unwrap_or_else(|| diag.code.clone()),
                target: diag
                    .column
                    .clone()
                    .unwrap_or_else(|| diag.operation.clone()),
                severity: diag.severity.clone(),
                message: diag.message.clone(),
            },
        )
        .collect();
    let failed = usize_to_u32(violations.len());
    let evaluated = usize_to_u32(preview.provenance_edges.len())
        .max(failed.saturating_add(u32::from(preview.validation_passed)));
    let passed = evaluated.saturating_sub(failed);
    debug_assert_eq!(passed.saturating_add(failed), evaluated);
    debug_assert!(failed <= evaluated);
    seaglass_ui::components::studio::DatalogContractSummaryDto {
        contracts_evaluated: evaluated,
        contracts_passed: passed,
        contracts_failed: failed,
        provenance_edges: preview.provenance_edges.clone(),
        violations,
        receipt_digest_b3: None,
    }
}

/// Map a `seaglass_viewmodel::preview::StudioTableDiffSummary` into a `seaglass-ui` diff DTO.
pub fn map_viewmodel_table_diff_to_studio(
    summary: &seaglass_viewmodel::preview::StudioTableDiffSummary,
) -> seaglass_ui::components::studio::TableDiffSummaryDto {
    let type_changes: Vec<seaglass_ui::components::studio::TableDiffTypeChangeDto> = summary
        .type_changes
        .iter()
        .map(
            |change| seaglass_ui::components::studio::TableDiffTypeChangeDto {
                column: change.column.clone(),
                left_type: change.left_type.clone(),
                right_type: change.right_type.clone(),
            },
        )
        .collect();
    debug_assert_eq!(type_changes.len(), summary.type_changes.len());
    let receipt_digest_b3 = non_empty_string_option(&summary.receipt_digest_b3);
    debug_assert_ne!(
        receipt_digest_b3.is_some(),
        summary.receipt_digest_b3.is_empty()
    );
    seaglass_ui::components::studio::TableDiffSummaryDto {
        schema_version: summary.schema_version.clone(),
        left_rows: summary.left_rows,
        right_rows: summary.right_rows,
        added_rows: summary.added_rows,
        removed_rows: summary.removed_rows,
        modified_rows: summary.modified_rows,
        unchanged_rows: summary.unchanged_rows,
        added_columns: summary.added_columns.clone(),
        removed_columns: summary.removed_columns.clone(),
        type_changes,
        column_mutation_counts: summary.column_mutation_counts.clone(),
        are_values_redacted: summary.redact_values,
        receipt_digest_b3,
    }
}

/// Map a `seaglass_viewmodel::preview::StudioLineageContractReport` into a `seaglass-ui` DTO.
pub fn map_viewmodel_lineage_contracts_to_studio(
    report: &seaglass_viewmodel::preview::StudioLineageContractReport,
) -> seaglass_ui::components::studio::DatalogContractSummaryDto {
    let provenance_edges: Vec<seaglass_ui::components::studio::StudioProvenanceEdgeDto> = report
        .lineage_edges
        .iter()
        .map(
            |step| seaglass_ui::components::studio::StudioProvenanceEdgeDto {
                source_column: step.source_column.clone(),
                target_column: step.target_column.clone(),
                derivation_op: step.operation.clone(),
                rule_id: step.rule_id.clone(),
            },
        )
        .collect();
    let violations: Vec<seaglass_ui::components::studio::DatalogContractViolationDto> = report
        .pinned_diagnostics
        .iter()
        .map(
            |diag| seaglass_ui::components::studio::DatalogContractViolationDto {
                rule_id: diag.rule_id.clone().unwrap_or_else(|| diag.code.clone()),
                target: diag
                    .column
                    .clone()
                    .or_else(|| diag.path.clone())
                    .unwrap_or_else(|| diag.operation.clone()),
                severity: diag.severity.clone(),
                message: diag.message.clone(),
            },
        )
        .collect();
    let failed = u64_to_u32(report.violation_count).min(report.evaluated_rule_count);
    let passed = report.evaluated_rule_count.saturating_sub(failed);
    debug_assert_eq!(provenance_edges.len(), report.lineage_edges.len());
    debug_assert_eq!(passed.saturating_add(failed), report.evaluated_rule_count);
    seaglass_ui::components::studio::DatalogContractSummaryDto {
        contracts_evaluated: report.evaluated_rule_count,
        contracts_passed: passed,
        contracts_failed: failed,
        provenance_edges,
        violations,
        receipt_digest_b3: non_empty_string_option(&report.receipt_digest_b3),
    }
}

fn non_empty_string_option(value: &str) -> Option<String> {
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

pub(super) fn usize_to_u32(value: usize) -> u32 {
    match u32::try_from(value) {
        Ok(converted) => converted,
        Err(_) => u32::MAX,
    }
}

pub(super) fn usize_to_u64(value: usize) -> u64 {
    match u64::try_from(value) {
        Ok(converted) => converted,
        Err(_) => u64::MAX,
    }
}

pub(super) fn u64_to_u32(value: u64) -> u32 {
    match u32::try_from(value) {
        Ok(converted) => converted,
        Err(_) => u32::MAX,
    }
}
