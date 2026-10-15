//! Panel content factory implementation.

use dioxus::prelude::*;

pub(crate) const MENU_BAR_PANEL: &str = "menu_bar";
pub(crate) const NODES_PANEL: &str = "nodes_panel";
pub(crate) const MAIN_CONTENT_PANEL: &str = "main_content";
pub(crate) const TRANSFORMATIONS_PANEL: &str = "transformations_panel";
pub(crate) const FLOW_VIEW_PANEL: &str = "flow_view";
pub(crate) const VALIDATION_RULES_PANEL: &str = "validation_rules_panel";
pub(crate) const VALIDATION_RESULTS_PANEL: &str = "validation_results_panel";
pub(crate) const NICKEL_PREVIEW_PANEL: &str = "nickel_preview";
pub(crate) const CONFIG_PANEL: &str = "config_panel";

const AVAILABLE_PANEL_COUNT: usize = 9;

pub(crate) fn available_panel_ids() -> [&'static str; AVAILABLE_PANEL_COUNT] {
    [
        MENU_BAR_PANEL,
        NODES_PANEL,
        MAIN_CONTENT_PANEL,
        TRANSFORMATIONS_PANEL,
        FLOW_VIEW_PANEL,
        VALIDATION_RULES_PANEL,
        VALIDATION_RESULTS_PANEL,
        NICKEL_PREVIEW_PANEL,
        CONFIG_PANEL,
    ]
}

#[derive(Clone, Copy, Default, PartialEq)]
pub struct Catalog;

impl Catalog {
    pub fn new() -> Self {
        Self
    }
}

impl seaglass_ui::traits::PanelContentFactory for Catalog {
    fn create_panel_content(&self, panel_id: &str) -> Option<Element> {
        match panel_id {
            MENU_BAR_PANEL => Some(
                rsx! { crate::components::layout::flexible_docking_layout::menu::MenuBarPanel {} },
            ),
            NODES_PANEL => Some(rsx! { crate::components::NodeList {} }),
            MAIN_CONTENT_PANEL => Some(rsx! { crate::components::Dtables {} }),
            TRANSFORMATIONS_PANEL => {
                Some(rsx! { crate::components::transformationlist::TransformationList {} })
            }
            FLOW_VIEW_PANEL => Some(rsx! { FlowViewWrapper {} }),
            VALIDATION_RULES_PANEL => Some(rsx! { crate::components::ValidationPanel {} }),
            VALIDATION_RESULTS_PANEL => Some(rsx! { crate::components::ValidationResultsPanel {} }),
            NICKEL_PREVIEW_PANEL => {
                Some(rsx! { crate::components::nickel_preview::NickelPreview {} })
            }
            CONFIG_PANEL => Some(rsx! { ConfigPanelWrapper {} }),
            _ => None,
        }
    }

    fn get_available_panels(&self) -> Vec<seaglass_ui::traits::PanelInfo> {
        vec![
            seaglass_ui::traits::PanelInfo::new(MENU_BAR_PANEL, "Menu Bar")
                .with_description("Application menu bar"),
            seaglass_ui::traits::PanelInfo::new(NODES_PANEL, "Nodes")
                .with_description("Pipeline node browser"),
            seaglass_ui::traits::PanelInfo::new(MAIN_CONTENT_PANEL, "Data Table")
                .with_description("Data table viewer"),
            seaglass_ui::traits::PanelInfo::new(TRANSFORMATIONS_PANEL, "Transformations")
                .with_description("Transformation catalogue"),
            seaglass_ui::traits::PanelInfo::new(FLOW_VIEW_PANEL, "Flow View")
                .with_description("Visual pipeline editor"),
            seaglass_ui::traits::PanelInfo::new(VALIDATION_RULES_PANEL, "Validation Rules")
                .with_description("Validation rules editor"),
            seaglass_ui::traits::PanelInfo::new(VALIDATION_RESULTS_PANEL, "Validation Results")
                .with_description("Validation results viewer"),
            seaglass_ui::traits::PanelInfo::new(NICKEL_PREVIEW_PANEL, "Nickel Source")
                .with_description("Live Nickel source preview of the current pipeline"),
            seaglass_ui::traits::PanelInfo::new(CONFIG_PANEL, "Configuration")
                .with_description("Application configuration (Nickel)"),
        ]
    }
}

#[component]
pub fn Provider(children: Element) -> Element {
    use_context_provider(Catalog::new);

    rsx! {
        {children}
    }
}

#[component]
fn FlowViewWrapper() -> Element {
    let (global_radio, command_history_radio) = crate::hooks::use_pipeline_radios();
    let visual_state = use_signal(crate::flow::state::VisualGraphState::default);

    let state = global_radio.read();
    let pipeline = state.pipeline.clone();
    let selected_node_id = state.selected_node_id.clone();
    drop(state);

    rsx! {
        crate::flow::components::FlowCanvas {
            pipeline,
            selected_node_id,
            visual_state,
            global_radio,
            command_history_radio,
        }
    }
}

#[component]
fn ConfigPanelWrapper() -> Element {
    let initial = crate::services::app_config_service::load_user_override();
    rsx! {
        crate::components::config_panel::ConfigPanel { initial_override: initial }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn available_panels_include_flow_view() {
        let catalog = super::Catalog::new();
        let panels = seaglass_ui::traits::PanelContentFactory::get_available_panels(&catalog);

        assert!(panels
            .iter()
            .any(|panel| panel.id == super::FLOW_VIEW_PANEL));
        assert!(panels.iter().all(|panel| !panel.title.is_empty()));
    }

    #[test]
    fn invalid_panel_id_is_rejected() {
        let catalog = super::Catalog::new();

        assert!(!seaglass_ui::traits::PanelContentFactory::is_panel_valid(
            &catalog,
            "missing_panel",
        ));
    }
}
