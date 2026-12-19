//! Observable zone position styling regressions.

use super::*;

#[test]
fn zone_style_never_contains_transform() {
    let cases = [
        zone_position_style(
            docking_layout::flexible_layout::Rect::new(0.0, 0.0, 100.0, 200.0),
            1,
            false,
        ),
        zone_position_style(
            docking_layout::flexible_layout::Rect::new(150.5, 37.0, 500.0, 800.0),
            10,
            true,
        ),
        zone_position_style(
            docking_layout::flexible_layout::Rect::new(677.2, 215.0, 164.8, 157.9),
            1,
            false,
        ),
        zone_position_style(
            docking_layout::flexible_layout::Rect::new(677.2, 215.0, 164.8, 157.9),
            1,
            true,
        ),
    ];
    for (i, style) in cases.iter().enumerate() {
        assert!(style.starts_with("position: absolute;"));
        assert!(
            !style.contains("transform"),
            "case {i}: zone style must never contain 'transform' — \
             Dioxus DOM diffing leaves stale transform properties, \
             doubling the offset. Got: {style}"
        );
    }
}

#[test]
fn zone_style_identical_regardless_of_is_resizing() {
    let a = zone_position_style(
        docking_layout::flexible_layout::Rect::new(300.0, 100.0, 500.0, 400.0),
        10,
        false,
    );
    let b = zone_position_style(
        docking_layout::flexible_layout::Rect::new(300.0, 100.0, 500.0, 400.0),
        10,
        true,
    );
    assert_eq!(
        a, b,
        "zone position style must be identical whether resizing or not"
    );
}

#[test]
fn zone_style_contains_expected_properties() {
    let s = zone_position_style(
        docking_layout::flexible_layout::Rect::new(150.5, 37.0, 500.0, 800.0),
        10,
        false,
    );
    assert!(s.contains("left: 150.5px"));
    assert!(s.contains("top: 37px"));
    assert!(s.contains("width: 500px"));
    assert!(s.contains("height: 800px"));
    assert!(s.contains("z-index: 10"));
}
