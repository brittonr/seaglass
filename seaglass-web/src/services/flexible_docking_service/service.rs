//! The small interaction port consumed by generic Seaglass docking widgets.

impl seaglass_ui::traits::DockingService for super::FlexibleDockingService {
    fn start_drag(&mut self, state: docking_layout::gesture::DragState) {
        super::FlexibleDockingService::start_drag(self, state);
    }

    fn set_active_panel(
        &mut self,
        selection: seaglass_ui::traits::PanelSelection,
    ) -> Result<(), seaglass_ui::traits::DockingError> {
        super::FlexibleDockingService::set_active_panel(
            self,
            selection.zone_id,
            selection.panel_id,
        )
        .map_err(operation_failed)
    }
}

fn operation_failed(error: super::FlexibleDockingError) -> seaglass_ui::traits::DockingError {
    seaglass_ui::traits::DockingError::OperationFailed(error.to_string())
}

#[cfg(test)]
mod tests {
    use dioxus::prelude::*;
    use seaglass_ui::traits::{DockingService, PanelSelection};

    #[test]
    fn docking_interaction_port_drags_and_activates_a_different_panel() {
        let mut dom = dioxus::prelude::VirtualDom::new(|| {
            let mut service = super::super::FlexibleDockingService::new()
                .expect("the default task layout should build");
            let (zone_id, previous_panel, next_panel) = {
                let adapter = service.adapter.read();
                adapter
                    .get_legacy_zones()
                    .into_iter()
                    .find_map(|zone_id| {
                        let content = adapter.get_zone_content(&zone_id)?;
                        let active_panel = content.active_panel.as_deref()?;
                        let next_panel = content
                            .panels
                            .iter()
                            .find(|panel| panel.as_str() != active_panel)?;
                        Some((zone_id, active_panel.to_string(), next_panel.clone()))
                    })
                    .expect("the default task layout should have selectable adjacent panels")
            };

            let drag = docking_layout::gesture::DragState::new(
                next_panel.clone(),
                10.0,
                20.0,
                0.0,
                0.0,
            )
            .with_original_zone(zone_id.clone());
            DockingService::start_drag(&mut service, drag);
            {
                let drag_state = service.drag_state.read();
                assert_eq!(drag_state.as_ref().unwrap().panel_id, next_panel);
                assert_eq!(drag_state.as_ref().unwrap().original_zone.as_deref(), Some(zone_id.as_str()));
            }

            let generation_before = *service.layout_generation.read();
            DockingService::set_active_panel(
                &mut service,
                PanelSelection {
                    zone_id: zone_id.clone(),
                    panel_id: next_panel.clone(),
                },
            )
            .expect("choosing an existing adjacent panel should succeed");
            let adapter = service.adapter.read();
            let content = adapter.get_zone_content(&zone_id).unwrap();
            assert_ne!(content.active_panel.as_deref(), Some(previous_panel.as_str()));
            assert_eq!(content.active_panel.as_deref(), Some(next_panel.as_str()));
            assert!(*service.layout_generation.read() > generation_before);
            rsx! { div {} }
        });
        dom.rebuild_in_place();
    }
}
