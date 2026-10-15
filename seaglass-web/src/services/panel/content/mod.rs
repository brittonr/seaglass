//! Panel content factory shell.

mod factory;

pub use factory::Catalog;
pub(crate) use factory::{
    available_panel_ids, CONFIG_PANEL, FLOW_VIEW_PANEL, MAIN_CONTENT_PANEL, MENU_BAR_PANEL,
    NICKEL_PREVIEW_PANEL, NODES_PANEL, TRANSFORMATIONS_PANEL, VALIDATION_RESULTS_PANEL,
    VALIDATION_RULES_PANEL,
};
