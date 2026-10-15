//! Context menu component backed by Meteorite widgets.
//!
//! Provides a right-click context menu that can wrap any content.

use dioxus::prelude::*;

/// A menu item for the context menu
#[derive(Clone)]
pub struct ContextMenuItem {
    /// Display label for the menu item
    pub label: String,
    /// The action to execute when clicked
    pub action: std::rc::Rc<dyn Fn()>,
}

impl ContextMenuItem {
    /// Create a new menu item
    pub fn new(label: impl Into<String>, action: impl Fn() + 'static) -> Self {
        Self {
            label: label.into(),
            action: std::rc::Rc::new(action),
        }
    }

    /// Execute the menu item's action
    pub fn execute(&self) {
        (self.action)();
    }
}

impl PartialEq for ContextMenuItem {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "the standard PartialEq trait method cannot be declared const"
        )
    )]
    fn eq(&self, other: &Self) -> bool {
        self.label == other.label
    }
}

impl std::fmt::Debug for ContextMenuItem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ContextMenuItem")
            .field("label", &self.label)
            .field("action", &"<function>")
            .finish()
    }
}

/// Properties for the ContextMenu component
#[derive(Props, PartialEq, Clone)]
pub struct ContextMenuProps {
    /// The children that should display this menu when right-clicked
    pub children: Element,

    /// The items to show in the context menu
    pub items: Vec<ContextMenuItem>,

    /// Test ID for E2E test selectors
    #[props(default)]
    pub testid: Option<&'static str>,
}

/// Context menu component
#[component]
pub fn ContextMenu(props: ContextMenuProps) -> Element {
    let items = props
        .items
        .into_iter()
        .map(context_menu_item_to_meteorite)
        .collect();

    rsx! {
        met_widgets::context_menu::ContextMenu {
            items,
            menu_class: "context-menu".to_string(),
            item_class: "menu-item".to_string(),
            testid: props.testid,
            {props.children}
        }
    }
}

fn context_menu_item_to_meteorite(
    item: ContextMenuItem,
) -> met_widgets::context_menu::ContextMenuItem {
    let action = item.action;
    met_widgets::context_menu::ContextMenuItem::new(item.label, move || (action)())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LABEL: &str = "Copy";

    #[test]
    fn context_menu_item_mapping_preserves_label() {
        let item = ContextMenuItem::new(LABEL, || {});
        let mapped = context_menu_item_to_meteorite(item);

        assert_eq!(mapped.label, LABEL);
    }

    #[test]
    #[allow(
        deprecated,
        reason = "the adapter test exercises Meteorite's legacy compatibility execution path"
    )]
    fn context_menu_item_mapping_preserves_action() {
        let called = std::rc::Rc::new(std::cell::Cell::new(false));
        let called_for_action = called.clone();
        let item = ContextMenuItem::new(LABEL, move || called_for_action.set(true));
        let mapped = context_menu_item_to_meteorite(item);

        mapped.execute();

        assert!(called.get());
    }
}
