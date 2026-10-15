//! Imperative shell: command palette component for keyboard-driven command execution.

use dioxus::prelude::*;

type Availability = seaglass_viewmodel::command_registry::PaletteCommandAvailability;
type CommandContext = seaglass_viewmodel::command_registry::PaletteCommandContext;
type Entry = seaglass_viewmodel::command_registry::PaletteCommand;
type Entries = Vec<Entry>;
type HistoryRadio =
    dioxus_radio::prelude::Radio<crate::commands::CommandHistory, crate::models::DataChannel>;
type PipelineRadio =
    dioxus_radio::prelude::Radio<seaglass_types::pipeline::Pipeline, crate::models::DataChannel>;

struct KeyboardArgs {
    visible: Signal<bool>,
    filtered: Memo<Entries>,
    selected_index: Signal<usize>,
    show_recent: Signal<bool>,
    global_radio: PipelineRadio,
    command_history_radio: HistoryRadio,
    show_layout_customization: Option<Signal<bool>>,
}

/// Component for quick access to all commands.
#[component]
pub fn View(
    visible: Signal<bool>,
    global_radio: PipelineRadio,
    command_history_radio: HistoryRadio,
    show_layout_customization: Option<Signal<bool>>,
) -> Element {
    let (_keyboard_service, mut search_query) = (
        crate::services::keyboard_service::use_keyboard_service(),
        use_signal(String::new),
    );
    let (mut selected_index, mut show_recent) = (use_signal(|| 0), use_signal(|| true));

    let recent_entries = use_memo(move || {
        let recent_command_count = match super::model::recent_limit() {
            Ok(recent_command_count) => recent_command_count,
            Err(error) => {
                tracing::error!("{error}");
                return Vec::new();
            }
        };
        seaglass_viewmodel::command_registry::timeline_to_palette_commands(
            &command_history_radio.read().get_timeline(),
            recent_command_count,
        )
    });
    let all_entries = use_memo(move || seaglass_viewmodel::command_registry::default_commands());
    let filtered = use_memo(move || {
        let query = search_query().to_lowercase();
        if query.is_empty() && show_recent() {
            let recent = recent_entries();
            if recent.is_empty() {
                return all_entries();
            }
            return recent;
        }
        seaglass_viewmodel::command_registry::filter_and_sort_commands(all_entries(), &query)
    });
    use_effect(move || {
        selected_index.set(0);
    });

    let handle_keyboard = keyboard_handler(KeyboardArgs {
        visible,
        filtered,
        selected_index,
        show_recent,
        global_radio,
        command_history_radio,
        show_layout_customization,
    });

    if !visible() {
        return rsx! {};
    }

    rsx! {
        div {
            class: "command-palette-backdrop",
            onclick: move |_| { visible.set(false); },
            div {
                class: "command-palette",
                "data-testid": "command-palette",
                onclick: move |event| { event.stop_propagation(); },
                onkeydown: handle_keyboard,

                div {
                    class: "command-palette-header",
                    input {
                        class: "command-palette-input",
                        "data-testid": "command-palette-input",
                        r#type: "text",
                        placeholder: "Type a command or search... (Press Ctrl+/ to open)",
                        value: search_query(),
                        autofocus: true,
                        oninput: move |event| {
                            search_query.set(event.value());
                            show_recent.set(false);
                        },
                    }
                }
                Results {
                    filtered: filtered(),
                    selected_index,
                    visible,
                    global_radio,
                    command_history_radio,
                    show_layout_customization,
                }
                div {
                    class: "command-palette-footer",
                    span { "\u{2191}\u{2193} Navigate" }
                    span { "\u{23ce} Select" }
                    span { "\u{21e5} Recent" }
                    span { "Esc Close" }
                }
            }
        }
    }
}

fn command_context(
    global_radio: &PipelineRadio,
    command_history_radio: &HistoryRadio,
    show_layout_customization: Option<Signal<bool>>,
) -> CommandContext {
    let history_state = command_history_radio.read().state();
    let pipeline = global_radio.read();
    CommandContext {
        can_undo: history_state.can_undo,
        can_redo: history_state.can_redo,
        has_selected_node: pipeline.selected_node_id.is_some(),
        flexible_layout_enabled: crate::config::FEATURE_FLAGS.is_flexible_layout_enabled(),
        layout_customization_available: show_layout_customization.is_some(),
    }
}

fn command_availability(command_id: &str, context: CommandContext) -> Availability {
    seaglass_viewmodel::command_registry::palette_command_availability(command_id, context)
}

fn keyboard_handler(args: KeyboardArgs) -> impl FnMut(Event<KeyboardData>) {
    let KeyboardArgs {
        mut visible,
        filtered,
        mut selected_index,
        mut show_recent,
        global_radio,
        command_history_radio,
        show_layout_customization,
    } = args;
    move |event: Event<KeyboardData>| {
        let cap = filtered().len();
        let index = selected_index();
        debug_assert!(index <= cap);
        debug_assert!(!visible() || cap > 0 || index == 0);

        match event.key() {
            Key::Escape => {
                event.prevent_default();
                visible.set(false);
            }
            Key::ArrowDown => {
                event.prevent_default();
                selected_index.set(
                    selected_index()
                        .saturating_add(1)
                        .min(filtered().len().saturating_sub(1)),
                );
            }
            Key::ArrowUp => {
                event.prevent_default();
                if selected_index() > 0 {
                    selected_index.set(selected_index().saturating_sub(1));
                }
            }
            Key::Enter => {
                event.prevent_default();
                if let Some(entry) = filtered().get(selected_index()) {
                    let context = command_context(
                        &global_radio,
                        &command_history_radio,
                        show_layout_customization,
                    );
                    let availability = command_availability(&entry.id, context);
                    if availability.is_enabled() {
                        crate::services::command::palette::execute_action(
                            &entry.id,
                            global_radio,
                            command_history_radio,
                            show_layout_customization,
                        );
                        visible.set(false);
                    }
                }
            }
            Key::Tab => {
                event.prevent_default();
                show_recent.set(!show_recent());
            }
            _ => {}
        }
    }
}

/// Palette results list grouped by category.
#[component]
fn Results(
    filtered: Entries,
    mut selected_index: Signal<usize>,
    mut visible: Signal<bool>,
    global_radio: PipelineRadio,
    command_history_radio: HistoryRadio,
    show_layout_customization: Option<Signal<bool>>,
) -> Element {
    rsx! {
        div {
            class: "command-palette-results",
            if filtered.is_empty() {
                div { class: "command-palette-empty", "No commands found" }
            } else {
                {
                    let categories = seaglass_viewmodel::command_registry::group_commands_by_category(filtered);
                    rsx! {
                        for (category, entries) in categories {
                            div {
                                key: "{category:?}",
                                class: "command-palette-category",
                                div { class: "command-palette-category-header", {category.as_str()} }
                                for (entry_index, entry) in entries {
                                    {
                                        let entry_id = entry.id.clone();
                                        let context = command_context(
                                            &global_radio,
                                            &command_history_radio,
                                            show_layout_customization,
                                        );
                                        let availability = command_availability(&entry_id, context);
                                        rsx! {
                                            Item {
                                                key: "{entry_id}",
                                                entry,
                                                availability,
                                                is_selected: match super::model::is_selected(selected_index(), entry_index) {
                                                    Ok(is_selected) => is_selected,
                                                    Err(error) => {
                                                        tracing::error!("{error}");
                                                        false
                                                    }
                                                },
                                                on_click: move |_| {
                                                    if availability.is_enabled() {
                                                        crate::services::command::palette::execute_action(
                                                            &entry_id,
                                                            global_radio,
                                                            command_history_radio,
                                                            show_layout_customization,
                                                        );
                                                        visible.set(false);
                                                    }
                                                },
                                                on_hover: move |_| {
                                                    if let Ok(index) = usize::try_from(entry_index) {
                                                        selected_index.set(index);
                                                    }
                                                },
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn Item(
    entry: Entry,
    availability: Availability,
    is_selected: bool,
    on_click: EventHandler<()>,
    on_hover: EventHandler<()>,
) -> Element {
    let is_enabled = availability.is_enabled();
    let availability_label = if is_enabled { "enabled" } else { "disabled" };
    rsx! {
        div {
            class: super::model::item_class(is_selected, is_enabled),
            "data-testid": "command-palette-item-{entry.id}",
            "aria-disabled": "{!is_enabled}",
            "data-availability": "{availability_label}",
            onclick: move |_| {
                if is_enabled {
                    on_click.call(());
                }
            },
            onmouseenter: move |_| { on_hover.call(()); },

            div {
                class: "command-palette-item-content",
                div {
                    class: "command-palette-item-name",
                    {entry.name.clone()}
                }

                div {
                    class: "command-palette-item-description",
                    {entry.description.clone()}
                }

                if let Some(reason) = availability.disabled_reason() {
                    div {
                        class: "command-palette-item-disabled-reason",
                        "data-testid": "command-palette-item-{entry.id}-disabled-reason",
                        {reason}
                    }
                }
            }

            if let Some(shortcut) = &entry.shortcut {
                div {
                    class: "command-palette-item-shortcut",
                    {shortcut.clone()}
                }
            }
        }
    }
}
