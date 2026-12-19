//! Pure Dioxus reactive panel bridging Web Studio to daemon `/process-ports`, `/preview`, `/offload`, and `/diff`.

mod actions;
mod workbenchactions;

use dioxus::prelude::*;
use seaglass_ui::components::buttons::{Button, ButtonSize, ButtonVariant};
use seaglass_ui::components::studio::{
    StudioCellPinDto, StudioProcessPortsPanel, StudioWorkbenchState,
};

use crate::services::offload::{
    decide_execution_target, map_offload_status_to_studio, OffloadPolicy,
};
use crate::services::processports::{DaemonLivePreviewRequestDto, DEFAULT_DAEMON_BASE_URL};

/// Props for the Web Studio Process-Ports, Hybrid Offload, and Bidirectional `.ncl` panel.
#[derive(Props, Clone, PartialEq)]
pub struct ProcessPortsStudioPanelProps {
    #[props(default = DEFAULT_DAEMON_BASE_URL.to_string())]
    pub daemon_base_url: String,
    #[props(default)]
    pub pipeline_source: Option<String>,
    #[props(default)]
    pub nickel_draft_source: Option<String>,
    #[props(default)]
    pub attach_config_paths: Vec<String>,
    #[props(default = true)]
    pub is_dry_run: bool,
    #[props(default = 100)]
    pub max_rows: u32,
    #[props(default = 0)]
    pub payload_bytes: u64,
    #[props(default)]
    pub offload_policy: OffloadPolicy,
    #[props(default)]
    pub input_csv: Option<String>,
    #[props(default)]
    pub diff_left_csv: Option<String>,
    #[props(default)]
    pub diff_right_csv: Option<String>,
    #[props(default)]
    pub diff_key_columns: Vec<String>,
}

/// Reactive Web Studio panel for process-port catalogs, live preview, hybrid offload,
/// semantic table diff, Datalog contracts, and bidirectional `.ncl` diff previews.
#[component]
pub fn ProcessPortsStudioPanel(props: ProcessPortsStudioPanelProps) -> Element {
    let initial_decision =
        decide_execution_target(props.payload_bytes, &props.offload_policy, true);
    let mut state = use_signal(move || {
        let mut initial = StudioWorkbenchState::default();
        initial.set_hybrid_offload(map_offload_status_to_studio(&initial_decision, None));
        initial
    });
    let initial_source = props.pipeline_source.clone().unwrap_or_default();
    let active_source = use_signal(move || initial_source);

    let on_refresh_catalog = {
        let url = props.daemon_base_url.clone();
        let config_paths = props.attach_config_paths.clone();
        move |()| actions::spawn_refresh_catalog(state, url.clone(), config_paths.clone())
    };
    let on_run_preview = {
        let url = props.daemon_base_url.clone();
        let is_dry_run = props.is_dry_run;
        let max_rows = props.max_rows;
        let input_csv = props.input_csv.clone();
        move |()| {
            let source = active_source();
            let request = DaemonLivePreviewRequestDto {
                pipeline_source: if source.is_empty() {
                    None
                } else {
                    Some(source)
                },
                input_csv: input_csv.clone(),
                input_rows: None,
                dry_run: is_dry_run,
                max_rows,
            };
            actions::spawn_run_preview(state, url.clone(), request);
        }
    };
    let on_apply_nickel_patch = {
        let draft = props.nickel_draft_source.clone();
        move |()| {
            let next = draft.clone().unwrap_or_else(|| active_source());
            workbenchactions::apply_nickel_draft(state, active_source, &next);
        }
    };
    let on_discard_nickel_patch = move |()| {
        state.write().set_nickel_patch_preview(None);
    };
    let on_select_pin = move |pin: StudioCellPinDto| {
        state.write().select_cell(pin.row_index, pin.column);
    };
    let on_select_column = move |column: String| {
        state.write().selected_column = Some(column);
    };

    rsx! {
        div {
            class: "web-process-ports-studio-container",
            StudioActionsBar {
                panel_props: props.clone(),
                state,
                active_source,
            }
            StudioProcessPortsPanel {
                state: state(),
                on_refresh_catalog,
                on_run_preview,
                on_select_pin,
                on_select_column,
                on_apply_nickel_patch,
                on_discard_nickel_patch,
                testid: Some("web-process-ports-studio-panel"),
            }
        }
    }
}

#[component]
fn StudioActionsBar(
    panel_props: ProcessPortsStudioPanelProps,
    state: Signal<StudioWorkbenchState>,
    active_source: Signal<String>,
) -> Element {
    let is_loading = state().is_loading;
    let discover_url = panel_props.daemon_base_url.clone();
    let reload_url = panel_props.daemon_base_url.clone();
    let offload_url = panel_props.daemon_base_url.clone();
    let diff_url = panel_props.daemon_base_url.clone();
    let input_csv = panel_props.input_csv.clone();
    let left_csv = panel_props.diff_left_csv.clone();
    let right_csv = panel_props.diff_right_csv.clone();
    let key_columns = panel_props.diff_key_columns.clone();
    let draft = panel_props.nickel_draft_source.clone();

    rsx! {
        div {
            class: "web-process-ports-actions",
            Button {
                variant: ButtonVariant::Secondary,
                scale: ButtonSize::Small,
                is_disabled: is_loading,
                onclick: move |_| actions::spawn_discover_ports(state, discover_url.clone()),
                "Discover Ports"
            }
            Button {
                variant: ButtonVariant::Secondary,
                scale: ButtonSize::Small,
                is_disabled: is_loading,
                onclick: move |_| actions::spawn_reload_ports(state, reload_url.clone()),
                "Hot-Reload Ports"
            }
            Button {
                variant: ButtonVariant::Primary,
                scale: ButtonSize::Small,
                is_disabled: is_loading,
                onclick: move |_| {
                    workbenchactions::spawn_hybrid_offload(
                        state,
                        workbenchactions::HybridOffloadAction {
                            daemon_base_url: offload_url.clone(),
                            payload_bytes: panel_props.payload_bytes,
                            policy: panel_props.offload_policy,
                            pipeline_ncl: active_source(),
                            input_csv: input_csv.clone(),
                        },
                    );
                },
                "Run Hybrid Offload"
            }
            Button {
                variant: ButtonVariant::Secondary,
                scale: ButtonSize::Small,
                is_disabled: is_loading,
                onclick: move |_| {
                    workbenchactions::spawn_table_diff(
                        state,
                        workbenchactions::TableDiffAction {
                            daemon_base_url: diff_url.clone(),
                            left_csv: left_csv.clone(),
                            right_csv: right_csv.clone(),
                            key_columns: key_columns.clone(),
                        },
                    );
                },
                "Run Table Diff"
            }
            Button {
                variant: ButtonVariant::Secondary,
                scale: ButtonSize::Small,
                is_disabled: is_loading,
                onclick: move |_| {
                    let current = active_source();
                    let next = draft.clone().unwrap_or_else(|| current.clone());
                    workbenchactions::preview_nickel_diff(
                        state,
                        workbenchactions::NickelDiffPreviewInput {
                            current_source: &current,
                            draft_source: &next,
                        },
                    );
                },
                "Preview .ncl Diff"
            }
        }
    }
}
