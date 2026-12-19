//! Keyboard shortcut facts and web-shell dispatch helpers.
//!
//! Shortcut resolution is pure over explicit key/modifier/target facts. Dioxus
//! events, document listeners, radios, signals, notifications, and command
//! execution remain in the web shell.

#![allow(dead_code)]

use dioxus::prelude::*;
use dioxus_radio::prelude::*;

pub use seaglass_viewmodel::commands::shortcut_logic::{
    default_shortcuts, resolve_shortcut, ShortcutAction, ShortcutInput,
};

const EDITABLE_SHORTCUT_TARGET_TAGS: &[&str] = &["INPUT", "TEXTAREA", "SELECT"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShortcutEventFacts<'a> {
    pub key: &'a str,
    pub ctrl: bool,
    pub meta: bool,
    pub shift: bool,
    pub alt: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShortcutTargetFacts<'a> {
    pub tag_name: Option<&'a str>,
    pub is_content_editable: bool,
}

impl ShortcutTargetFacts<'_> {
    pub const fn none() -> Self {
        Self {
            tag_name: None,
            is_content_editable: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocumentShortcutEffect {
    OpenCommandPalette,
    ToggleHistoryPanel,
    ToggleErrorPanel,
    CustomizeLayout,
    CommandHistoryUndo,
    CommandHistoryRedo,
    CommandHistoryMultipleUndo,
    CommandHistoryMultipleRedo,
    DeleteSelectedNode,
    SavePipeline,
    OpenPipeline,
    NoOp,
}

pub fn is_ignored_shortcut_target(target: ShortcutTargetFacts<'_>) -> bool {
    if target.is_content_editable {
        return true;
    }

    target.tag_name.is_some_and(|tag_name| {
        EDITABLE_SHORTCUT_TARGET_TAGS
            .iter()
            .any(|editable_tag| tag_name.eq_ignore_ascii_case(editable_tag))
    })
}

pub fn shortcut_input_from_event_facts(event: ShortcutEventFacts<'_>) -> ShortcutInput<'_> {
    ShortcutInput {
        key: event.key,
        ctrl: event.ctrl || event.meta,
        shift: event.shift,
        alt: event.alt,
    }
}

pub fn resolve_global_shortcut_from_facts(
    event: ShortcutEventFacts<'_>,
    target: ShortcutTargetFacts<'_>,
    shortcuts: &[seaglass_viewmodel::commands::shortcut_logic::ShortcutDef],
) -> Option<ShortcutAction> {
    if is_ignored_shortcut_target(target) {
        return None;
    }

    resolve_shortcut(shortcut_input_from_event_facts(event), shortcuts)
}

pub fn document_shortcut_effect(action: ShortcutAction) -> DocumentShortcutEffect {
    match action {
        ShortcutAction::OpenCommandPalette => DocumentShortcutEffect::OpenCommandPalette,
        ShortcutAction::ToggleHistoryPanel => DocumentShortcutEffect::ToggleHistoryPanel,
        ShortcutAction::ToggleErrorPanel => DocumentShortcutEffect::ToggleErrorPanel,
        ShortcutAction::CustomizeLayout => DocumentShortcutEffect::CustomizeLayout,
        ShortcutAction::Undo => DocumentShortcutEffect::CommandHistoryUndo,
        ShortcutAction::Redo => DocumentShortcutEffect::CommandHistoryRedo,
        ShortcutAction::MultipleUndo => DocumentShortcutEffect::CommandHistoryMultipleUndo,
        ShortcutAction::MultipleRedo => DocumentShortcutEffect::CommandHistoryMultipleRedo,
        ShortcutAction::DeleteSelected => DocumentShortcutEffect::DeleteSelectedNode,
        ShortcutAction::SavePipeline => DocumentShortcutEffect::SavePipeline,
        ShortcutAction::OpenPipeline => DocumentShortcutEffect::OpenPipeline,
        ShortcutAction::ToggleDarkMode => DocumentShortcutEffect::NoOp,
    }
}

pub struct Context<'a> {
    pub global_radio: &'a mut Radio<seaglass_types::pipeline::Pipeline, crate::models::DataChannel>,
    pub command_history_radio:
        &'a mut Radio<crate::commands::CommandHistory, crate::models::DataChannel>,
    pub theme_radio: &'a mut Radio<crate::theme::ThemeState, crate::theme::ThemeChannel>,
    pub toasts: &'a mut Signal<Vec<seaglass_ui_model::notifications::Notification>>,
    pub notification_service: &'a mut crate::services::notification_service::NotificationService,
    pub show_history_panel: &'a mut Signal<bool>,
    pub show_error_panel: &'a mut Signal<bool>,
    pub show_command_palette: &'a mut Signal<bool>,
    pub show_layout_customization: &'a mut Signal<bool>,
}

pub struct Controller {
    shortcuts: Vec<seaglass_viewmodel::commands::shortcut_logic::ShortcutDef>,
}

impl Default for Controller {
    fn default() -> Self {
        Self::new()
    }
}

pub struct GlobalShortcutArgs<'a> {
    pub evt: &'a KeyboardEvent,
    pub global_radio: &'a mut Radio<seaglass_types::pipeline::Pipeline, crate::models::DataChannel>,
    pub command_history_radio:
        &'a mut Radio<crate::commands::CommandHistory, crate::models::DataChannel>,
    pub theme_radio: &'a mut Radio<crate::theme::ThemeState, crate::theme::ThemeChannel>,
    pub toasts: Signal<Vec<seaglass_ui_model::notifications::Notification>>,
    pub notification_service: &'a mut crate::services::notification_service::NotificationService,
    pub show_history_panel: Signal<bool>,
    pub show_error_panel: Signal<bool>,
    pub show_command_palette: Signal<bool>,
    pub show_layout_customization: Signal<bool>,
}

impl Controller {
    pub fn new() -> Self {
        Self {
            shortcuts: default_shortcuts(),
        }
    }

    pub fn get_shortcut_descriptions(&self) -> Vec<&'static str> {
        self.shortcuts
            .iter()
            .map(|shortcut| shortcut.description)
            .collect()
    }

    pub fn handle_keyboard_event(&self, evt: &KeyboardEvent, context: &mut Context) {
        let key = evt.key().to_string();
        let is_ctrl = evt.modifiers().ctrl();
        let is_shift = evt.modifiers().shift();
        let is_alt = evt.modifiers().alt();

        if let Some(action) = resolve_shortcut(
            ShortcutInput {
                key: &key,
                ctrl: is_ctrl,
                shift: is_shift,
                alt: is_alt,
            },
            &self.shortcuts,
        ) {
            evt.prevent_default();
            evt.stop_propagation();
            super::action::execute(action, context);
        }
    }

    pub fn handle_global_shortcuts(args: GlobalShortcutArgs<'_>) {
        let GlobalShortcutArgs {
            evt,
            global_radio,
            command_history_radio,
            theme_radio,
            mut toasts,
            notification_service,
            mut show_history_panel,
            mut show_error_panel,
            mut show_command_palette,
            mut show_layout_customization,
        } = args;

        let controller = Self::new();
        let mut context = Context {
            global_radio,
            command_history_radio,
            theme_radio,
            toasts: &mut toasts,
            notification_service,
            show_history_panel: &mut show_history_panel,
            show_error_panel: &mut show_error_panel,
            show_command_palette: &mut show_command_palette,
            show_layout_customization: &mut show_layout_customization,
        };

        controller.handle_keyboard_event(evt, &mut context);
    }
}

#[cfg(test)]
mod tests {
    const UNDO_KEY: &str = "z";
    const REDO_KEY: &str = "z";
    const UNKNOWN_KEY: &str = "UnmappedKey";
    const INPUT_TAG: &str = "input";
    const TEXTAREA_TAG: &str = "textarea";
    const SELECT_TAG: &str = "select";
    const DIV_TAG: &str = "div";

    fn shortcut_event(
        key: &'static str,
        ctrl: bool,
        meta: bool,
        shift: bool,
        alt: bool,
    ) -> super::ShortcutEventFacts<'static> {
        super::ShortcutEventFacts {
            key,
            ctrl,
            meta,
            shift,
            alt,
        }
    }

    fn target(tag_name: &'static str) -> super::ShortcutTargetFacts<'static> {
        super::ShortcutTargetFacts {
            tag_name: Some(tag_name),
            is_content_editable: false,
        }
    }

    fn contenteditable_target() -> super::ShortcutTargetFacts<'static> {
        super::ShortcutTargetFacts {
            tag_name: Some(DIV_TAG),
            is_content_editable: true,
        }
    }

    #[test]
    fn controller_exposes_default_shortcut_descriptions() {
        let controller = super::Controller::new();
        let descriptions = controller.get_shortcut_descriptions();

        assert_ne!(descriptions.len(), 0);
        assert!(descriptions
            .iter()
            .all(|description| !description.is_empty()));
    }

    #[test]
    fn document_ctrl_z_resolves_to_undo() {
        let shortcuts = super::default_shortcuts();
        let actual = super::resolve_global_shortcut_from_facts(
            shortcut_event(UNDO_KEY, true, false, false, false),
            super::ShortcutTargetFacts::none(),
            &shortcuts,
        );

        assert_eq!(actual, Some(super::ShortcutAction::Undo));
    }

    #[test]
    fn document_meta_z_resolves_to_undo_for_macos_shell_facts() {
        let shortcuts = super::default_shortcuts();
        let actual = super::resolve_global_shortcut_from_facts(
            shortcut_event(UNDO_KEY, false, true, false, false),
            super::ShortcutTargetFacts::none(),
            &shortcuts,
        );

        assert_eq!(actual, Some(super::ShortcutAction::Undo));
    }

    #[test]
    fn document_ctrl_shift_z_resolves_to_redo() {
        let shortcuts = super::default_shortcuts();
        let actual = super::resolve_global_shortcut_from_facts(
            shortcut_event(REDO_KEY, true, false, true, false),
            super::ShortcutTargetFacts::none(),
            &shortcuts,
        );

        assert_eq!(actual, Some(super::ShortcutAction::Redo));
    }

    #[test]
    fn document_effect_routes_undo_and_redo_to_command_history() {
        assert_eq!(
            super::document_shortcut_effect(super::ShortcutAction::Undo),
            super::DocumentShortcutEffect::CommandHistoryUndo
        );
        assert_eq!(
            super::document_shortcut_effect(super::ShortcutAction::Redo),
            super::DocumentShortcutEffect::CommandHistoryRedo
        );
    }

    #[test]
    fn document_effect_keeps_dark_mode_as_noop_without_theme_shell() {
        assert_eq!(
            super::document_shortcut_effect(super::ShortcutAction::ToggleDarkMode),
            super::DocumentShortcutEffect::NoOp
        );
    }

    #[test]
    fn unknown_shortcut_does_not_resolve() {
        let shortcuts = super::default_shortcuts();
        let actual = super::resolve_shortcut(
            super::ShortcutInput {
                key: UNKNOWN_KEY,
                ctrl: false,
                shift: false,
                alt: false,
            },
            &shortcuts,
        );

        assert!(actual.is_none());
    }

    #[test]
    fn unmatched_document_shortcut_facts_return_no_action() {
        let shortcuts = super::default_shortcuts();
        let actual = super::resolve_global_shortcut_from_facts(
            shortcut_event(UNKNOWN_KEY, true, false, false, false),
            super::ShortcutTargetFacts::none(),
            &shortcuts,
        );

        assert!(actual.is_none());
    }

    #[test]
    fn editable_shortcut_targets_are_ignored() {
        assert!(super::is_ignored_shortcut_target(target(INPUT_TAG)));
        assert!(super::is_ignored_shortcut_target(target(TEXTAREA_TAG)));
        assert!(super::is_ignored_shortcut_target(target(SELECT_TAG)));
        assert!(super::is_ignored_shortcut_target(contenteditable_target()));
    }

    #[test]
    fn non_editable_shortcut_target_allows_resolution() {
        let shortcuts = super::default_shortcuts();
        let actual = super::resolve_global_shortcut_from_facts(
            shortcut_event(UNDO_KEY, true, false, false, false),
            target(DIV_TAG),
            &shortcuts,
        );

        assert_eq!(actual, Some(super::ShortcutAction::Undo));
    }

    #[test]
    fn ignored_document_shortcut_target_returns_no_action() {
        let shortcuts = super::default_shortcuts();
        let actual = super::resolve_global_shortcut_from_facts(
            shortcut_event(UNDO_KEY, true, false, false, false),
            target(INPUT_TAG),
            &shortcuts,
        );

        assert!(actual.is_none());
    }
}
