//! Pure controller state for the Studio Process-Ports & Live Preview workbench.

use super::model::{
    StudioAttestationSummaryDto, StudioAutocompleteEntry, StudioCellDiagnosticDto,
    StudioCellPinDto, StudioLivePreviewDto, StudioProvenanceEdgeDto, StudioProviderEntryDto,
    StudioStreamingTelemetryDto,
};
use super::workbenchmodel::{
    DatalogContractSummaryDto, HybridOffloadStatusDto, NickelPatchPreviewDto, TableDiffSummaryDto,
};

const MAX_PROVENANCE_WALK_STEPS: usize = 256;

/// Pure controller state for the Studio Process-Ports & Live Preview workbench.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StudioWorkbenchState {
    pub providers: Vec<StudioProviderEntryDto>,
    pub preview: Option<StudioLivePreviewDto>,
    pub streaming_telemetry: Option<StudioStreamingTelemetryDto>,
    pub attestation_summary: Option<StudioAttestationSummaryDto>,
    pub hybrid_offload: Option<HybridOffloadStatusDto>,
    pub table_diff: Option<TableDiffSummaryDto>,
    pub datalog_contracts: Option<DatalogContractSummaryDto>,
    pub nickel_patch_preview: Option<NickelPatchPreviewDto>,
    pub selected_pin: Option<StudioCellPinDto>,
    pub selected_column: Option<String>,
    pub status_message: Option<String>,
    pub is_loading: bool,
}

impl StudioWorkbenchState {
    /// Replace the attached provider catalog while preserving selection if still valid.
    pub fn set_providers(&mut self, providers: Vec<StudioProviderEntryDto>) {
        self.providers = providers;
        self.is_loading = false;
    }

    /// Replace the active live preview and clear stale cell pins outside the new preview.
    pub fn set_preview(&mut self, preview: StudioLivePreviewDto) {
        if let Some(pin) = &self.selected_pin {
            let has_column = preview.columns.iter().any(|col| col.name == pin.column);
            if !has_column {
                self.selected_pin = None;
            }
        }
        self.preview = Some(preview);
        self.is_loading = false;
    }

    /// Pin focus to a specific preview cell `(row_index, column)` and track its column lineage.
    pub fn select_cell(&mut self, row_index: u64, column: String) {
        self.selected_column = Some(column.clone());
        self.selected_pin = Some(StudioCellPinDto { row_index, column });
    }

    /// Jump selection to a diagnostic's pinned cell `(row_index, column)` if present.
    pub fn select_diagnostic(&mut self, diagnostic: &StudioCellDiagnosticDto) {
        if let Some(pin) = diagnostic.cell_pin() {
            self.selected_column = Some(pin.column.clone());
            self.selected_pin = Some(pin);
        } else if let Some(column) = &diagnostic.column {
            self.selected_column = Some(column.clone());
            self.selected_pin = None;
        }
    }

    /// Collect deterministic autocomplete entries across all attached provider endpoints.
    pub fn autocomplete_entries(&self) -> Vec<StudioAutocompleteEntry> {
        let mut entries = Vec::new();
        for provider in &self.providers {
            let endpoints = provider
                .source_endpoints
                .iter()
                .chain(provider.transform_endpoints.iter())
                .chain(provider.sink_endpoints.iter());
            for endpoint in endpoints {
                for column in &endpoint.columns {
                    entries.push(StudioAutocompleteEntry {
                        provider: provider.name.clone(),
                        endpoint: endpoint.name.clone(),
                        mode: endpoint.mode.clone(),
                        column: column.name.clone(),
                        data_type: column.data_type.clone(),
                        nullable: column.nullable,
                    });
                }
            }
        }
        entries
    }

    /// Return diagnostics pinned to the currently selected cell.
    pub fn selected_cell_diagnostics(&self) -> Vec<&StudioCellDiagnosticDto> {
        let (Some(preview), Some(pin)) = (&self.preview, &self.selected_pin) else {
            return Vec::new();
        };
        preview
            .diagnostics
            .iter()
            .filter(|diag| {
                diag.row_index == Some(pin.row_index)
                    && diag.column.as_deref() == Some(pin.column.as_str())
            })
            .collect()
    }

    /// Trace derivation edges reaching `target_column` iteratively (bounded, cycle-safe).
    pub fn provenance_trace_for_column(
        &self,
        target_column: &str,
    ) -> Vec<&StudioProvenanceEdgeDto> {
        let Some(preview) = &self.preview else {
            return Vec::new();
        };
        let mut visited_targets = std::collections::BTreeSet::new();
        let mut queue = std::collections::VecDeque::new();
        let mut trace = Vec::new();
        if visited_targets.insert(target_column) {
            queue.push_back(target_column);
        }
        let mut steps = 0_usize;
        while let Some(current_target) = queue.pop_front() {
            if steps >= MAX_PROVENANCE_WALK_STEPS {
                break;
            }
            steps = steps.saturating_add(1);
            for edge in &preview.provenance_edges {
                if edge.target_column == current_target {
                    trace.push(edge);
                    if visited_targets.insert(edge.source_column.as_str()) {
                        queue.push_back(edge.source_column.as_str());
                    }
                }
            }
        }
        trace
    }

    /// Return the provenance chain for the currently selected column, or all edges when unselected.
    pub fn selected_provenance_trace(&self) -> Vec<&StudioProvenanceEdgeDto> {
        if let Some(column) = self.selected_column.as_deref() {
            let traced = self.provenance_trace_for_column(column);
            if !traced.is_empty() {
                return traced;
            }
        }
        self.preview
            .as_ref()
            .map(|preview| preview.provenance_edges.iter().collect())
            .unwrap_or_default()
    }

    /// Count attached providers with a pinned `executable_blake3` digest.
    pub fn pinned_provider_count(&self) -> u32 {
        count_u32(
            self.providers
                .iter()
                .filter(|provider| provider.attestation_pinned)
                .count(),
        )
    }

    /// Count attached providers without a pinned `executable_blake3` digest.
    pub fn unpinned_provider_count(&self) -> u32 {
        count_u32(
            self.providers
                .iter()
                .filter(|provider| !provider.attestation_pinned)
                .count(),
        )
    }

    /// Record aggregated streaming and column-projection telemetry for the active preview.
    pub fn set_streaming_telemetry(&mut self, telemetry: Option<StudioStreamingTelemetryDto>) {
        self.streaming_telemetry = telemetry;
    }

    /// Record discovered and reloaded binary attestation counts.
    pub fn set_attestation_summary(&mut self, summary: StudioAttestationSummaryDto) {
        self.attestation_summary = Some(summary);
    }

    /// Return the discovered process-port descriptor count, or 0 when unavailable.
    pub fn discovered_provider_count(&self) -> u32 {
        self.attestation_summary
            .as_ref()
            .map_or(0, |summary| summary.discovered_count)
    }

    /// Return the reloaded process-port provider count, or 0 when unavailable.
    pub fn reloaded_provider_count(&self) -> u32 {
        self.attestation_summary
            .as_ref()
            .map_or(0, |summary| summary.reloaded_count)
    }

    /// Return the drifted process-port binary count, or 0 when unavailable.
    pub fn drifted_provider_count(&self) -> u32 {
        self.attestation_summary
            .as_ref()
            .map_or(0, |summary| summary.pinned_drift_count)
    }

    /// Record hybrid browser-vs-daemon offload status telemetry.
    pub fn set_hybrid_offload(&mut self, status: HybridOffloadStatusDto) {
        self.hybrid_offload = Some(status);
        self.is_loading = false;
    }

    /// Record a semantic table diff summary.
    pub fn set_table_diff(&mut self, diff: TableDiffSummaryDto) {
        self.table_diff = Some(diff);
        self.is_loading = false;
    }

    /// Return true when the active table diff summary reports row or schema drift.
    pub fn has_table_diff_drift(&self) -> bool {
        self.table_diff
            .as_ref()
            .is_some_and(TableDiffSummaryDto::has_drift)
    }

    /// Record Datalog contract verification and lineage trace summary.
    pub fn set_datalog_contracts(&mut self, summary: DatalogContractSummaryDto) {
        self.datalog_contracts = Some(summary);
        self.is_loading = false;
    }

    /// Return failed Datalog contract count, or 0 when no contract summary is loaded.
    pub fn failed_contract_count(&self) -> u32 {
        self.datalog_contracts
            .as_ref()
            .map_or(0, |summary| summary.contracts_failed)
    }

    /// Set or clear the active bidirectional `.ncl` patch diff preview.
    pub fn set_nickel_patch_preview(&mut self, preview: Option<NickelPatchPreviewDto>) {
        self.nickel_patch_preview = preview;
        self.is_loading = false;
    }

    /// Return true when there is an unapplied bidirectional `.ncl` patch preview.
    pub fn has_unapplied_nickel_patch(&self) -> bool {
        self.nickel_patch_preview
            .as_ref()
            .is_some_and(|patch| patch.has_unapplied_changes && !patch.hunks.is_empty())
    }
}

fn count_u32(len: usize) -> u32 {
    match u32::try_from(len) {
        Ok(value) => value,
        Err(_) => u32::MAX,
    }
}
