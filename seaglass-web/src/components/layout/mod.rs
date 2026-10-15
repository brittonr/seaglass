// src/components/layout/mod.rs

// Modular flexible docking layout system
pub mod flexible_docking_layout;
mod flexible_docking_layout_main;

// Other layout components
mod draggable_panel;
mod floating_panel;

// Layout customization UI components (Tiger Style: small focused modules)
mod create_zone_section;
mod layout_customization_ui;
mod layout_history;
mod layout_presets;
mod layout_presets_section;
mod preset_dialog;
mod tree_section;
mod tree_visualization;
mod zone_actions;

// Re-exports
pub use flexible_docking_layout_main::FlexibleDockingLayout;
pub use layout_customization_ui::LayoutCustomizationPanel;
