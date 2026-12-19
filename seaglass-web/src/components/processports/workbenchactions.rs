//! Reactive action dispatchers for hybrid offload, semantic table diff, and bidirectional `.ncl` sync.

use dioxus::prelude::*;

pub(super) struct HybridOffloadAction {
    pub daemon_base_url: String,
    pub payload_bytes: u64,
    pub policy: crate::services::offload::OffloadPolicy,
    pub pipeline_ncl: String,
    pub input_csv: Option<String>,
}

pub(super) struct TableDiffAction {
    pub daemon_base_url: String,
    pub left_csv: Option<String>,
    pub right_csv: Option<String>,
    pub key_columns: Vec<String>,
}

pub(super) struct NickelDiffPreviewInput<'a> {
    pub current_source: &'a str,
    pub draft_source: &'a str,
}

pub(super) fn spawn_hybrid_offload(
    mut state_signal: Signal<seaglass_ui::components::studio::StudioWorkbenchState>,
    action: HybridOffloadAction,
) {
    let decision = crate::services::offload::decide_execution_target(
        action.payload_bytes,
        &action.policy,
        true,
    );
    debug_assert_ne!(decision.reason, "");
    debug_assert_eq!(decision.payload_bytes, action.payload_bytes);
    if decision.target == crate::services::offload::ExecutionTarget::LocalWasm {
        let mut guard = state_signal.write();
        guard.set_hybrid_offload(crate::services::offload::map_offload_status_to_studio(
            &decision, None,
        ));
        guard.status_message = Some(decision.reason);
        return;
    }
    let request = crate::services::offload::DaemonOffloadExecuteRequestDto {
        pipeline_source: if action.pipeline_ncl.is_empty() {
            None
        } else {
            Some(action.pipeline_ncl)
        },
        input_csv: action.input_csv,
        input_rows: None,
        arrow_ipc_base64: None,
        chunk_rows: None,
        max_memory_bytes: Some(action.policy.threshold_bytes),
        output_format: Some(crate::services::offload::DaemonOffloadOutputFormatDto::Json),
    };
    spawn(async move {
        state_signal.write().is_loading = true;
        let result =
            crate::services::offload::execute_offload(&action.daemon_base_url, &request).await;
        let mut guard = state_signal.write();
        match result {
            Ok(response) => {
                let rows_out = response.rows_out;
                guard.set_hybrid_offload(crate::services::offload::map_offload_status_to_studio(
                    &decision,
                    Some(&response),
                ));
                guard.set_streaming_telemetry(Some(
                    crate::services::offload::map_offload_streaming_telemetry(&response),
                ));
                guard.status_message = Some(format!(
                    "Daemon offload completed ({rows_out} output row(s))."
                ));
            }
            Err(error) => {
                let fallback = crate::services::offload::decide_execution_target(
                    action.payload_bytes,
                    &action.policy,
                    false,
                );
                guard.set_hybrid_offload(crate::services::offload::map_offload_status_to_studio(
                    &fallback, None,
                ));
                guard.status_message = Some(error.to_string());
            }
        }
    });
}

pub(super) fn spawn_table_diff(
    mut state_signal: Signal<seaglass_ui::components::studio::StudioWorkbenchState>,
    action: TableDiffAction,
) {
    debug_assert_ne!(action.daemon_base_url, "");
    let (Some(left), Some(right)) = (action.left_csv, action.right_csv) else {
        state_signal.write().status_message =
            Some("Provide both left and right tabular inputs to run a semantic diff.".to_string());
        return;
    };
    let request = crate::services::offload::DaemonTableDiffRequestDto {
        left: crate::services::offload::DaemonTabularInputDto {
            input_csv: Some(left),
            input_rows: None,
            arrow_ipc_base64: None,
        },
        right: crate::services::offload::DaemonTabularInputDto {
            input_csv: Some(right),
            input_rows: None,
            arrow_ipc_base64: None,
        },
        key_columns: action.key_columns,
        redact_values: true,
        max_sample_changes: Some(64),
    };
    debug_assert!(request.redact_values);
    spawn(async move {
        state_signal.write().is_loading = true;
        let result = crate::services::offload::diff_tables(&action.daemon_base_url, &request).await;
        let mut guard = state_signal.write();
        match result {
            Ok(response) => {
                let mapped = crate::services::offload::map_diff_response_to_studio(&response);
                let has_drift = mapped.has_drift();
                guard.set_table_diff(mapped);
                guard.status_message = Some(if has_drift {
                    "Semantic table diff completed: drift detected.".to_string()
                } else {
                    "Semantic table diff completed: tables are identical.".to_string()
                });
            }
            Err(error) => {
                guard.is_loading = false;
                guard.status_message = Some(error.to_string());
            }
        }
    });
}

pub(super) fn preview_nickel_diff(
    mut state_signal: Signal<seaglass_ui::components::studio::StudioWorkbenchState>,
    input: NickelDiffPreviewInput<'_>,
) {
    let patches = crate::services::nickel_edit_service::compute_minimal_line_diff(
        input.current_source,
        input.draft_source,
    );
    let has_changes = !patches.is_empty();
    let preview = crate::services::nickel_edit_service::map_nickel_patches_to_studio(
        crate::services::nickel_edit_service::NickelPatchProjection {
            direction: "visual_to_nickel",
            target_source: input.draft_source,
            patches: &patches,
            has_unapplied_changes: has_changes,
        },
    );
    let hunk_count = preview.hunks.len();
    debug_assert_eq!(hunk_count, patches.len());
    debug_assert_eq!(preview.has_unapplied_changes, has_changes);
    let mut guard = state_signal.write();
    guard.set_nickel_patch_preview(Some(preview));
    guard.status_message = Some(if has_changes {
        format!("Prepared .ncl diff preview ({hunk_count} minimal hunk(s)).")
    } else {
        "No .ncl differences detected.".to_string()
    });
}

pub(super) fn apply_nickel_draft(
    mut state_signal: Signal<seaglass_ui::components::studio::StudioWorkbenchState>,
    mut active_source: Signal<String>,
    draft_source: &str,
) {
    let current = active_source();
    match crate::services::nickel_edit_service::sync_external_nickel_edit(&current, draft_source) {
        Ok(outcome) => {
            let hunk_count = outcome.patches.len();
            active_source.set(draft_source.to_string());
            let mut guard = state_signal.write();
            guard.set_nickel_patch_preview(None);
            let digest_prefix = &outcome.source_digest_b3[..12.min(outcome.source_digest_b3.len())];
            guard.status_message = Some(format!(
                "Applied verified .ncl patch ({hunk_count} hunk(s), digest {digest_prefix})."
            ));
        }
        Err(error) => {
            state_signal.write().status_message = Some(format!("Nickel sync rejected: {error}"));
        }
    }
}
