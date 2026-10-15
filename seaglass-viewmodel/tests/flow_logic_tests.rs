#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Tests for pure flow canvas computation: pan offsets and zoom transforms.

use seaglass_viewmodel::display::flow_logic::{
    compute_pan_offsets as compute_pan_offsets_raw,
    compute_zoom_transform as compute_zoom_transform_raw, PanInput, ZoomInput,
};

struct PanCase {
    current_x: f32,
    current_y: f32,
    last_x: f32,
    last_y: f32,
    current_pan_x: f32,
    current_pan_y: f32,
}

fn compute_pan_offsets_case(input: PanCase) -> (f32, f32) {
    compute_pan_offsets_raw(PanInput {
        current_x: input.current_x,
        current_y: input.current_y,
        last_x: input.last_x,
        last_y: input.last_y,
        current_pan_x: input.current_pan_x,
        current_pan_y: input.current_pan_y,
    })
}

struct ZoomCase {
    delta_y: f32,
    mouse_x: f32,
    mouse_y: f32,
    current_zoom: f32,
    current_pan_x: f32,
    current_pan_y: f32,
}

fn compute_zoom_transform_case(input: ZoomCase) -> (f32, f32, f32) {
    compute_zoom_transform_raw(ZoomInput {
        delta_y: input.delta_y,
        mouse_x: input.mouse_x,
        mouse_y: input.mouse_y,
        current_zoom: input.current_zoom,
        current_pan_x: input.current_pan_x,
        current_pan_y: input.current_pan_y,
    })
}

// --- compute_pan_offsets ---

#[test]
fn pan_no_movement() {
    let (px, py) = compute_pan_offsets_case(PanCase {
        current_x: 100.0,
        current_y: 200.0,
        last_x: 100.0,
        last_y: 200.0,
        current_pan_x: 50.0,
        current_pan_y: 75.0,
    });
    assert_eq!(px, 50.0);
    assert_eq!(py, 75.0);
}

#[test]
fn pan_moves_right_and_down() {
    let (px, py) = compute_pan_offsets_case(PanCase {
        current_x: 110.0,
        current_y: 220.0,
        last_x: 100.0,
        last_y: 200.0,
        current_pan_x: 0.0,
        current_pan_y: 0.0,
    });
    assert_eq!(px, 10.0); // delta_x = 10
    assert_eq!(py, 20.0); // delta_y = 20
}

#[test]
fn pan_moves_left_and_up() {
    let (px, py) = compute_pan_offsets_case(PanCase {
        current_x: 90.0,
        current_y: 180.0,
        last_x: 100.0,
        last_y: 200.0,
        current_pan_x: 50.0,
        current_pan_y: 50.0,
    });
    assert_eq!(px, 40.0); // 50 + (-10)
    assert_eq!(py, 30.0); // 50 + (-20)
}

#[test]
fn pan_accumulates_across_calls() {
    let (px, py) = compute_pan_offsets_case(PanCase {
        current_x: 110.0,
        current_y: 110.0,
        last_x: 100.0,
        last_y: 100.0,
        current_pan_x: 0.0,
        current_pan_y: 0.0,
    });
    let (px2, py2) = compute_pan_offsets_case(PanCase {
        current_x: 120.0,
        current_y: 120.0,
        last_x: 110.0,
        last_y: 110.0,
        current_pan_x: px,
        current_pan_y: py,
    });
    // Total delta: +20, +20
    assert_eq!(px2, 20.0);
    assert_eq!(py2, 20.0);
}

#[test]
fn pan_with_negative_coordinates() {
    let (px, py) = compute_pan_offsets_case(PanCase {
        current_x: -50.0,
        current_y: -100.0,
        last_x: -60.0,
        last_y: -110.0,
        current_pan_x: 0.0,
        current_pan_y: 0.0,
    });
    assert_eq!(px, 10.0); // -50 - (-60) = 10
    assert_eq!(py, 10.0); // -100 - (-110) = 10
}

// --- compute_zoom_transform ---

#[test]
fn zoom_in_increases_zoom() {
    let (new_zoom, _, _) = compute_zoom_transform_case(ZoomCase {
        delta_y: -1.0,
        mouse_x: 400.0,
        mouse_y: 300.0,
        current_zoom: 1.0,
        current_pan_x: 0.0,
        current_pan_y: 0.0,
    });
    assert!(new_zoom > 1.0);
}

#[test]
fn zoom_out_decreases_zoom() {
    let (new_zoom, _, _) = compute_zoom_transform_case(ZoomCase {
        delta_y: 1.0,
        mouse_x: 400.0,
        mouse_y: 300.0,
        current_zoom: 1.0,
        current_pan_x: 0.0,
        current_pan_y: 0.0,
    });
    assert!(new_zoom < 1.0);
}

#[test]
fn zoom_clamps_to_minimum() {
    // Start very zoomed out, try to zoom out more
    let (new_zoom, _, _) = compute_zoom_transform_case(ZoomCase {
        delta_y: 1.0,
        mouse_x: 0.0,
        mouse_y: 0.0,
        current_zoom: 0.2,
        current_pan_x: 0.0,
        current_pan_y: 0.0,
    });
    assert!(
        new_zoom >= 0.2,
        "zoom should not go below 0.2, got {new_zoom}"
    );
}

#[test]
fn zoom_clamps_to_maximum() {
    // Start very zoomed in, try to zoom in more
    let (new_zoom, _, _) = compute_zoom_transform_case(ZoomCase {
        delta_y: -1.0,
        mouse_x: 0.0,
        mouse_y: 0.0,
        current_zoom: 3.0,
        current_pan_x: 0.0,
        current_pan_y: 0.0,
    });
    assert!(
        new_zoom <= 3.0,
        "zoom should not exceed 3.0, got {new_zoom}"
    );
}

#[test]
fn zoom_centers_on_mouse_position() {
    // When zooming in at the origin, pan should stay at origin
    let (_, new_pan_x, new_pan_y) = compute_zoom_transform_case(ZoomCase {
        delta_y: -1.0,
        mouse_x: 0.0,
        mouse_y: 0.0,
        current_zoom: 1.0,
        current_pan_x: 0.0,
        current_pan_y: 0.0,
    });
    assert_eq!(new_pan_x, 0.0);
    assert_eq!(new_pan_y, 0.0);
}

#[test]
fn zoom_at_nonzero_position_adjusts_pan() {
    let mouse_x = 400.0;
    let mouse_y = 300.0;

    let (new_zoom, new_pan_x, new_pan_y) = compute_zoom_transform_case(ZoomCase {
        delta_y: -1.0,
        mouse_x,
        mouse_y,
        current_zoom: 1.0,
        current_pan_x: 0.0,
        current_pan_y: 0.0,
    });

    // The world point under the mouse should stay fixed.
    // Before: world = (mouse - pan) / zoom = (400 - 0) / 1 = 400
    // After:  world = (mouse - new_pan) / new_zoom
    // These should be equal.
    let world_before_x = (mouse_x - 0.0) / 1.0;
    let world_after_x = (mouse_x - new_pan_x) / new_zoom;
    assert!(
        (world_before_x - world_after_x).abs() < 0.01,
        "world x should stay fixed: before={world_before_x}, after={world_after_x}",
    );

    let world_before_y = (mouse_y - 0.0) / 1.0;
    let world_after_y = (mouse_y - new_pan_y) / new_zoom;
    assert!(
        (world_before_y - world_after_y).abs() < 0.01,
        "world y should stay fixed: before={world_before_y}, after={world_after_y}",
    );
}

#[test]
fn zoom_in_then_out_returns_near_original() {
    let (z1, px1, py1) = compute_zoom_transform_case(ZoomCase {
        delta_y: -1.0,
        mouse_x: 400.0,
        mouse_y: 300.0,
        current_zoom: 1.0,
        current_pan_x: 0.0,
        current_pan_y: 0.0,
    });
    let (z2, px2, py2) = compute_zoom_transform_case(ZoomCase {
        delta_y: 1.0,
        mouse_x: 400.0,
        mouse_y: 300.0,
        current_zoom: z1,
        current_pan_x: px1,
        current_pan_y: py1,
    });

    // Zoom in * 1.1, then out / 1.1 → should be ~1.0
    assert!(
        (z2 - 1.0).abs() < 0.01,
        "zoom should return near 1.0, got {z2}"
    );
    assert!(
        (px2 - 0.0).abs() < 0.5,
        "pan_x should return near 0, got {px2}"
    );
    assert!(
        (py2 - 0.0).abs() < 0.5,
        "pan_y should return near 0, got {py2}"
    );
}

#[test]
fn zoom_preserves_point_under_cursor_with_existing_pan() {
    let current_zoom = 1.5;
    let current_pan_x = 100.0;
    let current_pan_y = -50.0;
    let mouse_x = 640.0;
    let mouse_y = 360.0;

    let world_before_x = (mouse_x - current_pan_x) / current_zoom;
    let world_before_y = (mouse_y - current_pan_y) / current_zoom;

    let (new_zoom, new_pan_x, new_pan_y) = compute_zoom_transform_case(ZoomCase {
        delta_y: -1.0,
        mouse_x,
        mouse_y,
        current_zoom,
        current_pan_x,
        current_pan_y,
    });

    let world_after_x = (mouse_x - new_pan_x) / new_zoom;
    let world_after_y = (mouse_y - new_pan_y) / new_zoom;

    assert!(
        (world_before_x - world_after_x).abs() < 0.01,
        "world x drifted: {world_before_x} vs {world_after_x}",
    );
    assert!(
        (world_before_y - world_after_y).abs() < 0.01,
        "world y drifted: {world_before_y} vs {world_after_y}",
    );
}
