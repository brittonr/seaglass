//! Dioxus top-level panel and catalog view for Studio Process-Ports & Live Preview.

use dioxus::prelude::*;

use crate::components::alerts::{Alert, AlertVariant};
use crate::components::badges::{Badge, BadgeSize, BadgeVariant};
use crate::components::buttons::{Button, ButtonSize, ButtonVariant};
use crate::components::cards::{Card, CardPadding, CardVariant};

use super::contractsections::{DatalogContractSummarySection, NickelPatchDiffSection};
use super::model::{
    StudioAttestationSummaryDto, StudioAutocompleteEntry, StudioCellPinDto,
    StudioProvenanceEdgeDto, StudioProviderEntryDto, StudioStreamingTelemetryDto,
};
use super::sections::{DiagnosticsSection, LivePreviewSection, ProvenanceSection};
use super::state::StudioWorkbenchState;
use super::workbenchsections::{HybridOffloadStatusSection, TableDiffSummarySection};

/// Props for the reusable Studio Process-Ports & Live Preview panel.
#[derive(Props, Clone, PartialEq)]
pub struct StudioProcessPortsPanelProps {
    pub state: StudioWorkbenchState,
    #[props(default)]
    pub on_refresh_catalog: Option<EventHandler<()>>,
    #[props(default)]
    pub on_run_preview: Option<EventHandler<()>>,
    #[props(default)]
    pub on_select_pin: Option<EventHandler<StudioCellPinDto>>,
    #[props(default)]
    pub on_select_column: Option<EventHandler<String>>,
    #[props(default)]
    pub on_apply_nickel_patch: Option<EventHandler<()>>,
    #[props(default)]
    pub on_discard_nickel_patch: Option<EventHandler<()>>,
    #[props(default)]
    pub testid: Option<&'static str>,
}

/// Studio panel surfacing attached provider catalogs, attestation badges, live preview rows,
/// clickable cell-pinned diagnostics, and cell provenance chains.
#[component]
pub fn StudioProcessPortsPanel(props: StudioProcessPortsPanelProps) -> Element {
    let autocomplete = props.state.autocomplete_entries();
    let provenance_edges: Vec<StudioProvenanceEdgeDto> = props
        .state
        .selected_provenance_trace()
        .into_iter()
        .cloned()
        .collect();
    let pinned_count = props.state.pinned_provider_count();
    let unpinned_count = props.state.unpinned_provider_count();

    rsx! {
        div {
            class: "studio-process-ports-panel",
            "data-testid": props.testid.unwrap_or("studio-process-ports-panel"),
            StudioPanelToolbar {
                provider_count: props.state.providers.len(),
                pinned_count,
                unpinned_count,
                attestation_summary: props.state.attestation_summary.clone(),
                is_loading: props.state.is_loading,
                on_refresh_catalog: props.on_refresh_catalog,
                on_run_preview: props.on_run_preview,
            }
            if let Some(status) = props.state.status_message.clone() {
                Alert {
                    variant: AlertVariant::Info,
                    title: Some("Studio status".to_string()),
                    "{status}"
                }
            }
            if let Some(telemetry) = props.state.streaming_telemetry.clone() {
                StreamingTelemetrySection { telemetry }
            }
            if let Some(offload) = props.state.hybrid_offload.clone() {
                HybridOffloadStatusSection { status: offload }
            }
            if let Some(diff) = props.state.table_diff.clone() {
                TableDiffSummarySection { diff }
            }
            if let Some(contracts) = props.state.datalog_contracts.clone() {
                DatalogContractSummarySection { summary: contracts }
            }
            if let Some(patch_preview) = props.state.nickel_patch_preview.clone() {
                NickelPatchDiffSection {
                    patch_preview,
                    is_loading: props.state.is_loading,
                    on_apply_nickel_patch: props.on_apply_nickel_patch,
                    on_discard_nickel_patch: props.on_discard_nickel_patch,
                }
            }
            ProviderCatalogSection {
                providers: props.state.providers.clone(),
                autocomplete,
            }
            if let Some(preview) = props.state.preview.clone() {
                LivePreviewSection {
                    preview: preview.clone(),
                    selected_pin: props.state.selected_pin.clone(),
                    on_select_pin: props.on_select_pin,
                    on_select_column: props.on_select_column,
                }
                DiagnosticsSection {
                    diagnostics: preview.diagnostics.clone(),
                    selected_pin: props.state.selected_pin.clone(),
                    on_select_pin: props.on_select_pin,
                }
                ProvenanceSection {
                    selected_column: props.state.selected_column.clone(),
                    edges: provenance_edges,
                }
            }
        }
    }
}

#[component]
fn StudioPanelToolbar(
    provider_count: usize,
    pinned_count: u32,
    unpinned_count: u32,
    attestation_summary: Option<StudioAttestationSummaryDto>,
    is_loading: bool,
    on_refresh_catalog: Option<EventHandler<()>>,
    on_run_preview: Option<EventHandler<()>>,
) -> Element {
    rsx! {
        Card {
            variant: CardVariant::Secondary,
            padding: CardPadding::Small,
            class: "studio-toolbar".to_string(),
            div { class: "studio-toolbar-row",
                Badge { variant: BadgeVariant::Info, scale: BadgeSize::Small, "Providers: {provider_count}" }
                Badge { variant: BadgeVariant::Success, scale: BadgeSize::Small, "Pinned: {pinned_count}" }
                if unpinned_count > 0 {
                    Badge { variant: BadgeVariant::Warning, scale: BadgeSize::Small, "Unpinned: {unpinned_count}" }
                }
                if let Some(summary) = attestation_summary {
                    if summary.discovered_count > 0 {
                        Badge { variant: BadgeVariant::Info, scale: BadgeSize::Small, "Discovered: {summary.discovered_count}" }
                    }
                    if summary.reloaded_count > 0 {
                        Badge { variant: BadgeVariant::Success, scale: BadgeSize::Small, "Reloaded: {summary.reloaded_count}" }
                    }
                    if summary.pinned_drift_count > 0 {
                        Badge { variant: BadgeVariant::Error, scale: BadgeSize::Small, "Drifted: {summary.pinned_drift_count}" }
                    }
                    if summary.missing_binary_count > 0 {
                        Badge { variant: BadgeVariant::Warning, scale: BadgeSize::Small, "Missing: {summary.missing_binary_count}" }
                    }
                }
                if let Some(handler) = on_refresh_catalog {
                    Button {
                        variant: ButtonVariant::Secondary,
                        scale: ButtonSize::Small,
                        is_disabled: is_loading,
                        onclick: move |_| handler.call(()),
                        "Refresh Catalog"
                    }
                }
                if let Some(handler) = on_run_preview {
                    Button {
                        variant: ButtonVariant::Primary,
                        scale: ButtonSize::Small,
                        is_disabled: is_loading,
                        onclick: move |_| handler.call(()),
                        "Run Live Preview"
                    }
                }
            }
        }
    }
}

#[component]
fn StreamingTelemetrySection(telemetry: StudioStreamingTelemetryDto) -> Element {
    rsx! {
        Card {
            variant: CardVariant::Secondary,
            padding: CardPadding::Small,
            class: "studio-streaming-telemetry".to_string(),
            div { class: "studio-toolbar-row",
                if let Some(batches) = telemetry.batches_processed {
                    Badge { variant: BadgeVariant::Info, scale: BadgeSize::Small, "Batches: {batches}" }
                }
                if let Some(transport) = telemetry.handoff_transport {
                    Badge { variant: BadgeVariant::Secondary, scale: BadgeSize::Small, "Transport: {transport}" }
                }
                if let Some(columns) = telemetry.projected_columns_count {
                    Badge { variant: BadgeVariant::Info, scale: BadgeSize::Small, "Projected Cols: {columns}" }
                }
            }
        }
    }
}

#[component]
fn ProviderCatalogSection(
    providers: Vec<StudioProviderEntryDto>,
    autocomplete: Vec<StudioAutocompleteEntry>,
) -> Element {
    rsx! {
        Card {
            variant: CardVariant::Default,
            padding: CardPadding::Small,
            class: "studio-provider-catalog".to_string(),
            div { class: "studio-section-title", "Attached Process-Port Providers" }
            if providers.is_empty() {
                div { class: "studio-empty-state", "No process-port providers attached." }
            } else {
                for provider in providers {
                    div {
                        key: "{provider.name}",
                        class: "studio-provider-row",
                        span { class: "studio-provider-name", "{provider.display_name} ({provider.name} v{provider.version})" }
                        if provider.attestation_pinned {
                            Badge {
                                variant: BadgeVariant::Success,
                                scale: BadgeSize::Small,
                                if let Some(prefix) = provider.digest_prefix() {
                                    "PINNED {prefix}"
                                } else {
                                    "PINNED"
                                }
                            }
                        } else {
                            Badge { variant: BadgeVariant::Warning, scale: BadgeSize::Small, "UNPINNED" }
                        }
                    }
                }
            }
            if !autocomplete.is_empty() {
                div { class: "studio-autocomplete-summary",
                    "Schema Autocomplete Columns: {autocomplete.len()}"
                }
            }
        }
    }
}
