//! Semantic table diff adapter delegating directly to `seaglass_runtime::diff`.

/// Decode both tables in `TableDiffRequest` and compute a BLAKE3-sealed semantic diff.
pub fn diff_table_request(
    request: &super::diffdto::TableDiffRequest,
) -> Result<super::diffdto::TableDiffResponse, super::codec::PayloadError> {
    let left_df = super::codec::decode_tabular_input(
        &request.left,
        super::codec::MAX_WORKBENCH_PAYLOAD_BYTES,
    )?;
    let right_df = super::codec::decode_tabular_input(
        &request.right,
        super::codec::MAX_WORKBENCH_PAYLOAD_BYTES,
    )?;
    diff_dataframes(
        &left_df,
        &right_df,
        &request.key_columns,
        request.redact_values,
        request.max_sample_changes,
    )
}

/// Compute a deterministic semantic diff between two Polars `DataFrame`s via `seaglass_runtime::diff`.
pub fn diff_dataframes(
    left: &polars::frame::DataFrame,
    right: &polars::frame::DataFrame,
    key_columns: &[String],
    redact_values: bool,
    max_sample_changes: u32,
) -> Result<super::diffdto::TableDiffResponse, super::codec::PayloadError> {
    let left_table = seaglass_runtime::adapters::polars::data_frame_to_runtime_table(left)
        .map_err(|error| super::codec::PayloadError::InvalidInput {
            reason: format!("left table adapter failed: {error}"),
        })?;
    let right_table = seaglass_runtime::adapters::polars::data_frame_to_runtime_table(right)
        .map_err(|error| super::codec::PayloadError::InvalidInput {
            reason: format!("right table adapter failed: {error}"),
        })?;

    let capped_samples = max_sample_changes.min(super::diffdto::HARD_MAX_SAMPLE_CHANGES);
    debug_assert!(capped_samples <= super::diffdto::HARD_MAX_SAMPLE_CHANGES);
    let max_sample_count = super::codec::u32_to_usize(capped_samples);
    debug_assert!(
        max_sample_count <= super::codec::u32_to_usize(super::diffdto::HARD_MAX_SAMPLE_CHANGES)
    );
    let options = seaglass_runtime::diff::TableDiffOptions {
        key_columns: key_columns.to_vec(),
        max_sample_changes: max_sample_count,
        redact_values,
    };
    let report = seaglass_runtime::diff::diff_runtime_tables(&left_table, &right_table, &options)
        .map_err(|error| super::codec::PayloadError::InvalidInput {
        reason: error.to_string(),
    })?;
    Ok(project_runtime_diff_report(report))
}

fn project_runtime_diff_report(
    report: seaglass_runtime::diff::TableDiffReport,
) -> super::diffdto::TableDiffResponse {
    let has_drift = report.has_drift();
    debug_assert_eq!(
        report.schema_version,
        seaglass_runtime::diff::TABLE_DIFF_SCHEMA_VERSION
    );
    debug_assert_eq!(report.receipt_digest_b3.len(), 64);

    let type_changes = report
        .type_changes
        .into_iter()
        .map(|entry| super::diffdto::ColumnTypeChange {
            column: entry.column,
            left_type: entry.left_type,
            right_type: entry.right_type,
        })
        .collect();
    let sample_changes = report
        .sample_changes
        .into_iter()
        .map(|change| super::diffdto::TableDiffCellChange {
            row_key_hash: change.row_key_hash,
            column: change.column,
            change_kind: change.change_kind.as_str().to_string(),
            left_preview: change.left_preview,
            right_preview: change.right_preview,
        })
        .collect();

    super::diffdto::TableDiffResponse {
        schema_version: report.schema_version,
        key_columns: report.key_columns,
        values_redacted: report.redact_values,
        has_drift,
        added_columns: report.added_columns,
        removed_columns: report.removed_columns,
        type_changes,
        left_rows: report.left_rows,
        right_rows: report.right_rows,
        added_rows: report.added_rows,
        removed_rows: report.removed_rows,
        modified_rows: report.modified_rows,
        unchanged_rows: report.unchanged_rows,
        column_mutation_counts: report.column_mutation_counts,
        sample_changes,
        receipt_digest_b3: report.receipt_digest_b3,
    }
}
