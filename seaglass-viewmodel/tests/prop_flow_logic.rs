#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use hegel::generators::*;
use hegel::TestCase;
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

struct ZoomCase {
    delta_y: f32,
    mouse_x: f32,
    mouse_y: f32,
    current_zoom: f32,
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

fn coord_gen() -> impl hegel::Generator<f32> {
    floats::<f32>()
        .min_value(-1e4)
        .max_value(1e4)
        .allow_nan(false)
        .allow_infinity(false)
}

fn zoom_gen() -> impl hegel::Generator<f32> {
    floats::<f32>()
        .min_value(0.2)
        .max_value(3.0)
        .allow_nan(false)
        .allow_infinity(false)
}

// ---------- Pan properties ----------

#[hegel::test]
fn pan_identity(tc: TestCase) {
    let pan_x = tc.draw(coord_gen());
    let pan_y = tc.draw(coord_gen());
    let pos_x = tc.draw(coord_gen());
    let pos_y = tc.draw(coord_gen());

    // current == last → zero delta → pan unchanged
    let (new_x, new_y) = compute_pan_offsets_case(PanCase {
        current_x: pos_x,
        current_y: pos_y,
        last_x: pos_x,
        last_y: pos_y,
        current_pan_x: pan_x,
        current_pan_y: pan_y,
    });

    assert!(
        (new_x - pan_x).abs() < 1e-3,
        "pan_x should be unchanged: got {new_x}, expected {pan_x}"
    );
    assert!(
        (new_y - pan_y).abs() < 1e-3,
        "pan_y should be unchanged: got {new_y}, expected {pan_y}"
    );
}

#[hegel::test(test_cases = 200)]
fn pan_is_additive(tc: TestCase) {
    let pan_x = tc.draw(coord_gen());
    let pan_y = tc.draw(coord_gen());
    let origin_x = tc.draw(coord_gen());
    let origin_y = tc.draw(coord_gen());

    let dx1 = tc.draw(
        floats::<f32>()
            .min_value(-500.0)
            .max_value(500.0)
            .allow_nan(false)
            .allow_infinity(false),
    );
    let dy1 = tc.draw(
        floats::<f32>()
            .min_value(-500.0)
            .max_value(500.0)
            .allow_nan(false)
            .allow_infinity(false),
    );
    let dx2 = tc.draw(
        floats::<f32>()
            .min_value(-500.0)
            .max_value(500.0)
            .allow_nan(false)
            .allow_infinity(false),
    );
    let dy2 = tc.draw(
        floats::<f32>()
            .min_value(-500.0)
            .max_value(500.0)
            .allow_nan(false)
            .allow_infinity(false),
    );

    // Two sequential pans
    let (mid_x, mid_y) = compute_pan_offsets_case(PanCase {
        current_x: origin_x + dx1,
        current_y: origin_y + dy1,
        last_x: origin_x,
        last_y: origin_y,
        current_pan_x: pan_x,
        current_pan_y: pan_y,
    });
    let (seq_x, seq_y) = compute_pan_offsets_case(PanCase {
        current_x: origin_x + dx2,
        current_y: origin_y + dy2,
        last_x: origin_x,
        last_y: origin_y,
        current_pan_x: mid_x,
        current_pan_y: mid_y,
    });

    // One combined pan
    let (combo_x, combo_y) = compute_pan_offsets_case(PanCase {
        current_x: origin_x + dx1 + dx2,
        current_y: origin_y + dy1 + dy2,
        last_x: origin_x,
        last_y: origin_y,
        current_pan_x: pan_x,
        current_pan_y: pan_y,
    });

    assert!(
        (seq_x - combo_x).abs() < 1e-1,
        "pan additivity failed on x: sequential={seq_x}, combined={combo_x}"
    );
    assert!(
        (seq_y - combo_y).abs() < 1e-1,
        "pan additivity failed on y: sequential={seq_y}, combined={combo_y}"
    );
}

// ---------- Zoom properties ----------

#[hegel::test(test_cases = 200)]
fn zoom_always_clamped(tc: TestCase) {
    let delta = tc.draw(
        floats::<f32>()
            .min_value(-100.0)
            .max_value(100.0)
            .allow_nan(false)
            .allow_infinity(false),
    );
    let mx = tc.draw(coord_gen());
    let my = tc.draw(coord_gen());
    let zoom = tc.draw(
        floats::<f32>()
            .min_value(0.1)
            .max_value(5.0)
            .allow_nan(false)
            .allow_infinity(false),
    );
    let px = tc.draw(coord_gen());
    let py = tc.draw(coord_gen());

    let (new_zoom, _, _) = compute_zoom_transform_case(ZoomCase {
        delta_y: delta,
        mouse_x: mx,
        mouse_y: my,
        current_zoom: zoom,
        current_pan_x: px,
        current_pan_y: py,
    });

    assert!(new_zoom >= 0.2, "zoom {new_zoom} below minimum 0.2");
    assert!(new_zoom <= 3.0, "zoom {new_zoom} above maximum 3.0");
}

#[hegel::test(test_cases = 200)]
fn zoom_preserves_mouse_point(tc: TestCase) {
    let delta = tc.draw(
        floats::<f32>()
            .min_value(-10.0)
            .max_value(10.0)
            .allow_nan(false)
            .allow_infinity(false),
    );
    let mx = tc.draw(
        floats::<f32>()
            .min_value(0.0)
            .max_value(2000.0)
            .allow_nan(false)
            .allow_infinity(false),
    );
    let my = tc.draw(
        floats::<f32>()
            .min_value(0.0)
            .max_value(2000.0)
            .allow_nan(false)
            .allow_infinity(false),
    );
    let zoom = tc.draw(zoom_gen());
    let px = tc.draw(coord_gen());
    let py = tc.draw(coord_gen());

    let (new_zoom, new_px, new_py) = compute_zoom_transform_case(ZoomCase {
        delta_y: delta,
        mouse_x: mx,
        mouse_y: my,
        current_zoom: zoom,
        current_pan_x: px,
        current_pan_y: py,
    });

    // World coordinate under mouse before and after should match
    let world_before_x = (mx - px) / zoom;
    let world_after_x = (mx - new_px) / new_zoom;
    let world_before_y = (my - py) / zoom;
    let world_after_y = (my - new_py) / new_zoom;

    assert!(
        (world_before_x - world_after_x).abs() < 0.5,
        "world x shifted: before={world_before_x}, after={world_after_x}"
    );
    assert!(
        (world_before_y - world_after_y).abs() < 0.5,
        "world y shifted: before={world_before_y}, after={world_after_y}"
    );
}

#[hegel::test(test_cases = 200)]
fn zoom_monotonicity(tc: TestCase) {
    let mx = tc.draw(coord_gen());
    let my = tc.draw(coord_gen());
    let zoom = tc.draw(zoom_gen());
    let px = tc.draw(coord_gen());
    let py = tc.draw(coord_gen());

    let (zoom_in, _, _) = compute_zoom_transform_case(ZoomCase {
        delta_y: -1.0,
        mouse_x: mx,
        mouse_y: my,
        current_zoom: zoom,
        current_pan_x: px,
        current_pan_y: py,
    });
    let (zoom_out, _, _) = compute_zoom_transform_case(ZoomCase {
        delta_y: 1.0,
        mouse_x: mx,
        mouse_y: my,
        current_zoom: zoom,
        current_pan_x: px,
        current_pan_y: py,
    });

    // Negative delta always increases zoom (until clamp)
    if zoom >= 3.0 {
        assert_eq!(zoom_in, 3.0, "zoom should stay clamped at the maximum");
    } else {
        assert!(
            zoom_in >= zoom,
            "zoom in should increase: {zoom} -> {zoom_in}"
        );
    }

    // Positive delta always decreases zoom (until clamp)
    if zoom <= 0.2 {
        assert_eq!(zoom_out, 0.2, "zoom should stay clamped at the minimum");
    } else {
        assert!(
            zoom_out <= zoom,
            "zoom out should decrease: {zoom} -> {zoom_out}"
        );
    }
}

#[hegel::test(test_cases = 200)]
fn zoom_in_then_out_near_identity(tc: TestCase) {
    let mx = tc.draw(
        floats::<f32>()
            .min_value(0.0)
            .max_value(1000.0)
            .allow_nan(false)
            .allow_infinity(false),
    );
    let my = tc.draw(
        floats::<f32>()
            .min_value(0.0)
            .max_value(1000.0)
            .allow_nan(false)
            .allow_infinity(false),
    );
    // Keep zoom in a range where both in/out won't hit clamps
    let zoom = tc.draw(
        floats::<f32>()
            .min_value(0.5)
            .max_value(2.5)
            .allow_nan(false)
            .allow_infinity(false),
    );
    let px = tc.draw(coord_gen());
    let py = tc.draw(coord_gen());

    let (z1, px1, py1) = compute_zoom_transform_case(ZoomCase {
        delta_y: -1.0,
        mouse_x: mx,
        mouse_y: my,
        current_zoom: zoom,
        current_pan_x: px,
        current_pan_y: py,
    });
    let (z2, _, _) = compute_zoom_transform_case(ZoomCase {
        delta_y: 1.0,
        mouse_x: mx,
        mouse_y: my,
        current_zoom: z1,
        current_pan_x: px1,
        current_pan_y: py1,
    });

    assert!(
        (z2 - zoom).abs() < 0.01,
        "zoom in+out should ≈ identity: started at {zoom}, ended at {z2}"
    );
}
