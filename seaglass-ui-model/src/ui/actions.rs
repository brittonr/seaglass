//! Functional core: UI action and interaction models
//!
//! This module contains pure domain models for UI interaction concepts
//! that can be shared between services and components without creating
//! architectural violations.

/// Represents a single action item that can be triggered from UI interactions
///
/// This is a domain model that represents the concept of a user action,
/// independent of how it's displayed (context menu, toolbar, etc.)
#[derive(Clone)]
pub struct ActionItem {
    /// Display label for the action
    pub label: String,
    /// The action to execute when triggered
    pub action: std::rc::Rc<dyn Fn()>,
}

impl PartialEq for ActionItem {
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

impl std::fmt::Debug for ActionItem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ActionItem")
            .field("label", &self.label)
            .field("action", &"<function>")
            .finish()
    }
}

impl ActionItem {
    /// Create a new action item
    pub fn new(label: String, action: std::rc::Rc<dyn Fn()>) -> Self {
        Self { label, action }
    }

    /// Execute the action
    pub fn execute(&self) {
        (self.action)();
    }
}

/// Menu item type alias for backward compatibility
/// Components can use this through the models layer
pub type MenuItem = ActionItem;
