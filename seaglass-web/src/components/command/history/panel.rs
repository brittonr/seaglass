//! Imperative shell: command history panel for displaying and managing executed commands.

use dioxus::prelude::*;

type Entries = Vec<crate::commands::CommandEntry>;
type TimelineRadio =
    dioxus_radio::prelude::Radio<crate::commands::CommandHistory, crate::models::DataChannel>;
type PipelineRadio =
    dioxus_radio::prelude::Radio<seaglass_types::pipeline::Pipeline, crate::models::DataChannel>;
type SelectionSignal = Signal<std::collections::HashSet<usize>>;
type NodeTimelineEntries =
    Vec<seaglass_viewmodel::display::history_display::NodeHistoryTimelineEntry>;

const HISTORY_DISPLAY_INDEX_OFFSET: u64 = 1;

/// Event handlers for the command history panel.
#[derive(Clone, PartialEq)]
struct Handlers {
    open_save_dialog: EventHandler<()>,
    close_panel: EventHandler<()>,
    undo_all: EventHandler<()>,
    redo_all: EventHandler<()>,
}

fn handlers(
    mut show_save_dialog: Signal<bool>,
    mut show_panel: Signal<bool>,
    mut command_history_radio: TimelineRadio,
    mut global_radio: PipelineRadio,
) -> Handlers {
    debug_assert!(show_panel());
    if show_save_dialog() {
        debug_assert!(show_panel());
    }

    Handlers {
        open_save_dialog: EventHandler::new(move |_: ()| {
            show_save_dialog.set(true);
        }),
        close_panel: EventHandler::new(move |_: ()| {
            show_panel.set(false);
        }),
        undo_all: EventHandler::new(move |_: ()| {
            crate::services::history_navigation_service::undo_all(
                &mut command_history_radio,
                &mut global_radio,
            );
        }),
        redo_all: EventHandler::new(move |_: ()| {
            crate::services::history_navigation_service::redo_all(
                &mut command_history_radio,
                &mut global_radio,
            );
        }),
    }
}

/// Visual timeline panel for command history navigation.
#[component]
pub fn View(
    command_history_radio: TimelineRadio,
    global_radio: PipelineRadio,
    show_panel: Signal<bool>,
) -> Element {
    let selected_entries = use_signal(std::collections::HashSet::<usize>::new);
    let comparison_mode = use_signal(|| false);
    let show_save_dialog = use_signal(|| false);

    if !show_panel() {
        return rsx! {};
    }

    let handlers = handlers(
        show_save_dialog,
        show_panel,
        command_history_radio,
        global_radio,
    );

    let (history_state, timeline) = {
        let command_history = command_history_radio.read();
        (command_history.state(), command_history.get_timeline())
    };

    rsx! {
        div {
            class: "panel panel-timeline",
            "data-testid": "command-history-panel",

            Header { handlers: handlers.clone(), is_timeline_empty: timeline.is_empty() }
            Body {
                timeline: timeline.clone(),
                history_state,
                handlers,
                comparison_mode,
                selected_entries,
                command_history_radio,
                global_radio,
            }
            if show_save_dialog() {
                super::dialog::View { show_dialog: show_save_dialog, timeline: timeline.clone() }
            }
        }
    }
}

#[component]
fn Header(handlers: Handlers, is_timeline_empty: bool) -> Element {
    rsx! {
        div {
            class: "panel-header",
            h2 { "Command History" }
            div {
                class: "panel-header-controls",
                seaglass_ui::components::buttons::Button {
                    variant: seaglass_ui::components::buttons::ButtonVariant::Secondary,
                    scale: seaglass_ui::components::buttons::ButtonSize::Small,
                    onclick: move |_| handlers.open_save_dialog.call(()),
                    is_disabled: is_timeline_empty,
                    "📤 Export"
                }
                seaglass_ui::components::buttons::Button {
                    variant: seaglass_ui::components::buttons::ButtonVariant::Secondary,
                    scale: seaglass_ui::components::buttons::ButtonSize::Small,
                    onclick: move |_| handlers.close_panel.call(()),
                    "✖"
                }
            }
        }
    }
}

#[component]
fn NodeHistoryFocus(selected_node_id: Option<String>, entries: NodeTimelineEntries) -> Element {
    rsx! {
        section {
            class: "node-history-diff-panel",
            "data-testid": "node-history-diff-panel",
            "aria-label": "Selected node command history and diffs",
            if let Some(node_id) = selected_node_id {
                div {
                    class: "node-history-selected-node",
                    "data-testid": "node-history-selected-node",
                    "Node: {node_id}"
                }
                if entries.is_empty() {
                    div {
                        class: "node-history-empty",
                        "data-testid": "node-history-empty",
                        "No command history entries for this node"
                    }
                } else {
                    for entry in entries {
                        article {
                            key: "node-history-{entry.global_index}",
                            class: "node-history-timeline-entry",
                            "data-testid": "node-history-timeline-entry-{entry.global_index}",
                            "data-history-index": "{entry.global_index}",
                            header {
                                class: "node-history-entry-header",
                                span { class: "node-history-entry-description", "{entry.description}" }
                                span {
                                    class: "node-history-entry-link",
                                    "data-testid": "node-history-global-link-{entry.global_index}",
                                    "Global history #{entry.global_index.saturating_add(HISTORY_DISPLAY_INDEX_OFFSET)}"
                                }
                            }
                            div {
                                class: "node-history-diff-summary",
                                "data-testid": "node-history-diff-summary-{entry.global_index}",
                                for diff in entry.diff_summaries {
                                    div {
                                        key: "{entry.global_index}-{diff.path}",
                                        class: "node-history-diff-row",
                                        "data-testid": "node-history-diff-row-{entry.global_index}-{diff.path}",
                                        "data-diff-section": "{diff.section:?}",
                                        "data-diff-kind": "{diff.kind:?}",
                                        strong { "{diff.path}" }
                                        span { " — {diff.detail}" }
                                    }
                                }
                            }
                        }
                    }
                }
            } else {
                div {
                    class: "node-history-empty",
                    "data-testid": "node-history-no-selection",
                    "Select a node to inspect its command history"
                }
            }
        }
    }
}

#[component]
fn Body(
    timeline: Entries,
    history_state: seaglass_viewmodel::commands::history::HistoryState,
    handlers: Handlers,
    comparison_mode: Signal<bool>,
    selected_entries: SelectionSignal,
    mut command_history_radio: TimelineRadio,
    mut global_radio: PipelineRadio,
) -> Element {
    let selected_node_id = global_radio.read().selected_node_id.clone();
    let node_timeline = selected_node_id
        .as_deref()
        .and_then(|node_id| {
            match seaglass_viewmodel::display::history_display::node_timeline_entries(
                &timeline, node_id,
            ) {
                Ok(entries) => Some(entries),
                Err(error) => {
                    tracing::error!("Could not derive selected-node history: {error}");
                    None
                }
            }
        })
        .unwrap_or_default();

    rsx! {
        div {
            class: "panel-body",
            div {
                class: "history-controls",
                div { class: "history-stats",
                    span { "Total Commands: {timeline.len()}" }
                    span { "Can Undo: {history_state.can_undo}" }
                    span { "Can Redo: {history_state.can_redo}" }
                }
                div { class: "history-actions",
                    seaglass_ui::components::buttons::Button {
                        variant: seaglass_ui::components::buttons::ButtonVariant::Secondary,
                        scale: seaglass_ui::components::buttons::ButtonSize::Small,
                        testid: "history-undo-all",
                        onclick: move |_| handlers.undo_all.call(()),
                        is_disabled: !history_state.can_undo,
                        "Undo All"
                    }
                    seaglass_ui::components::buttons::Button {
                        variant: seaglass_ui::components::buttons::ButtonVariant::Secondary,
                        scale: seaglass_ui::components::buttons::ButtonSize::Small,
                        testid: "history-redo-all",
                        onclick: move |_| handlers.redo_all.call(()),
                        is_disabled: !history_state.can_redo,
                        "Redo All"
                    }
                }
            }
            NodeHistoryFocus {
                selected_node_id: selected_node_id.clone(),
                entries: node_timeline,
            }
            div {
                class: "history-timeline",
                if timeline.is_empty() {
                    div { class: "empty-timeline", "No commands in history" }
                } else {
                    for (index, entry) in timeline.iter().enumerate() {
                        EntryItem {
                            key: "cmd-{index}",
                            entry: entry.clone(),
                            index,
                            is_current: index == history_state.current_index,
                            is_selected: selected_entries().contains(&index),
                            is_comparison_mode: comparison_mode(),
                            onclick: {
                                let mut selected = selected_entries;
                                move |_| {
                                    if comparison_mode() {
                                        let mut entries = selected.write();
                                        if entries.contains(&index) {
                                            entries.remove(&index);
                                        } else {
                                            entries.insert(index);
                                        }
                                    } else {
                                        let history_index = match super::model::timeline_index(index) {
                                            Ok(history_index) => history_index,
                                            Err(error) => {
                                                tracing::error!("{error}");
                                                return;
                                            }
                                        };
                                        crate::services::history_navigation_service::jump_to_position(
                                            history_index,
                                            &mut command_history_radio,
                                            &mut global_radio,
                                        );
                                    }
                                }
                            },
                        }
                    }
                }
            }
        }
    }
}

/// Individual history entry component.
#[component]
fn EntryItem(
    entry: crate::commands::CommandEntry,
    index: usize,
    is_current: bool,
    is_selected: bool,
    is_comparison_mode: bool,
    onclick: EventHandler<MouseEvent>,
) -> Element {
    let class =
        seaglass_viewmodel::display::history_display::entry_css_class(is_current, is_selected);
    let action_icon =
        seaglass_viewmodel::display::history_display::action_type_icon(&entry.action_type);

    rsx! {
        div {
            class: "{class}",
            onclick: move |event| { onclick.call(event); },

            div {
                class: "entry-marker",
                if is_current {
                    span { class: "current-marker", "▶" }
                } else {
                    span { class: "index-marker", "{index.saturating_add(1)}" }
                }
            }

            div {
                class: "entry-content",

                div {
                    class: "entry-header",

                    span {
                        class: "entry-icon",
                        i { class: "{action_icon}" }
                    }

                    span {
                        class: "entry-description",
                        "{entry.description}"
                    }

                    if is_comparison_mode {
                        span {
                            class: "selection-indicator",
                            if is_selected { "✓" } else { "○" }
                        }
                    }
                }

                div {
                    class: "entry-metadata",

                    span {
                        class: "entry-time",
                        "{seaglass_viewmodel::display::format_helpers::format_timestamp(&entry.timestamp)}"
                    }

                    if let Some(node_id) = &entry.affected_node_id {
                        span {
                            class: "entry-node",
                            "Node: {node_id}"
                        }
                    }
                }
            }
        }
    }
}
