//! Imperative shell: document-level keyboard shortcut listener.
//!
//! Registers a `keydown` listener on `document` via web_sys so keyboard
//! shortcuts work regardless of which element has focus. This fixes two
//! problems:
//!
//! 1. **ABP E2E tests**: The browser automation protocol dispatches keyboard
//!    events at the document level. Dioxus's `onkeydown` on a wrapper div
//!    only catches events that bubble UP from focused children — document-level
//!    events never reach it.
//!
//! 2. **Focus edge cases**: If the user clicks on an element that doesn't
//!    bubble keydown through the wrapper div (e.g. an iframe, or body itself),
//!    shortcuts silently stop working. A document listener catches everything.
//!
//! The listener extracts explicit key/modifier/target facts, delegates shortcut
//! resolution and document-effect classification to pure keyboard helpers, then
//! applies shell-owned signal/radio mutations. Radio handles (Copy) are captured
//! for undo/redo.

#[cfg(target_arch = "wasm32")]
use dioxus::prelude::Signal;
#[cfg(target_arch = "wasm32")]
use dioxus_signals::WritableExt;

#[cfg(target_arch = "wasm32")]
use dioxus_radio::prelude::Radio;

#[cfg(target_arch = "wasm32")]
use crate::commands::CommandHistory;
#[cfg(target_arch = "wasm32")]
use crate::models::DataChannel;
#[cfg(target_arch = "wasm32")]
use crate::services::keyboard::manager::{
    default_shortcuts, document_shortcut_effect, resolve_global_shortcut_from_facts,
    DocumentShortcutEffect, ShortcutAction, ShortcutEventFacts, ShortcutTargetFacts,
};
#[cfg(target_arch = "wasm32")]
use seaglass_types::pipeline::Pipeline;

#[cfg(target_arch = "wasm32")]
const MAX_DOCUMENT_HISTORY_REPEATS: usize = 5;

/// All handles the document-level listener needs to drive shortcuts.
///
/// Every field is `Copy` — signals are lightweight generational indices,
/// radios are thin wrappers around signals. Safe to capture in a leaked
/// `web_sys::Closure` on the single WASM thread.
#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy)]
pub struct GlobalShortcutHandles {
    pub show_command_palette: Signal<bool>,
    pub show_history_panel: Signal<bool>,
    pub show_error_panel: Signal<bool>,
    pub show_layout_customization: Signal<bool>,
    pub global_radio: Radio<Pipeline, DataChannel>,
    pub command_history_radio: Radio<CommandHistory, DataChannel>,
}

/// Install a document-level `keydown` listener for global keyboard shortcuts.
///
/// Call once at app startup (e.g. from `use_hook` in the root component).
/// The closure is intentionally leaked (`forget()`) because it lives for the
/// entire page lifetime — same pattern as the global error handlers in main.rs.
///
/// Handles all shortcuts except theme toggle (needs LocalStorage + notification
/// service, kept in the Dioxus `onkeydown` handler).
#[cfg(target_arch = "wasm32")]
pub fn install_document_keyboard_listener(handles: GlobalShortcutHandles) {
    use wasm_bindgen::prelude::*;
    use wasm_bindgen::JsCast;

    let Some(window) = web_sys::window() else {
        tracing::error!("No window object — cannot install global keyboard listener");
        return;
    };
    let Some(document) = window.document() else {
        tracing::error!("No document object — cannot install global keyboard listener");
        return;
    };

    let shortcuts = default_shortcuts();

    let handler =
        Closure::<dyn Fn(web_sys::KeyboardEvent)>::new(move |event: web_sys::KeyboardEvent| {
            let mut target_tag_name = None;
            let mut target_is_content_editable = false;
            if let Some(target) = event.target() {
                if let Ok(element) = target.dyn_into::<web_sys::HtmlElement>() {
                    target_tag_name = Some(element.tag_name());
                    target_is_content_editable = element.is_content_editable();
                }
            }

            let target_facts = ShortcutTargetFacts {
                tag_name: target_tag_name.as_deref(),
                is_content_editable: target_is_content_editable,
            };
            let key = event.key();
            let event_facts = ShortcutEventFacts {
                key: &key,
                ctrl: event.ctrl_key(),
                meta: event.meta_key(),
                shift: event.shift_key(),
                alt: event.alt_key(),
            };

            if let Some(action) =
                resolve_global_shortcut_from_facts(event_facts, target_facts, &shortcuts)
            {
                event.prevent_default();
                event.stop_propagation();
                execute_shortcut(action, handles);
            }
        });

    if let Err(e) =
        document.add_event_listener_with_callback("keydown", handler.as_ref().unchecked_ref())
    {
        tracing::error!("Failed to add document keydown listener: {:?}", e);
        return;
    }
    handler.forget(); // intentional leak — page-lifetime handler

    tracing::debug!("Global document keyboard listener installed");
}

/// Execute a resolved shortcut action. Separated from the closure for clarity.
///
/// Handles all shortcuts except ToggleDarkMode (requires LocalStorage +
/// NotificationService which aren't Copy-capturable).
#[cfg(target_arch = "wasm32")]
fn execute_shortcut(action: ShortcutAction, mut handles: GlobalShortcutHandles) {
    match document_shortcut_effect(action) {
        DocumentShortcutEffect::OpenCommandPalette => {
            handles.show_command_palette.set(true);
        }
        DocumentShortcutEffect::ToggleHistoryPanel => {
            let current = (handles.show_history_panel)();
            handles.show_history_panel.set(!current);
        }
        DocumentShortcutEffect::ToggleErrorPanel => {
            let current = (handles.show_error_panel)();
            handles.show_error_panel.set(!current);
        }
        DocumentShortcutEffect::CustomizeLayout => {
            if crate::config::FEATURE_FLAGS.is_flexible_layout_enabled() {
                handles.show_layout_customization.set(true);
            }
        }
        DocumentShortcutEffect::CommandHistoryUndo => {
            let mut radio = handles.global_radio;
            let mut history = handles.command_history_radio;
            if let Err(e) = crate::commands::undo_command(&mut radio, &mut history) {
                tracing::debug!("Undo via document listener: {e}");
            }
        }
        DocumentShortcutEffect::CommandHistoryRedo => {
            let mut radio = handles.global_radio;
            let mut history = handles.command_history_radio;
            if let Err(e) = crate::commands::redo_command(&mut radio, &mut history) {
                tracing::debug!("Redo via document listener: {e}");
            }
        }
        DocumentShortcutEffect::CommandHistoryMultipleUndo => {
            let mut radio = handles.global_radio;
            let mut history = handles.command_history_radio;
            for _ in 0..MAX_DOCUMENT_HISTORY_REPEATS {
                if history.read().state().can_undo {
                    if let Err(e) = crate::commands::undo_command(&mut radio, &mut history) {
                        tracing::debug!("Multiple undo stopped: {e}");
                        break;
                    }
                } else {
                    break;
                }
            }
        }
        DocumentShortcutEffect::CommandHistoryMultipleRedo => {
            let mut radio = handles.global_radio;
            let mut history = handles.command_history_radio;
            for _ in 0..MAX_DOCUMENT_HISTORY_REPEATS {
                if history.read().state().can_redo {
                    if let Err(e) = crate::commands::redo_command(&mut radio, &mut history) {
                        tracing::debug!("Multiple redo stopped: {e}");
                        break;
                    }
                } else {
                    break;
                }
            }
        }
        // ToggleDarkMode needs LocalStorage + NotificationService —
        // handled by the Dioxus onkeydown handler only.
        DocumentShortcutEffect::NoOp => {}
        DocumentShortcutEffect::DeleteSelectedNode => {
            let mut radio = handles.global_radio;
            let mut history = handles.command_history_radio;
            let selected_node_id = radio.read().selected_node_id.clone();
            if let Some(node_id) = selected_node_id {
                let command = Box::new(crate::commands::DeleteNodeCommand::new_at(
                    &node_id,
                    crate::time::command_timestamp(),
                ));
                if let Err(e) = crate::commands::execute_command(command, &mut radio, &mut history)
                {
                    tracing::debug!("Delete selected via document listener: {e}");
                }
            }
        }
        DocumentShortcutEffect::SavePipeline => {
            use crate::services::pipeline_save_service::{save_pipeline, SaveFormat};
            let radio = handles.global_radio;
            let pipeline = radio.read();
            if let Err(e) = save_pipeline(&pipeline, SaveFormat::SeaglassBinary) {
                tracing::error!("Save pipeline via keyboard: {e}");
            }
        }
        DocumentShortcutEffect::OpenPipeline => {
            crate::services::wasm_file_reader::trigger_file_input("open-pipeline-input");
        }
    }
}
