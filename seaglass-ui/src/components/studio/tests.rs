//! Unit tests for the Studio Process-Ports & Live Preview controller state.

use super::model::{
    StudioCellDiagnosticDto, StudioCellPinDto, StudioLivePreviewDto, StudioPreviewColumnDto,
    StudioPreviewRowDto, StudioProvenanceEdgeDto, StudioProviderColumnDto,
    StudioProviderEndpointDto, StudioProviderEntryDto,
};
use super::state::StudioWorkbenchState;

fn sample_provider(name: &str, digest: Option<&str>) -> StudioProviderEntryDto {
    StudioProviderEntryDto {
        name: name.to_string(),
        version: "1.0.0".to_string(),
        display_name: format!("Provider {name}"),
        description: "Test process-port provider".to_string(),
        capabilities: vec!["source_read".to_string(), "transform_execute".to_string()],
        executable_blake3: digest.map(str::to_string),
        attestation_pinned: digest.is_some(),
        source_endpoints: vec![StudioProviderEndpointDto {
            name: "read_records".to_string(),
            mode: "source".to_string(),
            display_name: "Read Records".to_string(),
            description: "Read tabular records".to_string(),
            capabilities: vec!["source_read".to_string()],
            columns: vec![
                StudioProviderColumnDto {
                    name: "raw_amount".to_string(),
                    data_type: "float64".to_string(),
                    nullable: false,
                },
                StudioProviderColumnDto {
                    name: "account_code".to_string(),
                    data_type: "utf8".to_string(),
                    nullable: false,
                },
            ],
            parameter_names: vec!["as_of".to_string()],
        }],
        sink_endpoints: Vec::new(),
        transform_endpoints: Vec::new(),
    }
}

fn sample_preview() -> StudioLivePreviewDto {
    let mut row0 = std::collections::BTreeMap::new();
    row0.insert("net_amount".to_string(), "42.50".to_string());
    row0.insert("account_code".to_string(), "ACC-01".to_string());

    StudioLivePreviewDto {
        columns: vec![
            StudioPreviewColumnDto {
                name: "net_amount".to_string(),
                data_type: "float".to_string(),
            },
            StudioPreviewColumnDto {
                name: "account_code".to_string(),
                data_type: "text".to_string(),
            },
        ],
        rows: vec![StudioPreviewRowDto {
            row_index: 0,
            cells: row0,
        }],
        total_row_count: 1,
        truncated: false,
        dry_run: true,
        diagnostics: vec![StudioCellDiagnosticDto {
            provider: "ledger-port".to_string(),
            operation: "normalize".to_string(),
            phase: "transform".to_string(),
            severity: "warning".to_string(),
            code: "AMOUNT_ROUNDED".to_string(),
            message: "Amount rounded to two decimal places".to_string(),
            path: None,
            row_index: Some(0),
            column: Some("net_amount".to_string()),
            rule_id: Some("RULE_ROUND_2DP".to_string()),
            fix_hint: Some("Provide exact cent values in source".to_string()),
        }],
        provenance_edges: vec![
            StudioProvenanceEdgeDto {
                source_column: "raw_amount".to_string(),
                target_column: "scaled_amount".to_string(),
                derivation_op: "currency_scale".to_string(),
                rule_id: Some("FX_01".to_string()),
            },
            StudioProvenanceEdgeDto {
                source_column: "scaled_amount".to_string(),
                target_column: "net_amount".to_string(),
                derivation_op: "round_2dp".to_string(),
                rule_id: Some("RULE_ROUND_2DP".to_string()),
            },
        ],
        validation_passed: true,
        validation_error_count: 0,
    }
}

#[test]
fn autocomplete_and_attestation_counts_reflect_attached_providers() {
    let mut state = StudioWorkbenchState::default();
    let digest = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    state.set_providers(vec![
        sample_provider("ledger-port", Some(digest)),
        sample_provider("staging-port", None),
    ]);

    assert_eq!(state.pinned_provider_count(), 1);
    assert_eq!(state.unpinned_provider_count(), 1);
    assert_eq!(state.providers[0].digest_prefix(), Some("0123456789ab"));
    assert_eq!(state.providers[1].digest_prefix(), None);

    let autocomplete = state.autocomplete_entries();
    assert_eq!(autocomplete.len(), 4);
    assert_eq!(autocomplete[0].provider, "ledger-port");
    assert_eq!(autocomplete[0].endpoint, "read_records");
    assert_eq!(autocomplete[0].column, "raw_amount");
}

#[test]
fn selecting_diagnostic_pins_cell_and_resolves_provenance_chain() {
    let mut state = StudioWorkbenchState::default();
    let preview = sample_preview();
    let diag = preview.diagnostics[0].clone();
    state.set_preview(preview);
    state.select_diagnostic(&diag);

    assert_eq!(
        state.selected_pin,
        Some(StudioCellPinDto {
            row_index: 0,
            column: "net_amount".to_string(),
        })
    );
    assert_eq!(state.selected_cell_diagnostics().len(), 1);

    let trace = state.selected_provenance_trace();
    assert_eq!(trace.len(), 2);
    assert_eq!(trace[0].source_column, "scaled_amount");
    assert_eq!(trace[0].target_column, "net_amount");
    assert_eq!(trace[1].source_column, "raw_amount");
    assert_eq!(trace[1].target_column, "scaled_amount");
}

#[test]
fn provenance_trace_terminates_cleanly_on_cyclic_edges() {
    let mut state = StudioWorkbenchState::default();
    let mut preview = sample_preview();
    preview.provenance_edges = vec![
        StudioProvenanceEdgeDto {
            source_column: "col_a".to_string(),
            target_column: "col_b".to_string(),
            derivation_op: "step_1".to_string(),
            rule_id: None,
        },
        StudioProvenanceEdgeDto {
            source_column: "col_b".to_string(),
            target_column: "col_a".to_string(),
            derivation_op: "step_2".to_string(),
            rule_id: None,
        },
    ];
    state.set_preview(preview);
    state.select_cell(0, "col_b".to_string());

    let trace = state.selected_provenance_trace();
    assert_eq!(trace.len(), 2);
}

#[test]
fn streaming_telemetry_and_attestation_summary_update_workbench_state() {
    let mut state = StudioWorkbenchState::default();
    assert_eq!(state.discovered_provider_count(), 0);
    assert_eq!(state.reloaded_provider_count(), 0);
    assert_eq!(state.drifted_provider_count(), 0);

    state.set_streaming_telemetry(Some(super::model::StudioStreamingTelemetryDto {
        batches_processed: Some(8),
        handoff_transport: Some("memfd_sealed".to_string()),
        projected_columns_count: Some(4),
    }));
    state.set_attestation_summary(super::model::StudioAttestationSummaryDto {
        discovered_count: 3,
        reloaded_count: 2,
        pinned_match_count: 2,
        pinned_drift_count: 1,
        unpinned_count: 0,
        missing_binary_count: 0,
    });

    assert_eq!(state.discovered_provider_count(), 3);
    assert_eq!(state.reloaded_provider_count(), 2);
    assert_eq!(state.drifted_provider_count(), 1);
    let telemetry = state.streaming_telemetry.as_ref().expect("telemetry set");
    assert_eq!(telemetry.batches_processed, Some(8));
    assert_eq!(telemetry.handoff_transport.as_deref(), Some("memfd_sealed"));
    assert_eq!(telemetry.projected_columns_count, Some(4));
}
