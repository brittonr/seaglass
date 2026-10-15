//! Background pattern component for the flow view
//!
//! Imperative shell: Dioxus component that renders the SVG grid background.

use crate::flow::state::VisualGraphState;
use crate::flow::types::constants::GRID_SIZE;
use dioxus::prelude::*;

// Background grid dimensions (in pixels)
const BACKGROUND_GRID_HALF_SIZE: i32 = 5_000;
const BACKGROUND_GRID_FULL_SIZE: i32 = 10_000;

/// Background pattern component with enhanced grid
#[component]
pub fn BackgroundPattern(visual_state: VisualGraphState) -> Element {
    debug_assert!(visual_state.zoom.is_finite());
    debug_assert!(visual_state.zoom > 0.0);

    // Calculate grid offset based on pan to create moving grid effect
    let gx = visual_state.pan_x % (GRID_SIZE * visual_state.zoom);
    let gy = visual_state.pan_y % (GRID_SIZE * visual_state.zoom);
    let cell = GRID_SIZE * visual_state.zoom;
    let dot_radius = 1.0 / visual_state.zoom;
    let dot_opacity = (0.5 * visual_state.zoom).min(0.8);

    rsx! {
        defs {
            pattern {
                id: "dot-pattern",
                x: "{gx}",
                y: "{gy}",
                width: "{cell}",
                height: "{cell}",
                pattern_units: "userSpaceOnUse",
                circle {
                    cx: "2",
                    cy: "2",
                    r: "{dot_radius}",
                    fill: "var(--color-border)",
                    opacity: "{dot_opacity}",
                }
            }
        }
        rect {
            x: "{-BACKGROUND_GRID_HALF_SIZE}",
            y: "{-BACKGROUND_GRID_HALF_SIZE}",
            width: "{BACKGROUND_GRID_FULL_SIZE}",
            height: "{BACKGROUND_GRID_FULL_SIZE}",
            fill: "url(#dot-pattern)",
        }
    }
}
