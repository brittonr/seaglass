//! Pure mappings from daemon HTTP DTOs and viewmodel projections into `seaglass-ui` Studio DTOs.

use super::dto::{
    DaemonDiscoverProcessPortsResponseDto, DaemonLivePreviewDiagnosticDto,
    DaemonLivePreviewResponseDto, DaemonProvenanceEdgeDto, DaemonProviderCatalogDto,
    DaemonProviderEndpointDto, DaemonProviderManifestDto, DaemonReloadProcessPortsResponseDto,
};

/// Map a daemon `/process-ports` catalog DTO into `seaglass-ui` Studio provider entries.
pub fn map_daemon_catalog_to_studio(
    catalog: &DaemonProviderCatalogDto,
) -> Vec<seaglass_ui::components::studio::StudioProviderEntryDto> {
    catalog.providers.iter().map(map_daemon_provider).collect()
}

/// Extract optional streaming/handoff telemetry from a daemon `POST /preview` response.
pub fn map_daemon_preview_telemetry(
    response: &DaemonLivePreviewResponseDto,
) -> Option<seaglass_ui::components::studio::StudioStreamingTelemetryDto> {
    if response.batches_processed.is_none()
        && response.handoff_transport.is_none()
        && response.projected_columns_count.is_none()
    {
        return None;
    }
    Some(
        seaglass_ui::components::studio::StudioStreamingTelemetryDto {
            batches_processed: response.batches_processed,
            handoff_transport: response.handoff_transport.clone(),
            projected_columns_count: response.projected_columns_count,
        },
    )
}

/// Map a daemon `GET /process-ports/discover` response into a `StudioAttestationSummaryDto`.
pub const fn map_daemon_discover_to_attestation_summary(
    response: &DaemonDiscoverProcessPortsResponseDto,
) -> seaglass_ui::components::studio::StudioAttestationSummaryDto {
    seaglass_ui::components::studio::StudioAttestationSummaryDto {
        discovered_count: response.discovered_count,
        reloaded_count: 0,
        pinned_match_count: response.pinned_match_count,
        pinned_drift_count: response.pinned_drift_count,
        unpinned_count: response.unpinned_count,
        missing_binary_count: response.missing_binary_count,
    }
}

/// Map a daemon `POST /process-ports/reload` response into Studio providers and attestation summary.
pub fn map_daemon_reload_to_studio(
    response: &DaemonReloadProcessPortsResponseDto,
) -> (
    Vec<seaglass_ui::components::studio::StudioProviderEntryDto>,
    seaglass_ui::components::studio::StudioAttestationSummaryDto,
) {
    let providers = response.providers.iter().map(map_daemon_provider).collect();
    let total = u32::try_from(response.providers.len()).unwrap_or(u32::MAX);
    let unpinned_count = total
        .saturating_sub(response.pinned_count)
        .saturating_sub(response.drifted_count);
    let summary = seaglass_ui::components::studio::StudioAttestationSummaryDto {
        discovered_count: total,
        reloaded_count: response.reloaded_count,
        pinned_match_count: response.pinned_count,
        pinned_drift_count: response.drifted_count,
        unpinned_count,
        missing_binary_count: 0,
    };
    (providers, summary)
}

/// Map a daemon `/preview` response DTO into a `seaglass-ui` Studio live preview payload.
pub fn map_daemon_preview_to_studio(
    response: &DaemonLivePreviewResponseDto,
) -> seaglass_ui::components::studio::StudioLivePreviewDto {
    let columns = response
        .columns
        .iter()
        .map(
            |col| seaglass_ui::components::studio::StudioPreviewColumnDto {
                name: col.name.clone(),
                data_type: col.data_type.clone(),
            },
        )
        .collect();
    let rows = response
        .rows
        .iter()
        .enumerate()
        .map(|(idx, row)| {
            let cells = row
                .iter()
                .map(|(key, value)| (key.clone(), format_json_cell(value)))
                .collect();
            seaglass_ui::components::studio::StudioPreviewRowDto {
                row_index: u64::try_from(idx).unwrap_or(u64::MAX),
                cells,
            }
        })
        .collect();
    let diagnostics = response
        .diagnostics
        .iter()
        .map(map_daemon_diagnostic)
        .collect();
    let provenance_edges = response
        .provenance_edges
        .iter()
        .map(map_daemon_provenance_edge)
        .collect();
    seaglass_ui::components::studio::StudioLivePreviewDto {
        columns,
        rows,
        total_row_count: response.total_row_count,
        truncated: response.truncated,
        dry_run: response.dry_run,
        diagnostics,
        provenance_edges,
        validation_passed: response.validation_passed,
        validation_error_count: response.validation_error_count,
    }
}

/// Map `seaglass_viewmodel::preview::StudioProviderCatalogEntry` slices into `seaglass-ui` DTOs.
pub fn map_viewmodel_catalog_to_studio(
    entries: &[seaglass_viewmodel::preview::StudioProviderCatalogEntry],
) -> Vec<seaglass_ui::components::studio::StudioProviderEntryDto> {
    entries.iter().map(map_viewmodel_provider).collect()
}

/// Map a `seaglass_viewmodel::preview::StudioLivePreview` into a `seaglass-ui` DTO.
pub fn map_viewmodel_preview_to_studio(
    preview: &seaglass_viewmodel::preview::StudioLivePreview,
) -> seaglass_ui::components::studio::StudioLivePreviewDto {
    let columns = preview
        .columns
        .iter()
        .map(
            |col| seaglass_ui::components::studio::StudioPreviewColumnDto {
                name: col.name.clone(),
                data_type: col.data_type.clone(),
            },
        )
        .collect();
    let rows = preview
        .rows
        .iter()
        .map(|row| seaglass_ui::components::studio::StudioPreviewRowDto {
            row_index: row.row_index,
            cells: row.cells.clone(),
        })
        .collect();
    let diagnostics = preview
        .diagnostics
        .iter()
        .map(
            |diag| seaglass_ui::components::studio::StudioCellDiagnosticDto {
                provider: diag.provider.clone(),
                operation: diag.operation.clone(),
                phase: format_diagnostic_phase(diag.phase).to_string(),
                severity: diag.severity.clone(),
                code: diag.code.clone(),
                message: diag.message.clone(),
                path: diag.path.clone(),
                row_index: diag.row_index,
                column: diag.column.clone(),
                rule_id: diag.rule_id.clone(),
                fix_hint: diag.fix_hint.clone(),
            },
        )
        .collect();
    let provenance_edges = preview
        .provenance_edges
        .iter()
        .map(
            |edge| seaglass_ui::components::studio::StudioProvenanceEdgeDto {
                source_column: edge.source_column.clone(),
                target_column: edge.target_column.clone(),
                derivation_op: edge.derivation_op.clone(),
                rule_id: edge.rule_id.clone(),
            },
        )
        .collect();
    seaglass_ui::components::studio::StudioLivePreviewDto {
        columns,
        rows,
        total_row_count: preview.total_row_count,
        truncated: preview.is_truncated,
        dry_run: preview.is_dry_run,
        diagnostics,
        provenance_edges,
        validation_passed: preview.is_validation_passed,
        validation_error_count: preview.validation_error_count,
    }
}

fn map_daemon_provider(
    provider: &DaemonProviderManifestDto,
) -> seaglass_ui::components::studio::StudioProviderEntryDto {
    seaglass_ui::components::studio::StudioProviderEntryDto {
        name: provider.name.clone(),
        version: provider.version.clone(),
        display_name: provider.display_name.clone(),
        description: provider.description.clone(),
        capabilities: provider.capabilities.clone(),
        executable_blake3: provider.executable_blake3.clone(),
        attestation_pinned: provider.attestation_pinned || provider.executable_blake3.is_some(),
        source_endpoints: provider
            .source_endpoints
            .iter()
            .map(map_daemon_endpoint)
            .collect(),
        sink_endpoints: provider
            .sink_endpoints
            .iter()
            .map(map_daemon_endpoint)
            .collect(),
        transform_endpoints: provider
            .transform_endpoints
            .iter()
            .map(map_daemon_endpoint)
            .collect(),
    }
}

fn map_daemon_endpoint(
    endpoint: &DaemonProviderEndpointDto,
) -> seaglass_ui::components::studio::StudioProviderEndpointDto {
    seaglass_ui::components::studio::StudioProviderEndpointDto {
        name: endpoint.name.clone(),
        mode: endpoint.mode.clone(),
        display_name: endpoint.display_name.clone(),
        description: endpoint.description.clone(),
        capabilities: endpoint.capabilities.clone(),
        columns: endpoint
            .columns
            .iter()
            .map(
                |col| seaglass_ui::components::studio::StudioProviderColumnDto {
                    name: col.name.clone(),
                    data_type: col.data_type.clone(),
                    nullable: col.nullable,
                },
            )
            .collect(),
        parameter_names: endpoint.parameter_names.clone(),
    }
}

fn map_daemon_diagnostic(
    diag: &DaemonLivePreviewDiagnosticDto,
) -> seaglass_ui::components::studio::StudioCellDiagnosticDto {
    seaglass_ui::components::studio::StudioCellDiagnosticDto {
        provider: diag.provider.clone(),
        operation: diag.operation.clone(),
        phase: diag.phase.clone(),
        severity: diag.severity.clone(),
        code: diag.code.clone(),
        message: diag.message.clone(),
        path: diag.path.clone(),
        row_index: diag.row_index,
        column: diag.column.clone(),
        rule_id: diag.rule_id.clone(),
        fix_hint: diag.fix_hint.clone(),
    }
}

fn map_daemon_provenance_edge(
    edge: &DaemonProvenanceEdgeDto,
) -> seaglass_ui::components::studio::StudioProvenanceEdgeDto {
    seaglass_ui::components::studio::StudioProvenanceEdgeDto {
        source_column: edge.source_column.clone(),
        target_column: edge.target_column.clone(),
        derivation_op: edge.derivation_op.clone(),
        rule_id: edge.rule_id.clone(),
    }
}

fn map_viewmodel_provider(
    entry: &seaglass_viewmodel::preview::StudioProviderCatalogEntry,
) -> seaglass_ui::components::studio::StudioProviderEntryDto {
    seaglass_ui::components::studio::StudioProviderEntryDto {
        name: entry.name.clone(),
        version: entry.version.clone(),
        display_name: entry.display_name.clone(),
        description: entry.description.clone(),
        capabilities: entry
            .capabilities
            .iter()
            .map(|cap| format!("{cap:?}"))
            .collect(),
        executable_blake3: entry.executable_blake3.clone(),
        attestation_pinned: entry.attestation_pinned || entry.executable_blake3.is_some(),
        source_endpoints: entry
            .source_endpoints
            .iter()
            .map(map_viewmodel_endpoint)
            .collect(),
        sink_endpoints: entry
            .sink_endpoints
            .iter()
            .map(map_viewmodel_endpoint)
            .collect(),
        transform_endpoints: entry
            .transform_endpoints
            .iter()
            .map(map_viewmodel_endpoint)
            .collect(),
    }
}

fn map_viewmodel_endpoint(
    endpoint: &seaglass_viewmodel::preview::StudioProviderEndpoint,
) -> seaglass_ui::components::studio::StudioProviderEndpointDto {
    seaglass_ui::components::studio::StudioProviderEndpointDto {
        name: endpoint.name.clone(),
        mode: format!("{:?}", endpoint.mode),
        display_name: endpoint.display_name.clone(),
        description: endpoint.description.clone(),
        capabilities: endpoint
            .capabilities
            .iter()
            .map(|cap| format!("{cap:?}"))
            .collect(),
        columns: endpoint
            .columns
            .iter()
            .map(
                |col| seaglass_ui::components::studio::StudioProviderColumnDto {
                    name: col.name.clone(),
                    data_type: col.data_type.clone(),
                    nullable: col.nullable,
                },
            )
            .collect(),
        parameter_names: endpoint.parameter_names.clone(),
    }
}

const fn format_diagnostic_phase(
    phase: seaglass_viewmodel::preview::StudioDiagnosticPhase,
) -> &'static str {
    match phase {
        seaglass_viewmodel::preview::StudioDiagnosticPhase::Source => "source",
        seaglass_viewmodel::preview::StudioDiagnosticPhase::Transform => "transform",
        seaglass_viewmodel::preview::StudioDiagnosticPhase::Sink => "sink",
    }
}

fn format_json_cell(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::Null => String::new(),
        serde_json::Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}
