//! Pure projections from runtime execution results and provider manifests into Studio models.

const HARD_MAX_ROWS_U16: u16 = 1_000;

struct DiagnosticOrigin<'a> {
    provider: &'a str,
    operation: &'a str,
    phase: super::first::StudioDiagnosticPhase,
}

/// Project a completed `RuntimeExecutionResult` into a bounded `StudioLivePreview`.
pub fn project_live_preview(
    result: &seaglass_runtime::RuntimeExecutionResult,
    max_rows: u32,
    is_dry_run: bool,
) -> super::first::StudioLivePreview {
    let total_row_count = result.output.row_count();
    let bounded_rows = clamp_row_count(max_rows);
    let is_truncated = total_row_count > u32::from(bounded_rows);
    let preview_table = result.output.head(usize::from(bounded_rows));
    let columns = preview_table
        .columns()
        .iter()
        .map(|column| super::first::StudioPreviewColumn {
            name: column.name().to_string(),
            data_type: super::first::format_runtime_data_type(column.data_type()).to_string(),
        })
        .collect();
    let rows = project_preview_rows(&preview_table, bounded_rows);
    let diagnostics = project_diagnostics_from_receipt(&result.receipt);
    let provenance_edges = super::third::project_provenance_from_receipt(&result.receipt);
    let streaming_telemetry =
        super::third::project_streaming_telemetry_from_receipt(&result.receipt);
    let (pinned_count, error_count, warning_count) = summarize_diagnostics(&diagnostics);
    debug_assert!(rows.len() <= usize::from(bounded_rows));
    debug_assert_eq!(is_truncated, total_row_count > u32::from(bounded_rows));

    super::first::StudioLivePreview {
        columns,
        rows,
        total_row_count,
        is_truncated,
        is_dry_run,
        diagnostics,
        provenance_edges,
        pinned_diagnostic_count: pinned_count,
        error_diagnostic_count: error_count,
        warning_diagnostic_count: warning_count,
        is_validation_passed: result.validation.error_count == 0,
        validation_error_count: u64::from(count_u32(result.validation.error_count)),
        streaming_telemetry,
        attestation_summary: None,
    }
}

/// Project redacted cell-pinned diagnostics from a completed execution receipt.
pub fn project_diagnostics_from_receipt(
    receipt: &seaglass_runtime::executor_compat::ExecutionReceipt,
) -> Vec<super::first::StudioCellDiagnostic> {
    collect_all_provider_diagnostics(
        &receipt.provider_sources,
        &receipt.provider_transforms,
        &receipt.provider_sinks,
    )
}

/// Project redacted cell-pinned diagnostics retained on a failed execution receipt.
pub fn project_diagnostics_from_failure(
    receipt: &seaglass_runtime::executor_compat::ExecutionFailureReceipt,
) -> Vec<super::first::StudioCellDiagnostic> {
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
) -> Vec<super::first::StudioCellDiagnostic> {
    let source_iter = sources.iter().flat_map(|source| {
        let origin = DiagnosticOrigin {
            provider: &source.provider,
            operation: &source.operation,
            phase: super::first::StudioDiagnosticPhase::Source,
        };
        map_provider_diagnostics(origin, &source.diagnostics)
    });
    let transform_iter = transforms.iter().flat_map(|transform| {
        let origin = DiagnosticOrigin {
            provider: &transform.provider,
            operation: &transform.operation,
            phase: super::first::StudioDiagnosticPhase::Transform,
        };
        map_provider_diagnostics(origin, &transform.diagnostics)
    });
    let sink_iter = sinks.iter().flat_map(|sink| {
        let origin = DiagnosticOrigin {
            provider: &sink.provider,
            operation: &sink.operation,
            phase: super::first::StudioDiagnosticPhase::Sink,
        };
        map_provider_diagnostics(origin, &sink.diagnostics)
    });
    let diagnostics: Vec<super::first::StudioCellDiagnostic> =
        source_iter.chain(transform_iter).chain(sink_iter).collect();
    debug_assert!(diagnostics.len() >= sinks.iter().map(|s| s.diagnostics.len()).sum::<usize>());
    debug_assert!(diagnostics.len() >= sources.iter().map(|s| s.diagnostics.len()).sum::<usize>());
    diagnostics
}

/// Project attached `PluginManifest` values into Studio provider catalog entries.
pub fn project_provider_catalog(
    manifests: &[seaglass_registry_model::PluginManifest],
) -> Vec<super::first::StudioProviderCatalogEntry> {
    let empty = std::collections::BTreeMap::new();
    project_provider_catalog_with_attestation(manifests, &empty)
}

/// Project attached `PluginManifest` values with optional `executable_blake3` digest pins.
pub fn project_provider_catalog_with_attestation(
    manifests: &[seaglass_registry_model::PluginManifest],
    pinned_digests: &std::collections::BTreeMap<String, String>,
) -> Vec<super::first::StudioProviderCatalogEntry> {
    manifests
        .iter()
        .map(|manifest| project_manifest(manifest, pinned_digests.get(&manifest.provider.name)))
        .collect()
}

fn project_manifest(
    manifest: &seaglass_registry_model::PluginManifest,
    pinned_digest: Option<&String>,
) -> super::first::StudioProviderCatalogEntry {
    super::first::StudioProviderCatalogEntry {
        name: manifest.provider.name.clone(),
        version: manifest.provider.version.clone(),
        display_name: manifest.provider.display_name.clone(),
        description: manifest.provider.description.clone(),
        adapter: manifest.provider.adapter,
        capabilities: manifest.provider.capabilities.clone(),
        executable_blake3: pinned_digest.cloned(),
        attestation_pinned: pinned_digest.is_some(),
        source_endpoints: manifest
            .source_endpoints
            .iter()
            .map(project_endpoint)
            .collect(),
        sink_endpoints: manifest
            .sink_endpoints
            .iter()
            .map(project_endpoint)
            .collect(),
        transform_endpoints: manifest
            .transform_endpoints
            .iter()
            .map(project_endpoint)
            .collect(),
    }
}

fn project_endpoint(
    endpoint: &seaglass_registry_model::EndpointMetadata,
) -> super::first::StudioProviderEndpoint {
    let columns = match &endpoint.table_schema {
        seaglass_registry_model::TableSchemaRef::Schema(table_schema) => {
            table_schema.fields.iter().map(project_field).collect()
        }
        seaglass_registry_model::TableSchemaRef::Any
        | seaglass_registry_model::TableSchemaRef::SameAsInput
        | seaglass_registry_model::TableSchemaRef::HostRef(_) => Vec::new(),
    };
    let parameter_names: Vec<String> = endpoint
        .parameter_schema
        .fields
        .iter()
        .map(|field| field.name.clone())
        .collect();
    debug_assert_eq!(
        parameter_names.len(),
        endpoint.parameter_schema.fields.len()
    );
    debug_assert!(!endpoint.name.is_empty());
    super::first::StudioProviderEndpoint {
        name: endpoint.name.clone(),
        mode: endpoint.mode,
        display_name: endpoint.display_name.clone(),
        description: endpoint.description.clone(),
        capabilities: endpoint.capabilities.clone(),
        table_schema_ref: endpoint.table_schema.clone(),
        columns,
        parameter_names,
    }
}

fn project_field(
    field: &seaglass_registry_model::FieldSchema,
) -> super::first::StudioProviderColumn {
    super::first::StudioProviderColumn {
        name: field.name.clone(),
        data_type: super::first::format_abi_data_type(&field.data_type).to_string(),
        nullable: field.nullable,
    }
}

fn project_preview_rows(
    table: &seaglass_runtime::RuntimeTable,
    max_row_count: u16,
) -> Vec<super::first::StudioPreviewRow> {
    let row_count = bounded_row_u16(table.row_count(), max_row_count);
    let columns = table.columns();
    (0..row_count)
        .map(|row_idx| super::first::StudioPreviewRow {
            row_index: u64::from(row_idx),
            cells: project_row_cells(columns, usize::from(row_idx)),
        })
        .collect()
}

pub(crate) fn project_row_cells(
    columns: &[seaglass_runtime::RuntimeColumn],
    row_idx: usize,
) -> std::collections::BTreeMap<String, String> {
    columns
        .iter()
        .map(|column| {
            let text = column
                .values()
                .get(row_idx)
                .map(|value| value.as_display_text())
                .unwrap_or_default();
            (column.name().to_string(), text)
        })
        .collect()
}

pub(crate) fn clamp_row_count(max_rows: u32) -> u16 {
    let capped = max_rows.min(u32::from(HARD_MAX_ROWS_U16));
    match u16::try_from(capped) {
        Ok(value) => value,
        Err(_) => HARD_MAX_ROWS_U16,
    }
}

pub(crate) fn bounded_row_u16(row_count: u32, max_row_count: u16) -> u16 {
    let capped = row_count.min(u32::from(max_row_count));
    match u16::try_from(capped) {
        Ok(value) => value,
        Err(_) => max_row_count,
    }
}

pub(crate) fn count_u32(len: usize) -> u32 {
    match u32::try_from(len) {
        Ok(value) => value,
        Err(_) => u32::MAX,
    }
}

fn map_provider_diagnostics(
    origin: DiagnosticOrigin<'_>,
    items: &[seaglass_runtime::executor_compat::ProviderDiagnosticReceipt],
) -> Vec<super::first::StudioCellDiagnostic> {
    items
        .iter()
        .map(|item| super::first::StudioCellDiagnostic {
            provider: origin.provider.to_string(),
            operation: origin.operation.to_string(),
            phase: origin.phase,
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

fn summarize_diagnostics(diagnostics: &[super::first::StudioCellDiagnostic]) -> (u32, u32, u32) {
    let mut pinned = 0_u32;
    let mut errors = 0_u32;
    let mut warnings = 0_u32;
    for diagnostic in diagnostics {
        if diagnostic.cell_pin().is_some() {
            pinned = pinned.saturating_add(1);
        }
        if diagnostic.severity.eq_ignore_ascii_case("error") {
            errors = errors.saturating_add(1);
        } else if diagnostic.severity.eq_ignore_ascii_case("warning") {
            warnings = warnings.saturating_add(1);
        }
    }
    (pinned, errors, warnings)
}
