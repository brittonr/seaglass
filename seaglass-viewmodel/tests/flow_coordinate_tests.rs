#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Tests for flow canvas coordinate transforms.
//!
//! The chain is: page_coordinates → canvas-local → world.
//! Bug found 2026-03-31: using element_coordinates() gave coordinates relative
//! to the clicked child element instead of the canvas container, breaking all
//! hit-testing when clicking on node cards.

use seaglass_types::flow::state::{screen_to_world, world_to_screen, VisualGraphState};
use seaglass_types::flow::UiPoint;

struct StateCase {
    zoom: f32,
    pan_x: f32,
    pan_y: f32,
    offset_x: f32,
    offset_y: f32,
}

const DEFAULT_CANVAS_WIDTH: f32 = 800.0;
const DEFAULT_CANVAS_HEIGHT: f32 = 600.0;

fn make_state(input: StateCase) -> VisualGraphState {
    VisualGraphState {
        currently_dragging: None,
        connecting_from: None,
        connecting_from_role: None,
        connecting_from_unmatched: false,
        mouse_position: UiPoint::new(0.0, 0.0),
        snapped_position: None,
        zoom: input.zoom,
        pan_x: input.pan_x,
        pan_y: input.pan_y,
        is_panning: false,
        last_pan_position: UiPoint::new(0.0, 0.0),
        context_menu: None,
        pending_menu_action: None,
        keyboard_connect_candidate: None,
        canvas_offset_x: input.offset_x,
        canvas_offset_y: input.offset_y,
        canvas_width: DEFAULT_CANVAS_WIDTH,
        canvas_height: DEFAULT_CANVAS_HEIGHT,
    }
}

/// Replicate the page_to_canvas function from events.rs
/// (it lives in the web crate so we inline the logic here for testing)
fn page_to_canvas(page_pos: UiPoint, state: &VisualGraphState) -> UiPoint {
    UiPoint::new(
        page_pos.x - state.canvas_offset_x,
        page_pos.y - state.canvas_offset_y,
    )
}

// ── Basic transforms ────────────────────────────────────────────

#[test]
fn identity_transform() {
    let state = make_state(StateCase {
        zoom: 1.0,
        pan_x: 0.0,
        pan_y: 0.0,
        offset_x: 0.0,
        offset_y: 0.0,
    });
    let world = screen_to_world(UiPoint::new(100.0, 200.0), &state);
    assert_eq!(world.x, 100.0);
    assert_eq!(world.y, 200.0);
}

#[test]
fn zoom_scales_world() {
    let state = make_state(StateCase {
        zoom: 2.0,
        pan_x: 0.0,
        pan_y: 0.0,
        offset_x: 0.0,
        offset_y: 0.0,
    });
    let world = screen_to_world(UiPoint::new(200.0, 400.0), &state);
    assert_eq!(world.x, 100.0);
    assert_eq!(world.y, 200.0);
}

#[test]
fn pan_offsets_world() {
    let state = make_state(StateCase {
        zoom: 1.0,
        pan_x: 50.0,
        pan_y: 100.0,
        offset_x: 0.0,
        offset_y: 0.0,
    });
    let world = screen_to_world(UiPoint::new(150.0, 200.0), &state);
    assert_eq!(world.x, 100.0);
    assert_eq!(world.y, 100.0);
}

#[test]
fn round_trip_world_to_screen_to_world() {
    let state = make_state(StateCase {
        zoom: 1.5,
        pan_x: 30.0,
        pan_y: -20.0,
        offset_x: 0.0,
        offset_y: 0.0,
    });
    let original = UiPoint::new(123.0, 456.0);
    let screen = world_to_screen(original, &state);
    let back = screen_to_world(screen, &state);
    assert!((back.x - original.x).abs() < 0.001);
    assert!((back.y - original.y).abs() < 0.001);
}

// ── page → canvas → world chain ─────────────────────────────────

#[test]
fn page_to_canvas_subtracts_offset() {
    let state = make_state(StateCase {
        zoom: 1.0,
        pan_x: 0.0,
        pan_y: 0.0,
        offset_x: 263.0,
        offset_y: 106.0,
    });
    let canvas = page_to_canvas(UiPoint::new(563.0, 246.0), &state);
    assert_eq!(canvas.x, 300.0);
    assert_eq!(canvas.y, 140.0);
}

#[test]
fn full_chain_page_to_world() {
    let state = make_state(StateCase {
        zoom: 1.0,
        pan_x: 0.0,
        pan_y: 0.0,
        offset_x: 263.0,
        offset_y: 106.0,
    });
    let page_pos = UiPoint::new(563.0, 246.0);
    let canvas_pos = page_to_canvas(page_pos, &state);
    let world_pos = screen_to_world(canvas_pos, &state);
    assert_eq!(world_pos.x, 300.0);
    assert_eq!(world_pos.y, 140.0);
}

#[test]
fn full_chain_with_zoom_and_pan() {
    let state = make_state(StateCase {
        zoom: 2.0,
        pan_x: 10.0,
        pan_y: 20.0,
        offset_x: 100.0,
        offset_y: 50.0,
    });
    let page_pos = UiPoint::new(310.0, 170.0);
    let canvas_pos = page_to_canvas(page_pos, &state);
    assert_eq!(canvas_pos.x, 210.0);
    assert_eq!(canvas_pos.y, 120.0);
    let world_pos = screen_to_world(canvas_pos, &state);
    assert_eq!(world_pos.x, 100.0);
    assert_eq!(world_pos.y, 50.0);
}

// ── Bug regression: zero offset breaks everything ───────────────

#[test]
fn zero_offset_gives_wrong_world_position() {
    let state = make_state(StateCase {
        zoom: 1.0,
        pan_x: 0.0,
        pan_y: 0.0,
        offset_x: 0.0,
        offset_y: 0.0,
    });
    let page_pos = UiPoint::new(563.0, 246.0);
    let canvas_pos = page_to_canvas(page_pos, &state);
    let world_pos = screen_to_world(canvas_pos, &state);

    assert_ne!(world_pos.x, 300.0, "zero offset produces wrong x");
    assert_ne!(world_pos.y, 140.0, "zero offset produces wrong y");
}
