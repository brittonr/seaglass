use dioxus::prelude::*;
use docking_layout::{FloatingPanel as FloatingPanelData, PanelConfig};
use seaglass_constants::dimensions;
use seaglass_display_model::style_builders;

#[derive(Clone, PartialEq)]
pub struct FloatingPanelHandlers {
    pub on_move: EventHandler<(f32, f32)>,
    pub on_sz: EventHandler<(f32, f32)>,
    pub on_close: EventHandler<()>,
    pub on_dock: EventHandler<()>,
}

#[derive(Clone, PartialEq)]
struct FloatingPanelHeaderHandlers {
    on_move: EventHandler<(f32, f32)>,
    on_close: EventHandler<()>,
    on_dock: EventHandler<()>,
}

#[component]
pub fn FloatingPanel(
    panel_data: FloatingPanelData,
    config: PanelConfig,
    handlers: FloatingPanelHandlers,
    children: Element,
) -> Element {
    debug_assert!(panel_data.width >= 0.0);
    debug_assert!(panel_data.height >= 0.0);

    let is_dragging = use_signal(|| false);
    let is_resizing = use_signal(|| false);
    let drag_start = use_signal(|| (0.0, 0.0));
    let sz = use_signal(|| (panel_data.width, panel_data.height));

    rsx! {
        div {
            class: "floating-panel",
            "data-testid": "floating-panel",
            style: "{style_builders::floating_panel_style(panel_data.x as f64, panel_data.y as f64, panel_data.width as f64, panel_data.height as f64, panel_data.z_index)}",
            FloatingPanelHeader {
                panel_data: panel_data.clone(),
                config,
                is_dragging,
                drag_start,
                handlers: FloatingPanelHeaderHandlers {
                    on_move: handlers.on_move,
                    on_close: handlers.on_close,
                    on_dock: handlers.on_dock,
                },
            }
            div { class: "floating-panel-content", {children} }
            FloatingPanelResizeHandle {
                panel_data: panel_data.clone(),
                is_resizing,
                drag_start,
                sz,
                on_sz: handlers.on_sz,
            }
        }
    }
}

/// Draggable header bar with title and controls
#[component]
fn FloatingPanelHeader(
    panel_data: FloatingPanelData,
    config: PanelConfig,
    mut is_dragging: Signal<bool>,
    mut drag_start: Signal<(f32, f32)>,
    handlers: FloatingPanelHeaderHandlers,
) -> Element {
    rsx! {
        div {
            class: "floating-panel-header",
            onmousedown: move |e| {
                is_dragging.set(true);
                drag_start.set((e.data().page_coordinates().x as f32, e.data().page_coordinates().y as f32));
            },
            onmousemove: move |e| {
                if is_dragging() {
                    let dx = (e.data().page_coordinates().x as f32) - drag_start().0;
                    let dy = (e.data().page_coordinates().y as f32) - drag_start().1;
                    handlers.on_move.call((panel_data.x + dx, panel_data.y + dy));
                }
            },
            onmouseup: move |_| is_dragging.set(false),
            if let Some(icon) = &config.icon { span { class: "panel-icon", {icon.clone()} } }
            span { class: "panel-title", {config.title.clone()} }
            div { class: "floating-panel-controls",
                button { class: "panel-control-btn", title: "Dock panel",
                    onclick: move |_| handlers.on_dock.call(()), "\u{2b1c}" }
                button { class: "panel-control-btn", title: "Close panel",
                    onclick: move |_| handlers.on_close.call(()), "\u{00d7}" }
            }
        }
    }
}

/// Resize handle in bottom-right corner
#[component]
fn FloatingPanelResizeHandle(
    panel_data: FloatingPanelData,
    mut is_resizing: Signal<bool>,
    mut drag_start: Signal<(f32, f32)>,
    mut sz: Signal<(f32, f32)>,
    on_sz: EventHandler<(f32, f32)>,
) -> Element {
    rsx! {
        div {
            class: "floating-panel-resize-handle",
            onmousedown: move |e| {
                is_resizing.set(true);
                drag_start.set((e.data().page_coordinates().x as f32, e.data().page_coordinates().y as f32));
                sz.set((panel_data.width, panel_data.height));
            },
            onmousemove: move |e| {
                if is_resizing() {
                    let dx = (e.data().page_coordinates().x as f32) - drag_start().0;
                    let dy = (e.data().page_coordinates().y as f32) - drag_start().1;
                    let w = (sz().0 + dx).max(dimensions::MIN_FLOATING_PANEL_WIDTH as f32);
                    let h = (sz().1 + dy).max(dimensions::MIN_FLOATING_PANEL_HEIGHT as f32);
                    on_sz.call((w, h));
                }
            },
            onmouseup: move |_| is_resizing.set(false),
        }
    }
}
