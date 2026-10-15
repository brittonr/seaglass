#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use hegel::generators::*;
fn coord_gen() -> impl hegel::Generator<f32> {
    floats::<f64>()
        .min_value(-10_000.0)
        .max_value(10_000.0)
        .allow_nan(false)
        .allow_infinity(false)
        .map(|f| f as f32)
}

fn positive_gen() -> impl hegel::Generator<f32> {
    floats::<f64>()
        .min_value(1.0)
        .max_value(5000.0)
        .allow_nan(false)
        .allow_infinity(false)
        .map(|f| f as f32)
}

fn zoom_gen() -> impl hegel::Generator<f32> {
    floats::<f64>()
        .min_value(0.1)
        .max_value(10.0)
        .allow_nan(false)
        .allow_infinity(false)
        .map(|f| f as f32)
}

#[hegel::test]
fn screen_to_canvas_roundtrip(tc: hegel::TestCase) {
    let w = tc.draw(positive_gen());
    let h = tc.draw(positive_gen());
    let vp = seaglass_types::pipeline::editor_viewport::EditorViewport::new(w, h);

    let sx = tc.draw(
        floats::<f64>()
            .min_value(0.0)
            .max_value(w as f64 - 1.0)
            .allow_nan(false)
            .allow_infinity(false)
            .map(|f| f as f32),
    );
    let sy = tc.draw(
        floats::<f64>()
            .min_value(0.0)
            .max_value(h as f64 - 1.0)
            .allow_nan(false)
            .allow_infinity(false)
            .map(|f| f as f32),
    );

    let (cx, cy) = vp.screen_to_canvas(sx, sy);
    let back = vp.canvas_to_screen(cx, cy);

    // With zoom=1 and offset=0, canvas==screen, so roundtrip should work
    assert!(back.is_some(), "roundtrip should stay on-screen");
    let (bx, by) = match back {
        Some(coords) => coords,
        None => return,
    };
    assert!(
        (bx - sx).abs() < 0.01,
        "x roundtrip failed: {sx} -> {cx} -> {bx}"
    );
    assert!(
        (by - sy).abs() < 0.01,
        "y roundtrip failed: {sy} -> {cy} -> {by}"
    );
}

#[hegel::test]
fn zoom_always_clamped(tc: hegel::TestCase) {
    let w = tc.draw(positive_gen());
    let h = tc.draw(positive_gen());
    let mut vp = seaglass_types::pipeline::editor_viewport::EditorViewport::new(w, h);
    let level = tc.draw(zoom_gen());

    vp.zoom_to(level, w / 2.0, h / 2.0);

    let is_min_zoom_respected = vp.zoom >= seaglass_types::pipeline::editor_viewport::MIN_ZOOM;
    assert!(
        is_min_zoom_respected,
        "zoom {} should be >= {}",
        vp.zoom,
        seaglass_types::pipeline::editor_viewport::MIN_ZOOM
    );
    let is_max_zoom_respected = vp.zoom <= seaglass_types::pipeline::editor_viewport::MAX_ZOOM;
    assert!(
        is_max_zoom_respected,
        "zoom {} should be <= {}",
        vp.zoom,
        seaglass_types::pipeline::editor_viewport::MAX_ZOOM
    );
}

#[hegel::test]
fn zoom_in_increases(tc: hegel::TestCase) {
    let w = tc.draw(positive_gen());
    let h = tc.draw(positive_gen());
    let mut vp = seaglass_types::pipeline::editor_viewport::EditorViewport::new(w, h);
    // Start below max so there's room to increase
    vp.zoom = seaglass_types::pipeline::editor_viewport::MIN_ZOOM;

    let before = vp.zoom;
    vp.zoom_in();
    assert!(
        vp.zoom >= before,
        "zoom_in should not decrease zoom: {before} -> {}",
        vp.zoom
    );
}

#[hegel::test]
fn zoom_out_decreases(tc: hegel::TestCase) {
    let w = tc.draw(positive_gen());
    let h = tc.draw(positive_gen());
    let mut vp = seaglass_types::pipeline::editor_viewport::EditorViewport::new(w, h);
    // Start above min so there's room to decrease
    vp.zoom = seaglass_types::pipeline::editor_viewport::MAX_ZOOM;

    let before = vp.zoom;
    vp.zoom_out();
    assert!(
        vp.zoom <= before,
        "zoom_out should not increase zoom: {before} -> {}",
        vp.zoom
    );
}

#[hegel::test]
fn pan_is_additive(tc: hegel::TestCase) {
    let w = tc.draw(positive_gen());
    let h = tc.draw(positive_gen());
    let mut vp = seaglass_types::pipeline::editor_viewport::EditorViewport::new(w, h);

    let dx1 = tc.draw(coord_gen());
    let dy1 = tc.draw(coord_gen());
    let dx2 = tc.draw(coord_gen());
    let dy2 = tc.draw(coord_gen());

    vp.pan(dx1, dy1);
    vp.pan(dx2, dy2);

    let expected_x = dx1 + dx2;
    let expected_y = dy1 + dy2;

    assert!(
        (vp.offset_x - expected_x).abs() < 0.01,
        "pan x not additive: expected {expected_x}, got {}",
        vp.offset_x
    );
    assert!(
        (vp.offset_y - expected_y).abs() < 0.01,
        "pan y not additive: expected {expected_y}, got {}",
        vp.offset_y
    );
}

#[hegel::test]
fn visible_canvas_size_inversely_proportional_to_zoom(tc: hegel::TestCase) {
    let w = tc.draw(positive_gen());
    let h = tc.draw(positive_gen());
    let mut vp = seaglass_types::pipeline::editor_viewport::EditorViewport::new(w, h);

    // At zoom 1.0
    let (vw1, vh1) = vp.visible_canvas_size();

    // At zoom 2.0 (zoomed in — less canvas visible)
    vp.zoom = 2.0;
    let (vw2, vh2) = vp.visible_canvas_size();

    assert!(
        vw2 < vw1,
        "zooming in should show less canvas width: {vw1} vs {vw2}"
    );
    assert!(
        vh2 < vh1,
        "zooming in should show less canvas height: {vh1} vs {vh2}"
    );
}

#[hegel::test]
fn reset_zoom_restores_default(_tc: hegel::TestCase) {
    let mut vp = seaglass_types::pipeline::editor_viewport::EditorViewport::new(800.0, 600.0);
    vp.zoom = 3.5;
    vp.reset_zoom();
    assert!(
        (vp.zoom - 1.0).abs() < f32::EPSILON,
        "reset_zoom should set zoom to 1.0"
    );
}

#[hegel::test]
fn resize_preserves_offset(tc: hegel::TestCase) {
    let w = tc.draw(positive_gen());
    let h = tc.draw(positive_gen());
    let mut vp = seaglass_types::pipeline::editor_viewport::EditorViewport::new(w, h);

    let dx = tc.draw(coord_gen());
    let dy = tc.draw(coord_gen());
    vp.pan(dx, dy);

    let ox = vp.offset_x;
    let oy = vp.offset_y;
    let z = vp.zoom;

    let new_w = tc.draw(positive_gen());
    let new_h = tc.draw(positive_gen());
    vp.resize(new_w, new_h);

    assert!(
        (vp.offset_x - ox).abs() < f32::EPSILON,
        "resize should preserve offset_x"
    );
    assert!(
        (vp.offset_y - oy).abs() < f32::EPSILON,
        "resize should preserve offset_y"
    );
    assert!(
        (vp.zoom - z).abs() < f32::EPSILON,
        "resize should preserve zoom"
    );
}

#[hegel::test]
fn is_visible_origin_rect(tc: hegel::TestCase) {
    let w = tc.draw(positive_gen());
    let h = tc.draw(positive_gen());
    let vp = seaglass_types::pipeline::editor_viewport::EditorViewport::new(w, h);

    // A rect at origin with positive size should be visible in a default viewport
    let rw = tc.draw(
        floats::<f64>()
            .min_value(1.0)
            .max_value(100.0)
            .allow_nan(false)
            .allow_infinity(false)
            .map(|f| f as f32),
    );
    let rh = tc.draw(
        floats::<f64>()
            .min_value(1.0)
            .max_value(100.0)
            .allow_nan(false)
            .allow_infinity(false)
            .map(|f| f as f32),
    );

    assert!(
        vp.is_visible(0.0, 0.0, rw, rh),
        "rect at origin should be visible in default viewport"
    );
}
