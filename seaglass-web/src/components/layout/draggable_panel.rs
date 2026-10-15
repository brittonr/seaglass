use dioxus::prelude::*;
use docking_layout::{DragState, PanelConfig};

#[component]
pub fn DraggablePanel(
    panel_id: String,
    config: PanelConfig,
    is_active: bool,
    on_drag_start: EventHandler<DragState>,
    on_drag_end: EventHandler<()>,
    on_activate: EventHandler<()>,
    children: Element,
) -> Element {
    let mut is_dragging = use_signal(|| false);
    let mut drag_start = use_signal(|| (0.0, 0.0));

    rsx! {
        div {
            class: if is_active { "draggable-panel panel-active" } else { "draggable-panel" },
            "data-testid": "draggable-panel",
            "data-panel-id": panel_id.clone(),

            div {
                class: "panel-header",
                onmousedown: move |e| {
                    if config.can_float {
                        is_dragging.set(true);
                        let (p, el) = (e.data().page_coordinates(), e.data().element_coordinates());
                        drag_start.set((p.x, p.y));
                        on_drag_start.call(DragState {
                            panel_id: panel_id.clone(),
                            start_x: p.x as f32, start_y: p.y as f32,
                            offset_x: (p.x - el.x) as f32, offset_y: (p.y - el.y) as f32,
                            original_zone: None,
                        });
                    }
                },
                onmouseup: move |_| { if is_dragging() { is_dragging.set(false); on_drag_end.call(()); } },
                onclick: move |_| { on_activate.call(()); },

                if let Some(icon) = &config.icon {
                    span { class: "panel-icon", {icon.clone()} }
                }

                span { class: "panel-title", {config.title.clone()} }

                div { class: "panel-controls",
                    if config.can_float {
                        button { class: "panel-control-btn", title: "Undock panel", "⬚" }
                    }
                    if config.can_close {
                        button { class: "panel-control-btn", title: "Close panel", "×" }
                    }
                }
            }

            div {
                class: "panel-content",
                {children}
            }
        }
    }
}
