// src/components/nodecomp.rs
//!
//! Node card component. Orchestrates sub-components for header, source
//! selection, file picking, and apply/error display.

use crate::components::file_picker::FilePicker;
use crate::hooks::use_pipeline_radios;
use crate::services::node_data_service;
use seaglass_types::pipeline::NodeExecutionState;
use seaglass_ui::components::buttons::{Button, ButtonSize, ButtonVariant};
use seaglass_viewmodel::display::domain_types::HistoryActionType;

use crate::commands::CommandHistory;
use crate::models::DataChannel;
use dioxus::prelude::*;
use dioxus_radio::prelude::*;
use seaglass_types::pipeline::{NodeConnectionCandidate, Pipeline};
use seaglass_viewmodel::display::node_ui_logic::{determine_button_state, NodeButtonStateInput};
use tracing::error;

// ============================================================================
// Main orchestrator
// ============================================================================

#[component]
pub fn NodeComp(node_n: usize) -> Element {
    let (global_radio, command_history_radio) = use_pipeline_radios();
    let pipeline_state = global_radio.read();
    debug_assert!(pipeline_state.pipeline.len() <= pipeline_state.pipeline.capacity());
    debug_assert!(node_n <= node_n.saturating_add(1));

    let node_id = pipeline_state.pipeline.get(node_n).map(|n| n.id.to_string());
    let is_selected = node_id
        .as_ref()
        .map(|id| pipeline_state.selected_node_id.as_ref() == Some(id))
        .unwrap_or(false);
    let node = pipeline_state.pipeline.get(node_n);
    let execution_state = node
        .map(|n| &n.execution_state)
        .cloned()
        .unwrap_or_default();

    let available_sources = use_memo(move || {
        let state = global_radio.read();
        node_data_service::get_available_input_source_candidates(node_n, &state.pipeline)
    });
    let join_source_options = use_memo(move || {
        let state = global_radio.read();
        node_data_service::get_available_join_source_candidates(node_n, &state.pipeline)
    });

    let onclick_select_node = make_select_handler(
        node_id.clone(),
        is_selected,
        global_radio,
        command_history_radio,
    );
    let selected_source = use_signal(|| {
        node.map(|n| node_data_service::get_initial_source_value(n, &pipeline_state))
            .unwrap_or_else(|| {
                seaglass_types::pipeline::stable_source_value_from_input_source(
                    &seaglass_kernel::pipeline::input::InputSource::Original,
                )
            })
    });
    sync_source_display(node.map(|n| n.id.to_string()), global_radio, selected_source);
    let on_source_select = make_source_handler(
        node_id.clone(),
        node_n,
        selected_source,
        global_radio,
        command_history_radio,
    );

    let node_name = node.map(|n| n.name.as_str()).unwrap_or("").to_string();
    let node_name = if node_name.is_empty() {
        format!("Node {}", node_n.saturating_add(1))
    } else {
        node_name
    };
    let button_state = compute_button_state(node, &execution_state, pipeline_state.file_loaded);
    let has_validations = node
        .map(|n| !n.validations.is_empty() || n.validation_report.is_some())
        .unwrap_or(false);

    let on_rename =
        make_rename_handler(node_id.clone(), node_n, global_radio, command_history_radio);
    let on_apply = make_apply_handler(node_n, global_radio, command_history_radio);

    let has_join = node
        .map(|n| {
            n.transformations.iter().any(|t| {
                t.enabled && t.type_name == seaglass_types::parsed::TransformationType::Join
            })
        })
        .unwrap_or(false);
    let join_display = node
        .and_then(|n| n.join_source.as_ref())
        .map(seaglass_types::pipeline::stable_source_value_from_input_source)
        .unwrap_or_default();
    let on_join_source_select =
        make_join_source_handler(node_id.clone(), node_n, global_radio, command_history_radio);

    rsx! {
        div {
            class: if is_selected { "node-card compact selected" } else { "node-card compact" },
            "data-testid": "node-card-{node_n}",
            onclick: onclick_select_node,

            NodeHeader {
                node_n, node_name: node_name.clone(), has_validations,
                node: node.map(header_status_node), on_rename,
            }

            NodeContent {
                selected_source: selected_source(),
                available_sources: available_sources(),
                on_source_select,
                has_join_transform: has_join,
                join_source_options: join_source_options(),
                join_source_display: join_display,
                on_join_source_select,
                button_state,
                on_apply,
                execution_state: execution_state.clone(),
                global_radio,
                command_history_radio,
            }
        }
    }
}

/// Node copy for header/status props without runtime frames.
///
/// Dioxus memoizes props with `PartialEq`; `Node` equality would otherwise
/// compare every frame cell by cell. The header only reads validations,
/// execution state and the validation report.
fn header_status_node(node: &seaglass_types::pipeline::Node) -> seaglass_types::pipeline::Node {
    seaglass_types::pipeline::Node {
        input_df: None,
        output_df: None,
        split_unmatched_df: None,
        ..node.clone()
    }
}

fn compute_button_state(
    node: Option<&seaglass_types::pipeline::Node>,
    execution_state: &NodeExecutionState,
    file_loaded: bool,
) -> seaglass_viewmodel::display::node_ui_logic::NodeButtonState {
    if let Some(node) = node {
        determine_button_state(NodeButtonStateInput {
            execution_state,
            has_transformations: !node.transformations.is_empty(),
            has_enabled_transformations: node.transformations.iter().any(|t| t.enabled),
            has_input: node.input_df.is_some() || file_loaded,
            is_dirty: node.dirty,
        })
    } else {
        seaglass_viewmodel::display::node_ui_logic::NodeButtonState {
            text: "Process Data",
            disabled: false,
            css_class: "btn btn-primary btn-sm",
            visible: true,
        }
    }
}

/// Keep selected_source in sync when pipeline state changes.
fn sync_source_display(
    node_id: Option<String>,
    global_radio: Radio<Pipeline, DataChannel>,
    mut selected_source: Signal<String>,
) {
    use_effect(move || {
        let Some(node_id) = node_id.as_ref() else {
            return;
        };
        let state = global_radio.read();
        let Some(idx) = state.pipeline.iter().position(|n| &n.id == node_id) else {
            return;
        };
        let Some(current) = state.pipeline.get(idx) else {
            return;
        };
        let value = node_data_service::get_initial_source_value(current, &state);
        if selected_source() != value {
            selected_source.set(value);
        }
    });
}

/// Inner content of the node card: sources, file picker, apply button, errors.
#[component]
fn NodeContent(
    selected_source: String,
    available_sources: Vec<NodeConnectionCandidate>,
    on_source_select: EventHandler<Event<FormData>>,
    has_join_transform: bool,
    join_source_options: Vec<NodeConnectionCandidate>,
    join_source_display: String,
    on_join_source_select: EventHandler<Event<FormData>>,
    button_state: seaglass_viewmodel::display::node_ui_logic::NodeButtonState,
    on_apply: EventHandler<()>,
    execution_state: NodeExecutionState,
    global_radio: Radio<Pipeline, DataChannel>,
    command_history_radio: Radio<CommandHistory, DataChannel>,
) -> Element {
    rsx! {
        div {
            class: "node-content compact",
            NodeSourceSelector { selected_source, available_sources: available_sources.clone(), on_source_select }
            if has_join_transform {
                div {
                    class: "source-row",
                    label { class: "source-label", "Join With:" }
                    select {
                        class: "source-select compact",
                        "data-testid": "join-source-selector",
                        value: "{join_source_display}",
                        onchange: on_join_source_select,
                        option { value: "", selected: join_source_display.is_empty(), "(none)" }
                        for (source_index, source) in join_source_options.iter().enumerate() {
                            SourceOptionView {
                                source_index,
                                source: source.clone(),
                                selected: source.option.value == join_source_display,
                            }
                        }
                    }
                }
            }
            div {
                class: "file-picker-compact",
                FilePicker { global_radio, command_history: command_history_radio }
            }
            NodeApplyButton { button_state, on_apply }
            NodeErrorDisplay { execution_state }
        }
    }
}

// ============================================================================
// Handler constructors
// ============================================================================

/// Build the click handler for selecting this node.
fn make_select_handler(
    node_id: Option<String>,
    is_selected: bool,
    global_radio: Radio<Pipeline, DataChannel>,
    command_history_radio: Radio<CommandHistory, DataChannel>,
) -> impl FnMut(MouseEvent) {
    debug_assert!(node_id.as_ref().is_none_or(|id| !id.is_empty()));
    debug_assert!(matches!(is_selected, true | false));

    let mut cmd_hist = command_history_radio;
    let mut radio = global_radio;
    move |_| {
        if !is_selected {
            if let Some(ref id) = node_id {
                let id_for_closure = id.clone();
                if let Err(e) = crate::services::state::apply_command(
                    &mut cmd_hist,
                    &mut radio,
                    crate::services::state::Change {
                        description: format!("Select node {id}"),
                        action_type: HistoryActionType::NodeModified,
                        affected_node_id: Some(id.clone()),
                        change_fn: move |pipeline: &mut Pipeline| {
                            pipeline.selected_node_id = Some(id_for_closure);
                        },
                    },
                ) {
                    error!("Failed to select node: {e}");
                }
            }
        }
    }
}

fn make_rename_handler(
    node_id: Option<String>,
    node_n: usize,
    global_radio: Radio<Pipeline, DataChannel>,
    command_history_radio: Radio<CommandHistory, DataChannel>,
) -> impl FnMut(String) {
    debug_assert!(node_id.as_ref().is_none_or(|id| !id.is_empty()));
    debug_assert!(node_n <= node_n.saturating_add(1));

    let mut cmd_hist = command_history_radio;
    let mut radio = global_radio;
    move |new_name: String| {
        if let Err(e) = crate::services::state::apply_command(
            &mut cmd_hist,
            &mut radio,
            crate::services::state::Change {
                description: format!("Rename node to {new_name}"),
                action_type: HistoryActionType::NodeModified,
                affected_node_id: node_id.clone(),
                change_fn: {
                    let new_name = new_name.clone();
                    move |pipeline: &mut Pipeline| {
                        if let Some(n) = pipeline.pipeline.get_mut(node_n) {
                            n.name = new_name;
                        }
                    }
                },
            },
        ) {
            error!("Failed to rename node: {e}");
        }
    }
}

fn make_apply_handler(
    node_n: usize,
    mut radio: Radio<Pipeline, DataChannel>,
    mut cmd_hist: Radio<CommandHistory, DataChannel>,
) -> impl FnMut(()) {
    move |_| {
        if let Err(e) = crate::services::state::transform::apply(node_n, &mut radio, &mut cmd_hist)
        {
            tracing::error!("Failed to apply transformations: {e}");
        }
    }
}

fn make_join_source_handler(
    node_id: Option<String>,
    node_n: usize,
    global_radio: Radio<Pipeline, DataChannel>,
    command_history_radio: Radio<CommandHistory, DataChannel>,
) -> impl FnMut(Event<FormData>) {
    debug_assert!(node_id.as_ref().is_none_or(|id| !id.is_empty()));
    debug_assert!(node_n <= node_n.saturating_add(1));

    let mut cmd_hist = command_history_radio;
    let mut radio = global_radio;
    move |event: Event<FormData>| {
        let new_source = event.value();
        if let Some(ref nid) = node_id {
            if let Err(error) = crate::services::state::transform::change_join_source(
                nid,
                &new_source,
                &mut radio,
                &mut cmd_hist,
            ) {
                error!("Failed to set join source: {error}");
            }
        }
    }
}

/// Build the onchange handler for the source selector.
fn make_source_handler(
    node_id: Option<String>,
    node_n: usize,
    mut selected_source: Signal<String>,
    global_radio: Radio<Pipeline, DataChannel>,
    command_history_radio: Radio<CommandHistory, DataChannel>,
) -> impl FnMut(Event<FormData>) {
    debug_assert!(node_id.as_ref().is_none_or(|id| !id.is_empty()));
    debug_assert!(node_n <= node_n.saturating_add(1));

    let mut cmd_hist = command_history_radio;
    let mut radio = global_radio;
    move |event: Event<FormData>| {
        let new_source = event.value();
        if selected_source() != new_source {
            selected_source.set(new_source.clone());
            if let Some(nid) = node_id.as_ref() {
                if let Err(e) = crate::services::state::transform::change_input_source(
                    nid,
                    node_n,
                    &new_source,
                    &mut radio,
                    &mut cmd_hist,
                ) {
                    error!("Failed to change input source: {}", e);
                }
            }
        }
    }
}

// ============================================================================
// Sub-components
// ============================================================================

/// Header with node number, editable name, and validation status.
#[component]
fn NodeHeader(
    node_n: usize,
    node_name: String,
    has_validations: bool,
    node: Option<seaglass_types::pipeline::Node>,
    on_rename: EventHandler<String>,
) -> Element {
    let mut is_editing = use_signal(|| false);
    let mut edited_name = use_signal(|| node_name.clone());
    let start_editing = {
        let name = node_name.clone();
        move |evt: Event<MouseData>| {
            evt.stop_propagation();
            is_editing.set(true);
            edited_name.set(name.clone());
        }
    };
    let (on_blur, on_key_down) =
        make_name_edit_handlers(node_name.clone(), edited_name, is_editing, on_rename);

    rsx! {
        div {
            class: "node-header compact",
            div {
                class: "node-info",
                span { class: "node-number", "#{node_n.saturating_add(1)}" }
                if is_editing() {
                    input {
                        class: "form-input form-input-sm",
                        value: "{edited_name}",
                        oninput: move |e| { edited_name.set(e.value()); },
                        onkeydown: on_key_down,
                        onblur: on_blur,
                        autofocus: true,
                    }
                } else {
                    span {
                        class: "node-name editable",
                        onclick: start_editing,
                        title: "Click to rename",
                        "{node_name}"
                    }
                }
            }
            if has_validations {
                if let Some(ref n) = node {
                    crate::components::validation_status::ValidationStatus {
                        node: n.clone(),
                        summary: n.validation_report.clone(),
                    }
                }
            }
        }
    }
}

fn make_name_edit_handlers(
    original: String,
    mut edited_name: Signal<String>,
    mut is_editing: Signal<bool>,
    on_rename: EventHandler<String>,
) -> (impl FnMut(Event<FocusData>), impl FnMut(KeyboardEvent)) {
    debug_assert!(original.len() <= original.capacity());
    debug_assert!(std::mem::align_of_val(&on_rename) > 0);

    let mut commit = {
        let original = original.clone();
        move || {
            let new = edited_name().trim().to_string();
            if !new.is_empty() && new != original {
                on_rename.call(new);
            }
            is_editing.set(false);
        }
    };
    let on_blur = {
        let mut c = commit.clone();
        move |_: Event<FocusData>| {
            c();
        }
    };
    let on_key_down = move |evt: KeyboardEvent| match evt.key() {
        Key::Enter => {
            commit();
        }
        Key::Escape => {
            is_editing.set(false);
            edited_name.set(original.clone());
        }
        _ => {}
    };
    (on_blur, on_key_down)
}

/// Source selection dropdown (stateless — receives data via props).
#[component]
fn NodeSourceSelector(
    selected_source: String,
    available_sources: Vec<NodeConnectionCandidate>,
    on_source_select: EventHandler<Event<FormData>>,
) -> Element {
    rsx! {
        div {
            class: "source-row",
            label { class: "source-label", "Source:" }
            select {
                class: "source-select compact",
                "data-testid": "node-selector",
                value: "{selected_source}",
                onchange: move |e| on_source_select.call(e),
                for (source_index, source) in available_sources.iter().enumerate() {
                    SourceOptionView {
                        source_index,
                        source: source.clone(),
                        selected: source.option.value == selected_source,
                    }
                }
            }
        }
    }
}

#[component]
fn SourceOptionView(source_index: usize, source: NodeConnectionCandidate, selected: bool) -> Element {
    let reason_code = source
        .rejection_reason
        .map(|reason| reason.code())
        .unwrap_or("");
    let reason_text = source.rejection_text.unwrap_or("");
    let label = if reason_text.is_empty() {
        source.option.label.clone()
    } else {
        format!("{} — {reason_text}", source.option.label)
    };

    rsx! {
        option {
            key: "{source_index}-{source.option.value}",
            value: "{source.option.value}",
            disabled: !source.available,
            selected,
            title: "{reason_text}",
            "data-rejection-reason": "{reason_code}",
            "aria-label": "{label}",
            "{source.option.label}"
        }
    }
}

/// Apply transformations button.
#[component]
fn NodeApplyButton(
    button_state: seaglass_viewmodel::display::node_ui_logic::NodeButtonState,
    on_apply: EventHandler<()>,
) -> Element {
    if !button_state.visible {
        return rsx! {};
    }

    let variant = if button_state.css_class.contains("btn-primary") {
        ButtonVariant::Primary
    } else {
        ButtonVariant::Secondary
    };
    let is_button_disabled = button_state.disabled;
    let btn_text = button_state.text;

    rsx! {
        div {
            "data-testid": "node-apply-button",
            Button {
                variant,
                scale: ButtonSize::Small,
                is_disabled: is_button_disabled,
                onclick: move |_| {
                    if !is_button_disabled {
                        on_apply.call(());
                    }
                },
                "{btn_text}"
            }
        }
    }
}

/// Error message display for failed node execution.
#[component]
fn NodeErrorDisplay(execution_state: NodeExecutionState) -> Element {
    if let NodeExecutionState::Error(ref error_msg) = execution_state {
        rsx! {
            div {
                class: "node-error-message",
                div { class: "error-icon", "❌" }
                div { class: "error-text", title: "{error_msg}", "{error_msg}" }
            }
        }
    } else {
        rsx! {}
    }
}
