//! Deterministic diff-preview projection between a baseline table and a live preview.

/// Compare a baseline `RuntimeTable` against a `StudioLivePreview` and project row/cell deltas
/// alongside any diagnostics pinned to each row.
pub fn project_diff_preview(
    baseline: &seaglass_runtime::RuntimeTable,
    preview: &super::first::StudioLivePreview,
    max_rows: u32,
) -> super::first::StudioDiffPreview {
    let baseline_columns = baseline.column_names();
    let preview_columns: Vec<String> = preview
        .columns
        .iter()
        .map(|column| column.name.clone())
        .collect();
    let (added_columns, removed_columns, all_columns) =
        compute_column_changes(&baseline_columns, &preview_columns);

    let max_row_count_u16 = super::second::clamp_row_count(max_rows);
    let max_row_count = usize::from(max_row_count_u16);
    let baseline_rows = materialize_baseline_rows(baseline, max_row_count_u16);
    let total_compared = baseline_rows.len().max(preview.rows.len());
    let emit_count = total_compared.min(max_row_count);
    let is_truncated = total_compared > max_row_count
        || baseline.row_count() > u32::from(max_row_count_u16)
        || preview.is_truncated;

    let mut counts = RowChangeCounts::default();
    let mut rows = Vec::with_capacity(emit_count);
    for (row_idx, row_index) in (0..total_compared).zip(0_u64..) {
        let before_row = baseline_rows.get(row_idx);
        let after_row = preview.rows.get(row_idx).map(|row| &row.cells);
        let (kind, changed_cells) = compare_row(before_row, after_row, &all_columns);
        counts.record(kind);
        if row_idx < emit_count {
            let pinned_diagnostics = preview
                .diagnostics_for_row(row_index)
                .into_iter()
                .cloned()
                .collect();
            rows.push(super::first::StudioRowDiff {
                row_index,
                kind,
                changed_cells,
                pinned_diagnostics,
            });
        }
    }
    debug_assert_eq!(rows.len(), emit_count);
    debug_assert!(emit_count <= max_row_count);

    super::first::StudioDiffPreview {
        added_columns,
        removed_columns,
        added_row_count: counts.added,
        removed_row_count: counts.removed,
        modified_row_count: counts.modified,
        unchanged_row_count: counts.unchanged,
        is_truncated,
        rows,
    }
}

#[derive(Default)]
struct RowChangeCounts {
    added: u32,
    removed: u32,
    modified: u32,
    unchanged: u32,
}

impl RowChangeCounts {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "all StudioRowDiffKind variants map directly to summary counters"
        )
    )]
    const fn record(&mut self, kind: super::first::StudioRowDiffKind) {
        match kind {
            super::first::StudioRowDiffKind::Added => {
                self.added = self.added.saturating_add(1);
            }
            super::first::StudioRowDiffKind::Removed => {
                self.removed = self.removed.saturating_add(1);
            }
            super::first::StudioRowDiffKind::Modified => {
                self.modified = self.modified.saturating_add(1);
            }
            super::first::StudioRowDiffKind::Unchanged => {
                self.unchanged = self.unchanged.saturating_add(1);
            }
        }
    }
}

fn compute_column_changes(
    baseline_columns: &[String],
    preview_columns: &[String],
) -> (Vec<String>, Vec<String>, Vec<String>) {
    let baseline_set: std::collections::BTreeSet<&str> =
        baseline_columns.iter().map(String::as_str).collect();
    let preview_set: std::collections::BTreeSet<&str> =
        preview_columns.iter().map(String::as_str).collect();
    let added: Vec<String> = preview_columns
        .iter()
        .filter(|name| !baseline_set.contains(name.as_str()))
        .cloned()
        .collect();
    let removed: Vec<String> = baseline_columns
        .iter()
        .filter(|name| !preview_set.contains(name.as_str()))
        .cloned()
        .collect();
    let union: std::collections::BTreeSet<String> = baseline_columns
        .iter()
        .chain(preview_columns.iter())
        .cloned()
        .collect();
    debug_assert!(added.len() <= preview_columns.len());
    debug_assert!(removed.len() <= baseline_columns.len());
    (added, removed, union.into_iter().collect())
}

fn materialize_baseline_rows(
    table: &seaglass_runtime::RuntimeTable,
    max_row_count: u16,
) -> Vec<std::collections::BTreeMap<String, String>> {
    let row_count = super::second::bounded_row_u16(table.row_count(), max_row_count);
    let columns = table.columns();
    (0..row_count)
        .map(|row_idx| super::second::project_row_cells(columns, usize::from(row_idx)))
        .collect()
}

fn compare_row(
    before: Option<&std::collections::BTreeMap<String, String>>,
    after: Option<&std::collections::BTreeMap<String, String>>,
    all_columns: &[String],
) -> (
    super::first::StudioRowDiffKind,
    Vec<super::first::StudioCellChange>,
) {
    match (before, after) {
        (None, Some(after_cells)) => {
            let changes = all_columns
                .iter()
                .filter_map(|column| {
                    after_cells
                        .get(column)
                        .map(|value| super::first::StudioCellChange {
                            column: column.clone(),
                            before: None,
                            after: Some(value.clone()),
                        })
                })
                .collect();
            (super::first::StudioRowDiffKind::Added, changes)
        }
        (Some(before_cells), None) => {
            let changes = all_columns
                .iter()
                .filter_map(|column| {
                    before_cells
                        .get(column)
                        .map(|value| super::first::StudioCellChange {
                            column: column.clone(),
                            before: Some(value.clone()),
                            after: None,
                        })
                })
                .collect();
            (super::first::StudioRowDiffKind::Removed, changes)
        }
        (Some(before_cells), Some(after_cells)) => {
            let changes: Vec<super::first::StudioCellChange> = all_columns
                .iter()
                .filter_map(|column| {
                    let old_val = before_cells.get(column);
                    let new_val = after_cells.get(column);
                    if old_val == new_val {
                        None
                    } else {
                        Some(super::first::StudioCellChange {
                            column: column.clone(),
                            before: old_val.cloned(),
                            after: new_val.cloned(),
                        })
                    }
                })
                .collect();
            if changes.is_empty() {
                (super::first::StudioRowDiffKind::Unchanged, changes)
            } else {
                (super::first::StudioRowDiffKind::Modified, changes)
            }
        }
        (None, None) => (super::first::StudioRowDiffKind::Unchanged, Vec::new()),
    }
}

/// Project cross-boundary cell provenance edges from a completed execution receipt.
pub fn project_provenance_from_receipt(
    receipt: &seaglass_runtime::executor_compat::ExecutionReceipt,
) -> Vec<super::first::StudioProvenanceEdge> {
    receipt
        .provenance_edges
        .iter()
        .map(|edge| super::first::StudioProvenanceEdge {
            source_column: edge.source_column.clone(),
            target_column: edge.target_column.clone(),
            derivation_op: edge.derivation_op.clone(),
            rule_id: edge.rule_id.clone(),
        })
        .collect()
}

/// Aggregate streaming batch, handoff transport, and column-projection telemetry from an execution receipt.
pub fn project_streaming_telemetry_from_receipt(
    receipt: &seaglass_runtime::executor_compat::ExecutionReceipt,
) -> Option<super::first::StudioStreamingTelemetry> {
    let mut batches: Option<u64> = None;
    let mut transport: Option<String> = None;
    let mut projected: Option<u64> = None;

    let mut fold = |b: Option<u64>, t: Option<&str>, p: Option<u64>| {
        if let Some(count) = b {
            batches = Some(batches.unwrap_or(0).saturating_add(count));
        }
        if transport.is_none() {
            if let Some(name) = t.filter(|value| !value.trim().is_empty()) {
                transport = Some(name.to_string());
            }
        }
        if let Some(cols) = p {
            projected = Some(projected.unwrap_or(0).saturating_add(cols));
        }
    };

    for item in &receipt.provider_sources {
        fold(
            item.batches_processed,
            item.handoff_transport.as_deref(),
            item.projected_columns_count,
        );
    }
    for item in &receipt.provider_transforms {
        fold(
            item.batches_processed,
            item.handoff_transport.as_deref(),
            item.projected_columns_count,
        );
    }
    for item in &receipt.provider_sinks {
        fold(
            item.batches_processed,
            item.handoff_transport.as_deref(),
            item.projected_columns_count,
        );
    }

    if batches.is_none() && transport.is_none() && projected.is_none() {
        return None;
    }
    Some(super::first::StudioStreamingTelemetry {
        batches_processed: batches,
        handoff_transport: transport,
        projected_columns_count: projected,
    })
}

/// Summarize live binary attestation counts from discovered process-port descriptors.
#[cfg(not(target_arch = "wasm32"))]
pub fn summarize_discovered_attestation(
    entries: &[seaglass_runtime::process_ports::ProcessPortDiscoveryEntry],
) -> super::first::StudioAttestationSummary {
    let mut summary = super::first::StudioAttestationSummary {
        discovered_count: super::second::count_u32(entries.len()),
        ..super::first::StudioAttestationSummary::default()
    };
    for entry in entries {
        match entry.attestation_status {
            seaglass_runtime::process_ports::ProcessPortAttestationStatus::PinnedMatch => {
                summary.pinned_match_count = summary.pinned_match_count.saturating_add(1);
            }
            seaglass_runtime::process_ports::ProcessPortAttestationStatus::PinnedDrift => {
                summary.pinned_drift_count = summary.pinned_drift_count.saturating_add(1);
            }
            seaglass_runtime::process_ports::ProcessPortAttestationStatus::Unpinned => {
                summary.unpinned_count = summary.unpinned_count.saturating_add(1);
            }
            seaglass_runtime::process_ports::ProcessPortAttestationStatus::MissingBinary => {
                summary.missing_binary_count = summary.missing_binary_count.saturating_add(1);
            }
        }
    }
    summary
}
