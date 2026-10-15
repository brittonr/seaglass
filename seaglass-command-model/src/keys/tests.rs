use super::*;

macro_rules! shortcut_input {
    ($key:expr, ctrl: $ctrl:expr, shift: $shift:expr, alt: $alt:expr $(,)?) => {
        ShortcutInput {
            key: $key,
            ctrl: $ctrl,
            shift: $shift,
            alt: $alt,
        }
    };
}

fn resolve_shortcut(input: ShortcutInput<'_>, shortcuts: &[ShortcutDef]) -> Option<ShortcutAction> {
    super::resolve_shortcut(input, shortcuts)
}

#[test]
fn default_shortcuts_not_empty() {
    let shortcuts = default_shortcuts();
    assert!(!shortcuts.is_empty());
}

#[test]
fn resolve_ctrl_z_is_undo() {
    let shortcuts = default_shortcuts();
    let action = resolve_shortcut(
        shortcut_input!("z", ctrl: true, shift: false, alt: false),
        &shortcuts,
    );
    assert_eq!(action, Some(ShortcutAction::Undo));
}

#[test]
fn resolve_ctrl_shift_z_is_redo() {
    let shortcuts = default_shortcuts();
    let action = resolve_shortcut(
        shortcut_input!("z", ctrl: true, shift: true, alt: false),
        &shortcuts,
    );
    assert_eq!(action, Some(ShortcutAction::Redo));
}

#[test]
fn resolve_ctrl_alt_z_is_multiple_undo() {
    let shortcuts = default_shortcuts();
    let action = resolve_shortcut(
        shortcut_input!("z", ctrl: true, shift: false, alt: true),
        &shortcuts,
    );
    assert_eq!(action, Some(ShortcutAction::MultipleUndo));
}

#[test]
fn resolve_ctrl_alt_shift_z_is_multiple_redo() {
    let shortcuts = default_shortcuts();
    let action = resolve_shortcut(
        shortcut_input!("z", ctrl: true, shift: true, alt: true),
        &shortcuts,
    );
    assert_eq!(action, Some(ShortcutAction::MultipleRedo));
}

#[test]
fn resolve_ctrl_slash_opens_command_palette() {
    let shortcuts = default_shortcuts();
    let action = resolve_shortcut(
        shortcut_input!("/", ctrl: true, shift: false, alt: false),
        &shortcuts,
    );
    assert_eq!(action, Some(ShortcutAction::OpenCommandPalette));
}

#[test]
fn resolve_ctrl_question_opens_command_palette() {
    let shortcuts = default_shortcuts();
    let action = resolve_shortcut(
        shortcut_input!("?", ctrl: true, shift: false, alt: false),
        &shortcuts,
    );
    assert_eq!(action, Some(ShortcutAction::OpenCommandPalette));
}

#[test]
fn resolve_ctrl_shift_h_toggles_history() {
    let shortcuts = default_shortcuts();
    let action = resolve_shortcut(
        shortcut_input!("h", ctrl: true, shift: true, alt: false),
        &shortcuts,
    );
    assert_eq!(action, Some(ShortcutAction::ToggleHistoryPanel));
}

#[test]
fn resolve_ctrl_shift_d_toggles_dark_mode() {
    let shortcuts = default_shortcuts();
    let action = resolve_shortcut(
        shortcut_input!("d", ctrl: true, shift: true, alt: false),
        &shortcuts,
    );
    assert_eq!(action, Some(ShortcutAction::ToggleDarkMode));
}

#[test]
fn resolve_ctrl_shift_e_toggles_error_panel() {
    let shortcuts = default_shortcuts();
    let action = resolve_shortcut(
        shortcut_input!("e", ctrl: true, shift: true, alt: false),
        &shortcuts,
    );
    assert_eq!(action, Some(ShortcutAction::ToggleErrorPanel));
}

#[test]
fn resolve_ctrl_shift_l_customizes_layout() {
    let shortcuts = default_shortcuts();
    let action = resolve_shortcut(
        shortcut_input!("l", ctrl: true, shift: true, alt: false),
        &shortcuts,
    );
    assert_eq!(action, Some(ShortcutAction::CustomizeLayout));
}

#[test]
fn no_match_without_modifiers() {
    let shortcuts = default_shortcuts();
    let action = resolve_shortcut(
        shortcut_input!("z", ctrl: false, shift: false, alt: false),
        &shortcuts,
    );
    assert!(action.is_none());
}

#[test]
fn no_match_unknown_key() {
    let shortcuts = default_shortcuts();
    let action = resolve_shortcut(
        shortcut_input!("x", ctrl: true, shift: false, alt: false),
        &shortcuts,
    );
    assert!(action.is_none());
}

#[test]
fn resolve_delete_key_deletes_selected() {
    let shortcuts = default_shortcuts();
    let action = resolve_shortcut(
        shortcut_input!("delete", ctrl: false, shift: false, alt: false),
        &shortcuts,
    );
    assert_eq!(action, Some(ShortcutAction::DeleteSelected));
}

#[test]
fn resolve_backspace_deletes_selected() {
    let shortcuts = default_shortcuts();
    let action = resolve_shortcut(
        shortcut_input!("backspace", ctrl: false, shift: false, alt: false),
        &shortcuts,
    );
    assert_eq!(action, Some(ShortcutAction::DeleteSelected));
}

#[test]
fn resolve_ctrl_s_saves_pipeline() {
    let shortcuts = default_shortcuts();
    let action = resolve_shortcut(
        shortcut_input!("s", ctrl: true, shift: false, alt: false),
        &shortcuts,
    );
    assert_eq!(action, Some(ShortcutAction::SavePipeline));
}

#[test]
fn resolve_ctrl_o_opens_pipeline() {
    let shortcuts = default_shortcuts();
    let action = resolve_shortcut(
        shortcut_input!("o", ctrl: true, shift: false, alt: false),
        &shortcuts,
    );
    assert_eq!(action, Some(ShortcutAction::OpenPipeline));
}

#[test]
fn case_insensitive_matching() {
    let shortcuts = default_shortcuts();
    let action = resolve_shortcut(
        shortcut_input!("Z", ctrl: true, shift: false, alt: false),
        &shortcuts,
    );
    assert_eq!(action, Some(ShortcutAction::Undo));
}

#[test]
fn matches_shortcut_exact() {
    let def = ShortcutDef {
        action: ShortcutAction::Undo,
        keys: &["z"],
        ctrl: true,
        shift: false,
        alt: false,
        description: "test",
    };
    assert!(matches_shortcut(
        shortcut_input!("z", ctrl: true, shift: false, alt: false),
        &def,
    ));
}

#[test]
fn matches_shortcut_wrong_modifier() {
    let def = ShortcutDef {
        action: ShortcutAction::Undo,
        keys: &["z"],
        ctrl: true,
        shift: false,
        alt: false,
        description: "test",
    };
    assert!(!matches_shortcut(
        shortcut_input!("z", ctrl: true, shift: true, alt: false),
        &def,
    ));
}

#[test]
fn matches_shortcut_wrong_key() {
    let def = ShortcutDef {
        action: ShortcutAction::Undo,
        keys: &["z"],
        ctrl: true,
        shift: false,
        alt: false,
        description: "test",
    };
    assert!(!matches_shortcut(
        shortcut_input!("x", ctrl: true, shift: false, alt: false),
        &def,
    ));
}
