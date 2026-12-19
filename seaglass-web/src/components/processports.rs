//! Pure Dioxus reactive panel bridging Web Studio to daemon `/process-ports` and `/preview`.

use dioxus::prelude::*;
use seaglass_ui::components::buttons::{Button, ButtonSize, ButtonVariant};
use seaglass_ui::components::studio::{
    StudioCellPinDto, StudioProcessPortsPanel, StudioWorkbenchState,
};

use crate::services::processports::{
    attach_process_ports, discover_process_ports, evaluate_live_preview, fetch_process_ports,
    map_daemon_catalog_to_studio, map_daemon_discover_to_attestation_summary,
    map_daemon_preview_telemetry, map_daemon_preview_to_studio, map_daemon_reload_to_studio,
    reload_process_ports, DaemonAttachRequestDto, DaemonLivePreviewRequestDto,
    DEFAULT_DAEMON_BASE_URL,
};

/// Props for the Web Studio Process-Ports & Live Preview reactive panel.
#[derive(Props, Clone, PartialEq)]
pub struct ProcessPortsStudioPanelProps {
    #[props(default = DEFAULT_DAEMON_BASE_URL.to_string())]
    pub daemon_base_url: String,
    #[props(default)]
    pub pipeline_source: Option<String>,
    #[props(default)]
    pub attach_config_paths: Vec<String>,
    #[props(default = true)]
    pub is_dry_run: bool,
    #[props(default = 100)]
    pub max_rows: u32,
}

/// Reactive Web Studio panel for inspecting attached providers, previewing rows, pinning
/// redacted diagnostics, and tracing cell provenance against `seaglass-daemon`.
#[component]
pub fn ProcessPortsStudioPanel(props: ProcessPortsStudioPanelProps) -> Element {
    let mut state = use_signal(StudioWorkbenchState::default);

    let refresh_url = props.daemon_base_url.clone();
    let attach_paths = props.attach_config_paths.clone();
    let on_refresh_catalog = move |()| {
        let mut state_signal = state;
        let url = refresh_url.clone();
        let config_paths = attach_paths.clone();
        spawn(async move {
            state_signal.write().is_loading = true;
            let result = if config_paths.is_empty() {
                fetch_process_ports(&url).await
            } else {
                attach_process_ports(&url, &DaemonAttachRequestDto { config_paths }).await
            };
            let mut guard = state_signal.write();
            match result {
                Ok(catalog) => {
                    guard.set_providers(map_daemon_catalog_to_studio(&catalog));
                    guard.status_message = Some(format!(
                        "Loaded {} attached process-port provider(s).",
                        catalog.provider_count
                    ));
                }
                Err(error) => {
                    guard.is_loading = false;
                    guard.status_message = Some(error.to_string());
                }
            }
        });
    };

    let preview_url = props.daemon_base_url.clone();
    let pipeline_source = props.pipeline_source.clone();
    let is_dry_run = props.is_dry_run;
    let max_rows = props.max_rows;
    let on_run_preview = move |()| {
        let mut state_signal = state;
        let url = preview_url.clone();
        let request = DaemonLivePreviewRequestDto {
            pipeline_source: pipeline_source.clone(),
            input_csv: None,
            input_rows: None,
            dry_run: is_dry_run,
            max_rows,
        };
        spawn(async move {
            state_signal.write().is_loading = true;
            let result = evaluate_live_preview(&url, &request).await;
            let mut guard = state_signal.write();
            match result {
                Ok(response) => {
                    let row_count = response.total_row_count;
                    guard.set_preview(map_daemon_preview_to_studio(&response));
                    guard.set_streaming_telemetry(map_daemon_preview_telemetry(&response));
                    guard.status_message = Some(format!(
                        "Live preview evaluated ({row_count} total row(s))."
                    ));
                }
                Err(error) => {
                    guard.is_loading = false;
                    guard.status_message = Some(error.to_string());
                }
            }
        });
    };

    let discover_url = props.daemon_base_url.clone();
    let on_discover_ports = move |_| {
        let mut state_signal = state;
        let url = discover_url.clone();
        spawn(async move {
            state_signal.write().is_loading = true;
            let result = discover_process_ports(&url).await;
            let mut guard = state_signal.write();
            match result {
                Ok(discovered) => {
                    let summary = map_daemon_discover_to_attestation_summary(&discovered);
                    guard.set_attestation_summary(summary);
                    guard.is_loading = false;
                    guard.status_message = Some(format!(
                        "Discovered {} descriptor(s) ({} pinned match, {} drift).",
                        discovered.discovered_count,
                        discovered.pinned_match_count,
                        discovered.pinned_drift_count
                    ));
                }
                Err(error) => {
                    guard.is_loading = false;
                    guard.status_message = Some(error.to_string());
                }
            }
        });
    };

    let reload_url = props.daemon_base_url.clone();
    let on_reload_ports = move |_| {
        let mut state_signal = state;
        let url = reload_url.clone();
        spawn(async move {
            state_signal.write().is_loading = true;
            let result = reload_process_ports(&url).await;
            let mut guard = state_signal.write();
            match result {
                Ok(reloaded) => {
                    let (providers, summary) = map_daemon_reload_to_studio(&reloaded);
                    guard.set_providers(providers);
                    guard.set_attestation_summary(summary);
                    guard.status_message = Some(format!(
                        "Hot-reloaded {} provider(s) ({} pinned, {} drifted).",
                        reloaded.reloaded_count, reloaded.pinned_count, reloaded.drifted_count
                    ));
                }
                Err(error) => {
                    guard.is_loading = false;
                    guard.status_message = Some(error.to_string());
                }
            }
        });
    };

    let on_select_pin = move |pin: StudioCellPinDto| {
        state.write().select_cell(pin.row_index, pin.column);
    };

    let on_select_column = move |column: String| {
        state.write().selected_column = Some(column);
    };

    let is_loading = state().is_loading;

    rsx! {
        div {
            class: "web-process-ports-studio-container",
            div {
                class: "web-process-ports-actions",
                Button {
                    variant: ButtonVariant::Secondary,
                    scale: ButtonSize::Small,
                    is_disabled: is_loading,
                    onclick: on_discover_ports,
                    "Discover Ports"
                }
                Button {
                    variant: ButtonVariant::Secondary,
                    scale: ButtonSize::Small,
                    is_disabled: is_loading,
                    onclick: on_reload_ports,
                    "Hot-Reload Ports"
                }
            }
            StudioProcessPortsPanel {
                state: state(),
                on_refresh_catalog,
                on_run_preview,
                on_select_pin,
                on_select_column,
                testid: Some("web-process-ports-studio-panel"),
            }
        }
    }
}
