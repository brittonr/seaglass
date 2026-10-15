//! Framework-agnostic keybinding resolution.
//!
//! Functional core: resolves key events to actions using the keybinding
//! configuration from seaglass-core. Framework-specific event capture
//! (DOM KeyboardEvent, crossterm Event) stays in the frontend.

use seaglass_ui_model::keybindings::{KeyBindings, KeyEvent, KeyboardAction};

/// Resolve a key event to a table navigation action.
pub fn resolve_table_action(bindings: &KeyBindings, event: &KeyEvent) -> KeyboardAction {
    bindings.get_table_action(event)
}

/// Resolve a key event to a header navigation action.
pub fn resolve_header_action(bindings: &KeyBindings, event: &KeyEvent) -> KeyboardAction {
    bindings.get_header_action(event)
}

/// Resolve a key event to a search navigation action.
pub fn resolve_search_action(bindings: &KeyBindings, event: &KeyEvent) -> KeyboardAction {
    bindings.get_search_action(event)
}
