//! Keyboard shortcuts overlay component backed by Meteorite overlays.
//!
//! Displays a modal overlay showing keyboard shortcuts. Can be customized with
//! application-specific shortcuts.

use dioxus::prelude::*;
pub use met_overlay::shortcuts::{Shortcut, ShortcutSection};

/// Props for the ShortcutsOverlay component
#[derive(Props, Clone, PartialEq)]
pub struct ShortcutsOverlayProps {
    /// Whether the overlay is visible
    pub visible: Signal<bool>,

    /// Position (kept for compatibility, not currently used)
    #[props(default)]
    pub position: Signal<(i32, i32)>,

    /// Callback when the overlay is closed
    #[props(default)]
    pub on_close: Option<EventHandler<()>>,

    /// Custom sections of shortcuts to display.
    /// If not provided, displays default keyboard shortcuts.
    #[props(default)]
    pub sections: Option<Vec<ShortcutSection>>,

    /// Title for the overlay
    #[props(default = "Keyboard Shortcuts".to_string())]
    pub title: String,
}

/// Keyboard shortcuts overlay component
#[component]
pub fn ShortcutsOverlay(props: ShortcutsOverlayProps) -> Element {
    if !(props.visible)() {
        return rsx! { div { style: "display: none;" } };
    }

    let on_close = optional_close_handler(props.on_close);

    rsx! {
        met_overlay::shortcuts::ShortcutsOverlay {
            visible: props.visible,
            on_close,
            sections: props.sections,
            title: props.title,
            testid: Some("shortcuts-overlay"),
            close_hint: "Click outside or press Escape to close".to_string(),
            classes: shortcuts_legacy_classes(),
        }
    }
}

/// Default keyboard shortcuts for data table applications
pub fn default_shortcuts() -> Vec<ShortcutSection> {
    met_overlay::shortcuts::default_sections()
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "fallback event-handler construction uses a runtime callback allocation"
    )
)]
fn optional_close_handler(on_close: Option<EventHandler<()>>) -> EventHandler<()> {
    match on_close {
        Some(handler) => handler,
        None => EventHandler::new(|_| {}),
    }
}

fn shortcuts_legacy_classes() -> met_overlay::shortcuts::ShortcutsOverlayClasses {
    met_overlay::shortcuts::ShortcutsOverlayClasses {
        backdrop: "shortcuts-tooltip-backdrop".to_string(),
        panel: "shortcuts-tooltip".to_string(),
        header: "tooltip-header".to_string(),
        hint: "tooltip-hint".to_string(),
        close: "btn btn-icon btn-sm".to_string(),
        body: "tooltip-sections".to_string(),
        section: "tooltip-section".to_string(),
        row: "shortcut-item".to_string(),
        key: "shortcut-key".to_string(),
        description: "shortcut-desc".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEFAULT_SECTION_COUNT: usize = 8;

    #[test]
    fn default_shortcuts_preserve_data_table_sections() {
        let sections = default_shortcuts();

        assert_eq!(sections.len(), DEFAULT_SECTION_COUNT);
        assert_eq!(sections[0].title, "Navigation");
        assert_eq!(sections[0].shortcuts[0].key, "Arrow Keys");
    }

    #[test]
    fn shortcuts_legacy_classes_preserve_css_hooks() {
        let classes = shortcuts_legacy_classes();

        assert_eq!(classes.backdrop, "shortcuts-tooltip-backdrop");
        assert_eq!(classes.panel, "shortcuts-tooltip");
        assert_eq!(classes.header, "tooltip-header");
        assert_eq!(classes.hint, "tooltip-hint");
        assert_eq!(classes.close, "btn btn-icon btn-sm");
        assert_eq!(classes.body, "tooltip-sections");
        assert_eq!(classes.section, "tooltip-section");
        assert_eq!(classes.row, "shortcut-item");
        assert_eq!(classes.key, "shortcut-key");
        assert_eq!(classes.description, "shortcut-desc");
    }
}
