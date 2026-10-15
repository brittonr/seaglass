//! Legacy terminal-theme compatibility exports.
//!
//! Reusable control behavior delegates to the pinned Rats/Meteorite components.
//! Seaglass keeps compatibility properties, class hooks, and product-neutral translation here.

pub mod accordion;
pub mod checkbox;
pub mod dialog;
pub mod dropdown_menu;
pub mod popover;
pub mod radio;
// NOTE: select.rs is an older implementation - use terminal_select instead
// pub mod select;
pub mod slider;
pub mod switch_component;
pub mod tabs;
pub mod terminal_button;
pub mod terminal_input;
pub mod terminal_select;
pub mod terminal_textarea;
pub mod theme_switcher;
pub mod tooltip;

// Re-export components
pub use accordion::TerminalAccordion;
pub use checkbox::TerminalCheckbox;
pub use dialog::{DialogSize, TerminalDialog};
pub use radio::TerminalRadioGroup;
pub use switch_component::TerminalSwitch;
pub use tabs::{TabItem, TerminalTabs};
pub use terminal_button::{ButtonSize, ButtonVariant, TerminalButton};
pub use terminal_input::{InputSize, TerminalInput};
pub use terminal_select::TerminalSelect;
pub use terminal_textarea::TerminalTextarea;
pub use theme_switcher::{Theme, ThemeSwitcherPrimitive};
