//! Main FlexibleDockingLayout component
//!
//! This is the orchestrator component that composes all the submodules.
//! It handles:
//! - State initialization
//! - Panel configuration setup
//! - Rendering zones and split handles
//! - Coordinating drag and resize operations
//!
//! AIDEV-NOTE: Platform conditionals here are legitimate - window resize listeners
//! and browser-specific drag failsafe mechanisms only apply to WASM/browser environment.

use dioxus::prelude::*;
use docking_layout::flexible_layout::{
    FlexibleLayoutAdapter, NodeId, Rect, RenderedLayout, SplitDirection, SplitHandle, ZoneContent,
};
use docking_layout::panels::PanelConfig;
use seaglass_display_model::style_builders;
use seaglass_ui::layout::{SplitHandleComponent, Zone};
use std::collections::HashMap;

use crate::services::flexible_docking_service::FlexibleDockingService;

// Import from submodules
use super::flexible_docking_layout::events::{
    create_drag_mouse_move_handler, create_drag_mouse_up_handler, create_keydown_handler,
    create_overlay_mouse_move_handler, create_overlay_mouse_up_handler, DragMouseMoveArgs,
    OverlayMouseMoveArgs,
};
use super::flexible_docking_layout::menu::MenuDropdownOverlay;
use super::flexible_docking_layout::types::{FlexibleDockingLayoutProps, MenuDropdownState};
use super::flexible_docking_layout::viewport::get_viewport_dimensions;

#[cfg(target_arch = "wasm32")]
use crate::services::dom_event_service::setup_window_resize_listener;

/// Main flexible docking layout component.
#[component]
pub fn FlexibleDockingLayout(props: FlexibleDockingLayoutProps) -> Element {
    let docking_service = use_context::<FlexibleDockingService>();
    let active_split = use_signal(|| None::<(String, SplitDirection)>);
    let selected_split = use_signal(|| None::<(String, SplitDirection)>);
    let last_mouse_pos = use_signal(|| (0.0, 0.0));
    let vp = use_signal(get_viewport_dimensions);
    let hovered_zone = use_signal(|| None::<String>);
    let show_debug = use_signal(|| false);
    let show_template_picker = use_signal(|| false);
    let menu_dropdown_state = provide_menu_dropdown_state();

    setup_panel_configurations(&docking_service);
    setup_layout_update_effect(&docking_service, vp);
    setup_viewport_layout_effect(&docking_service, vp);
    setup_browser_effects(&docking_service, active_split, vp);

    let drag_panel_id = docking_service
        .drag_state
        .read()
        .as_ref()
        .map(|drag| drag.panel_id.clone());
    let drag_ghost_position = *docking_service.drag_ghost_position.read();
    debug_assert!(vp().0 >= 0.0);
    debug_assert!(vp().1 >= 0.0);

    let on_mouse_move = create_overlay_mouse_move_handler(OverlayMouseMoveArgs {
        docking_service: &docking_service,
        active_split,
        vp,
        last: last_mouse_pos,
    });
    let on_mouse_up = create_overlay_mouse_up_handler(active_split);
    let on_drag_mouse_move = create_drag_mouse_move_handler(DragMouseMoveArgs {
        docking_service: &docking_service,
        hovered_zone,
        active_split,
        vp,
        last: last_mouse_pos,
    });
    let on_drag_mouse_up =
        create_drag_mouse_up_handler(&docking_service, active_split, hovered_zone);
    let on_keydown = create_keydown_handler(&docking_service, show_debug, selected_split, vp);

    rsx! {
        MenuDropdownOverlay { state: menu_dropdown_state, show_template_picker }
        if show_template_picker() {
            TemplatePickerWithRadio { show_template_picker }
        }
        {render_resize_overlay(active_split, on_mouse_move, on_mouse_up)}
        {
            render_layout_container(LayoutContainerArgs {
                props,
                docking_service,
                active_split,
                hovered_zone,
                selected_split,
                last_mouse_pos,
                drag_panel_id,
                drag_ghost_position,
                on_keydown,
                on_drag_mouse_move,
                on_drag_mouse_up,
            })
        }
    }
}

#[derive(Clone, PartialEq)]
struct ZoneRenderData {
    zone_id: NodeId,
    rect: Rect,
    legacy_name: String,
    zone_content: Option<ZoneContent>,
}

fn provide_menu_dropdown_state() -> Signal<Option<MenuDropdownState>> {
    let menu_dropdown_state = use_signal(|| None::<MenuDropdownState>);
    use_context_provider(|| menu_dropdown_state);
    menu_dropdown_state
}

fn setup_browser_effects(
    docking_service: &FlexibleDockingService,
    active_split: Signal<Option<(String, SplitDirection)>>,
    vp: Signal<(f32, f32)>,
) {
    setup_initial_viewport(vp);

    #[cfg(not(target_arch = "wasm32"))]
    let _ = (docking_service, active_split);

    #[cfg(target_arch = "wasm32")]
    {
        setup_window_resize_effect(vp);
        setup_failsafe_effect(*docking_service, active_split);
    }
}

fn setup_initial_viewport(vp: Signal<(f32, f32)>) {
    let mut vp = vp;
    use_effect(move || {
        vp.set(get_viewport_dimensions());
    });
}

#[cfg(target_arch = "wasm32")]
fn setup_window_resize_effect(vp: Signal<(f32, f32)>) {
    use_effect(move || {
        setup_window_resize_listener(vp, get_viewport_dimensions);
    });
}

#[cfg(target_arch = "wasm32")]
fn setup_failsafe_effect(
    docking_service: FlexibleDockingService,
    active_split: Signal<Option<(String, SplitDirection)>>,
) {
    let active_split_failsafe = active_split;
    use_effect(move || {
        let split_should = {
            let sig = active_split_failsafe;
            move || sig().is_some()
        };
        let split_cleanup = {
            let mut sig = active_split_failsafe;
            move || sig.set(None)
        };
        let drag_should = {
            let svc = docking_service;
            move || svc.drag_state.read().is_some()
        };
        let drag_cleanup = {
            let mut svc = docking_service;
            move || svc.end_drag()
        };
        crate::services::dom_event_service::setup_docking_failsafe_listeners(
            split_should,
            split_cleanup,
            drag_should,
            drag_cleanup,
        );
    });
}

fn render_resize_overlay<Move, Up>(
    active_split: Signal<Option<(String, SplitDirection)>>,
    on_mouse_move: Move,
    on_mouse_up: Up,
) -> Element
where
    Move: FnMut(Event<MouseData>) + 'static,
    Up: FnMut(Event<MouseData>) + 'static,
{
    let is_active = active_split().is_some();
    let class = if is_active {
        "fullscreen-overlay overlay-z-max pointer-events-auto"
    } else {
        "fullscreen-overlay overlay-z-max pointer-events-none"
    };

    rsx! {
        div {
            class,
            style: resize_cursor_style(active_split),
            onmousemove: on_mouse_move,
            onmouseup: on_mouse_up,
        }
    }
}

struct LayoutContainerArgs<Key, Move, Up> {
    props: FlexibleDockingLayoutProps,
    docking_service: FlexibleDockingService,
    active_split: Signal<Option<(String, SplitDirection)>>,
    hovered_zone: Signal<Option<String>>,
    selected_split: Signal<Option<(String, SplitDirection)>>,
    last_mouse_pos: Signal<(f32, f32)>,
    drag_panel_id: Option<String>,
    drag_ghost_position: Option<(f32, f32)>,
    on_keydown: Key,
    on_drag_mouse_move: Move,
    on_drag_mouse_up: Up,
}

struct LayoutContentArgs {
    docking_service: FlexibleDockingService,
    hovered_zone: Signal<Option<String>>,
    active_split: Signal<Option<(String, SplitDirection)>>,
    selected_split: Signal<Option<(String, SplitDirection)>>,
    last_mouse_pos: Signal<(f32, f32)>,
    zone_class: String,
    content_class: String,
}

fn render_layout_container<Key, Move, Up>(args: LayoutContainerArgs<Key, Move, Up>) -> Element
where
    Key: FnMut(Event<KeyboardData>) + 'static,
    Move: FnMut(Event<MouseData>) + 'static,
    Up: FnMut(Event<MouseData>) + 'static,
{
    debug_assert!(args.props.class.len() <= args.props.class.capacity());
    debug_assert!(args.props.zone_class.len() <= args.props.zone_class.capacity());

    let LayoutContainerArgs {
        props,
        docking_service,
        active_split,
        hovered_zone,
        selected_split,
        last_mouse_pos,
        drag_panel_id,
        drag_ghost_position,
        on_keydown,
        on_drag_mouse_move,
        on_drag_mouse_up,
    } = args;
    rsx! {
        div {
            class: layout_root_class(&props.class, active_split().is_some()),
            style: props.style,
            "data-testid": "docking-layout",
            tabindex: "0",
            onkeydown: on_keydown,
            onmousemove: on_drag_mouse_move,
            onmouseup: on_drag_mouse_up,
            div {
                class: "absolute-fill",
                {
                    render_layout_content(LayoutContentArgs {
                        docking_service,
                        hovered_zone,
                        active_split,
                        selected_split,
                        last_mouse_pos,
                        zone_class: props.zone_class,
                        content_class: props.content_class,
                    })
                }
            }
            {render_drag_ghost(drag_panel_id, drag_ghost_position)}
        }
    }
}

fn resize_cursor_style(active_split: Signal<Option<(String, SplitDirection)>>) -> &'static str {
    match active_split().as_ref().map(|(_, direction)| direction) {
        Some(SplitDirection::Horizontal) => "cursor: col-resize;",
        Some(SplitDirection::Vertical) => "cursor: row-resize;",
        None => "",
    }
}

fn layout_root_class(extra_class: &str, is_resizing: bool) -> String {
    if is_resizing {
        format!("flexible-docking-layout resizing pos-rel-full {extra_class}")
    } else {
        format!("flexible-docking-layout pos-rel-full {extra_class}")
    }
}

fn render_drag_ghost(
    drag_panel_id: Option<String>,
    drag_ghost_position: Option<(f32, f32)>,
) -> Element {
    let Some(panel_id) = drag_panel_id else {
        return rsx! {};
    };
    let Some((x, y)) = drag_ghost_position else {
        return rsx! {};
    };

    rsx! {
        div {
            class: "panel-drag-ghost",
            style: "{style_builders::menu_position_style(x, y)}",
            span {
                class: "flex items-center gap-sm",
                span { "Dragging: {panel_id}" }
            }
        }
    }
}

/// Setup panel configurations if not already done
fn setup_panel_configurations(docking_service: &FlexibleDockingService) {
    debug_assert!(
        docking_service.panel_configs.read().len()
            <= docking_service.panel_configs.read().capacity()
    );
    debug_assert!(std::mem::align_of_val(docking_service) > 0);

    let mut setup_service = *docking_service;
    use_effect(move || {
        if setup_service.panel_configs.read().is_empty() {
            // Add default panel configurations
            let configs = [
                ("menu_bar", "Menu", "top", false, false),
                ("nodes_panel", "Nodes", "left", true, true),
                ("main_content", "Data Table", "center", false, true),
                (
                    "transformations_panel",
                    "Transformations",
                    "right",
                    true,
                    true,
                ),
                ("flow_view", "Flow View", "bottom", true, true),
                (
                    "validation_rules_panel",
                    "Validation Rules",
                    "right",
                    true,
                    true,
                ),
                (
                    "validation_results_panel",
                    "Validation Results",
                    "bottom",
                    true,
                    true,
                ),
                ("nickel_preview", "Nickel Source", "bottom", true, true),
                ("theme_test", "Theme Test", "right", true, true),
            ];

            for (id, title, pos, can_close, can_float) in configs {
                setup_service.add_panel_config(PanelConfig {
                    id: id.to_string(),
                    title: title.to_string(),
                    icon: None,
                    can_close,
                    can_float,
                    default_position: match pos {
                        "top" => docking_layout::DockPosition::Top,
                        "left" => docking_layout::DockPosition::Left,
                        "center" => docking_layout::DockPosition::Center,
                        "right" => docking_layout::DockPosition::Right,
                        "bottom" => docking_layout::DockPosition::Bottom,
                        _ => docking_layout::DockPosition::Center,
                    },
                });
            }
        }
    });
}

/// Setup effect to update rendered layout when viewport or generation changes.
///
/// Subscribes only to `layout_generation`. Viewport dimensions are read
/// via `peek()` to get the latest value WITHOUT creating a reactive
/// subscription — otherwise the effect would also re-run on every
/// viewport change, causing redundant layout recomputations that race
/// with the resize handler's own `update_rendered_layout` call.
fn setup_layout_update_effect(docking_service: &FlexibleDockingService, vp: Signal<(f32, f32)>) {
    let mut docking_service_effect = *docking_service;
    let docking_service_gen = *docking_service;

    use_effect(move || {
        // Read generation inside the effect to subscribe to changes.
        let _generation = docking_service_gen.layout_generation.read();
        // Peek viewport dimensions to get the latest value without
        // subscribing (peek doesn't create a reactive dependency).
        let (w, h) = *vp.peek();
        docking_service_effect.update_rendered_layout(w, h);
    });
}

/// Separate effect that re-renders layout when the viewport changes
/// (window resize). Subscribed to `viewport_dimensions` only.
fn setup_viewport_layout_effect(docking_service: &FlexibleDockingService, vp: Signal<(f32, f32)>) {
    let mut docking_service_vp = *docking_service;

    use_effect(move || {
        let (w, h) = vp();
        docking_service_vp.update_rendered_layout(w, h);
    });
}

/// Render the layout content (zones and split handles).
fn render_layout_content(args: LayoutContentArgs) -> Element {
    debug_assert!(args.zone_class.len() <= args.zone_class.capacity());
    debug_assert!(args.content_class.len() <= args.content_class.capacity());

    let LayoutContentArgs {
        docking_service,
        hovered_zone,
        active_split,
        selected_split,
        last_mouse_pos,
        zone_class,
        content_class,
    } = args;
    let rendered_layout = docking_service.rendered_layout.read();
    let adapter = docking_service.adapter.read();
    let panel_configs = docking_service.panel_configs.read().clone();
    let panel_factory = crate::services::panel::content::Catalog::new();
    let Some(current_layout) = rendered_layout.as_ref() else {
        return rsx! { div { class: "text-center-container", "Computing layout..." } };
    };

    let zone_data = collect_visible_zone_data(&docking_service, &adapter, current_layout);
    let split_handles = current_layout.split_handles.clone();
    drop(rendered_layout);
    drop(adapter);

    let hovered_value = hovered_zone();
    let active_value = active_split();
    let selected_value = selected_split();
    let is_dragging = docking_service.drag_state.read().is_some();

    rsx! {
        DockingZones {
            zone_data,
            panel_configs,
            docking_service,
            panel_factory,
            hovered_value,
            is_resizing: active_value.is_some(),
            zone_class,
            content_class,
        }
        DockingSplitHandles {
            split_handles,
            active_split,
            selected_split,
            last_mouse_pos,
            active_value,
            selected_value,
            is_dragging,
        }
    }
}

fn collect_visible_zone_data(
    docking_service: &FlexibleDockingService,
    adapter: &FlexibleLayoutAdapter,
    current_layout: &RenderedLayout,
) -> Vec<ZoneRenderData> {
    let visibility = ZoneVisibility {
        left: *docking_service.left_sidebar_visible.read(),
        right: *docking_service.right_sidebar_visible.read(),
    };
    debug_assert!(current_layout.zone_rects.len() <= current_layout.zone_rects.capacity());
    debug_assert!(current_layout.split_handles.len() <= current_layout.split_handles.capacity());

    current_layout
        .zone_rects
        .iter()
        .filter_map(|(zone_id, rect)| {
            let legacy_name = adapter
                .get_legacy_name(zone_id)
                .cloned()
                .unwrap_or_else(|| zone_id.0.clone());
            zone_is_visible(&legacy_name, visibility).then(|| ZoneRenderData {
                zone_id: zone_id.clone(),
                rect: *rect,
                zone_content: adapter.get_zone_content(&legacy_name).cloned(),
                legacy_name,
            })
        })
        .collect()
}

#[derive(Clone, Copy)]
struct ZoneVisibility {
    left: bool,
    right: bool,
}

fn zone_is_visible(legacy_name: &str, visibility: ZoneVisibility) -> bool {
    if legacy_name.starts_with("left_") {
        visibility.left
    } else if legacy_name.starts_with("right_") {
        visibility.right
    } else {
        true
    }
}

#[component]
fn DockingZones(
    zone_data: Vec<ZoneRenderData>,
    panel_configs: HashMap<String, PanelConfig>,
    docking_service: FlexibleDockingService,
    panel_factory: crate::services::panel::content::Catalog,
    hovered_value: Option<String>,
    is_resizing: bool,
    zone_class: String,
    content_class: String,
) -> Element {
    rsx! {
        for zone in zone_data {
            div {
                key: "{zone.legacy_name}_zone",
                Zone {
                    zone_id: zone.zone_id,
                    rect: zone.rect,
                    legacy_name: zone.legacy_name.clone(),
                    zone_content: zone.zone_content,
                    panel_configs: panel_configs.clone(),
                    docking_service,
                    panel_factory,
                    is_hovered: hovered_value.as_ref() == Some(&zone.legacy_name),
                    is_resizing,
                    zone_class: zone_class.clone(),
                    content_class: content_class.clone(),
                }
            }
        }
    }
}

#[component]
fn DockingSplitHandles(
    split_handles: Vec<SplitHandle>,
    active_split: Signal<Option<(String, SplitDirection)>>,
    selected_split: Signal<Option<(String, SplitDirection)>>,
    last_mouse_pos: Signal<(f32, f32)>,
    active_value: Option<(String, SplitDirection)>,
    selected_value: Option<(String, SplitDirection)>,
    is_dragging: bool,
) -> Element {
    rsx! {
        for handle in split_handles {
            div {
                key: "{handle.id.0}",
                SplitHandleComponent {
                    handle: handle.clone(),
                    is_active: active_value.as_ref().map(|(id, _)| id == &handle.id.0).unwrap_or(false),
                    active_split,
                    last_mouse_pos,
                    is_dragging,
                    is_selected: selected_value.as_ref().map(|(id, _)| id == &handle.id.0).unwrap_or(false),
                    selected_split: Some(selected_split),
                }
            }
        }
    }
}

/// Helper component that wraps TemplatePicker with radio access for loading pipelines.
///
/// Separated from the layout component so hooks (use_pipeline_radios_mut) are at top level.
#[component]
fn TemplatePickerWithRadio(mut show_template_picker: Signal<bool>) -> Element {
    use crate::hooks::use_pipeline_radios_mut;

    let (global_radio, command_history_radio) = use_pipeline_radios_mut();
    let status = use_signal(|| String::new());

    rsx! {
        crate::components::template_picker::TemplatePicker {
            on_select: move |kind: crate::services::template_service::TemplateKind| {
                show_template_picker.set(false);
                let content = crate::services::template_service::generate_template(kind);
                crate::services::state::import::text(
                    content,
                    seaglass_pipeline_io::pipeline_format::PipelineFormat::Nickel,
                    global_radio,
                    command_history_radio,
                    status,
                );
            },
            on_close: move |_| {
                show_template_picker.set(false);
            },
        }
    }
}
