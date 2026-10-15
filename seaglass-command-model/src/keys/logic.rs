//! Pure keyboard shortcut logic (functional core).
//!
//! Shortcuts are defined as data (`ShortcutDef`) with pure matching functions.
//! No Dioxus dependencies - only data structures and pure functions.

/// What action a shortcut triggers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutAction {
    Undo,
    Redo,
    MultipleUndo,
    MultipleRedo,
    ToggleHistoryPanel,
    ToggleDarkMode,
    ToggleErrorPanel,
    OpenCommandPalette,
    CustomizeLayout,
    DeleteSelected,
    SavePipeline,
    OpenPipeline,
}

/// A keyboard shortcut defined as data: key name + required modifiers.
#[derive(Debug, Clone)]
pub struct ShortcutDef {
    pub action: ShortcutAction,
    /// Key name(s) that trigger this shortcut (matched case-insensitively).
    pub keys: &'static [&'static str],
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub description: &'static str,
}

macro_rules! shortcut_def {
    ($action:expr, $keys:expr, $ctrl:expr, $shift:expr, $alt:expr, $description:expr $(,)?) => {
        ShortcutDef {
            action: $action,
            keys: $keys,
            ctrl: $ctrl,
            shift: $shift,
            alt: $alt,
            description: $description,
        }
    };
}

fn default_undo_redo_shortcuts() -> Vec<ShortcutDef> {
    vec![
        shortcut_def!(
            ShortcutAction::MultipleRedo,
            &["z"],
            true,
            true,
            true,
            "Ctrl+Alt+Shift+Z: Redo 5 actions",
        ),
        shortcut_def!(
            ShortcutAction::MultipleUndo,
            &["z"],
            true,
            false,
            true,
            "Ctrl+Alt+Z: Undo 5 actions",
        ),
        shortcut_def!(
            ShortcutAction::Redo,
            &["z"],
            true,
            true,
            false,
            "Ctrl+Shift+Z: Redo last undone action",
        ),
        shortcut_def!(
            ShortcutAction::Undo,
            &["z"],
            true,
            false,
            false,
            "Ctrl+Z: Undo last action",
        ),
    ]
}

fn default_panel_shortcuts() -> Vec<ShortcutDef> {
    vec![
        shortcut_def!(
            ShortcutAction::ToggleHistoryPanel,
            &["h"],
            true,
            true,
            false,
            "Ctrl+Shift+H: Toggle history timeline panel",
        ),
        shortcut_def!(
            ShortcutAction::ToggleDarkMode,
            &["d"],
            true,
            true,
            false,
            "Ctrl+Shift+D: Toggle dark mode",
        ),
        shortcut_def!(
            ShortcutAction::ToggleErrorPanel,
            &["e"],
            true,
            true,
            false,
            "Ctrl+Shift+E: Toggle error panel",
        ),
        shortcut_def!(
            ShortcutAction::OpenCommandPalette,
            &["/", "?"],
            true,
            false,
            false,
            "Ctrl+/: Open command palette",
        ),
        shortcut_def!(
            ShortcutAction::CustomizeLayout,
            &["l"],
            true,
            true,
            false,
            "Ctrl+Shift+L: Customize layout",
        ),
    ]
}

fn default_file_shortcuts() -> Vec<ShortcutDef> {
    vec![
        shortcut_def!(
            ShortcutAction::SavePipeline,
            &["s"],
            true,
            false,
            false,
            "Ctrl+S: Save pipeline",
        ),
        shortcut_def!(
            ShortcutAction::OpenPipeline,
            &["o"],
            true,
            false,
            false,
            "Ctrl+O: Open pipeline file",
        ),
    ]
}

fn default_selection_shortcuts() -> Vec<ShortcutDef> {
    vec![shortcut_def!(
        ShortcutAction::DeleteSelected,
        &["delete", "backspace"],
        false,
        false,
        false,
        "Delete/Backspace: Delete selected node",
    )]
}

/// All registered shortcuts, ordered most-specific first.
/// Pure function: returns static data.
pub fn default_shortcuts() -> Vec<ShortcutDef> {
    let mut shortcuts = Vec::with_capacity(12);
    shortcuts.extend(default_undo_redo_shortcuts());
    shortcuts.extend(default_panel_shortcuts());
    shortcuts.extend(default_file_shortcuts());
    shortcuts.extend(default_selection_shortcuts());
    shortcuts
}

/// Match a key event against a shortcut definition.
/// Pure function: no I/O, no side effects.
pub fn matches_shortcut(input: ShortcutInput<'_>, def: &ShortcutDef) -> bool {
    if input.ctrl != def.ctrl || input.shift != def.shift || input.alt != def.alt {
        return false;
    }
    let key_lower = input.key.to_lowercase();
    def.keys.iter().any(|k| *k == key_lower)
}

/// Key event data needed for shortcut resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShortcutInput<'a> {
    pub key: &'a str,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

/// Resolve a key event to a shortcut action.
/// Pure function: tries each shortcut in order, returns first match.
pub fn resolve_shortcut(
    input: ShortcutInput<'_>,
    shortcuts: &[ShortcutDef],
) -> Option<ShortcutAction> {
    shortcuts
        .iter()
        .find(|def| matches_shortcut(input, def))
        .map(|def| def.action)
}

#[cfg(test)]
mod tests;
