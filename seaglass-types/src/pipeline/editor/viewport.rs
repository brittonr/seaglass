//! Pan/zoom viewport for the pipeline editor canvas.
//!
//! Maps between screen coordinates (visible canvas area in pixels) and canvas
//! coordinates (infinite space where nodes live). Used for scrolling, zooming,
//! and converting mouse clicks to node/port positions.
//!
//! Ported from `rat-canvas/src/lib.rs` (subwayrat) with f32 coordinates for
//! sub-pixel web rendering.

use serde::{Deserialize, Serialize};

/// Minimum zoom level (zoomed out).
pub const MIN_ZOOM: f32 = 0.25;

/// Maximum zoom level (zoomed in).
pub const MAX_ZOOM: f32 = 4.0;

/// Zoom step for zoom in/out operations.
pub const ZOOM_STEP: f32 = 0.25;

// Compile-time assertions for zoom constants.
const _: () = assert!(MIN_ZOOM > 0.0, "MIN_ZOOM must be positive");
const _: () = assert!(ZOOM_STEP > 0.0, "ZOOM_STEP must be positive");

/// Viewport — what part of the canvas is visible.
///
/// Maps between screen coordinates (f32, visible browser area) and canvas
/// coordinates (f32, infinite space). Tracks pan position (offset), dimensions
/// (viewport size), and zoom level.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EditorViewport {
    /// Canvas X offset (pan position).
    pub offset_x: f32,
    /// Canvas Y offset (pan position).
    pub offset_y: f32,
    /// Screen width in pixels.
    pub width: f32,
    /// Screen height in pixels.
    pub height: f32,
    /// Zoom level: 1.0 = normal, 2.0 = zoomed in, 0.5 = zoomed out.
    pub zoom: f32,
}

impl EditorViewport {
    /// Create a new viewport with the given dimensions.
    ///
    /// Starts at offset (0, 0) with zoom 1.0.
    pub fn new(width: f32, height: f32) -> Self {
        debug_assert!(width > 0.0, "viewport width must be positive");
        debug_assert!(height > 0.0, "viewport height must be positive");

        Self {
            offset_x: 0.0,
            offset_y: 0.0,
            width,
            height,
            zoom: 1.0,
        }
    }

    /// Convert screen coordinates to canvas coordinates.
    ///
    /// At zoom > 1.0, screen coordinates map to smaller canvas areas.
    /// At zoom < 1.0, screen coordinates map to larger canvas areas.
    pub fn screen_to_canvas(&self, screen_x: f32, screen_y: f32) -> (f32, f32) {
        debug_assert!(self.zoom > 0.0, "zoom must be positive");

        let canvas_x = screen_x / self.zoom + self.offset_x;
        let canvas_y = screen_y / self.zoom + self.offset_y;
        (canvas_x, canvas_y)
    }

    /// Convert canvas coordinates to screen coordinates.
    ///
    /// Returns `None` if the canvas position is outside the visible viewport.
    pub fn canvas_to_screen(&self, canvas_x: f32, canvas_y: f32) -> Option<(f32, f32)> {
        debug_assert!(self.zoom > 0.0, "zoom must be positive");

        let screen_x = (canvas_x - self.offset_x) * self.zoom;
        let screen_y = (canvas_y - self.offset_y) * self.zoom;

        let is_before_visible_area = screen_x < 0.0 || screen_y < 0.0;
        if is_before_visible_area {
            return None;
        }

        let is_after_visible_area = screen_x >= self.width || screen_y >= self.height;
        if is_after_visible_area {
            return None;
        }

        Some((screen_x, screen_y))
    }

    /// Pan the viewport by the given delta in canvas units.
    pub fn pan(&mut self, dx: f32, dy: f32) {
        self.offset_x += dx;
        self.offset_y += dy;
    }

    /// Zoom in by one step, clamped to MAX_ZOOM.
    pub fn zoom_in(&mut self) {
        self.zoom = (self.zoom + ZOOM_STEP).min(MAX_ZOOM);
    }

    /// Zoom out by one step, clamped to MIN_ZOOM.
    pub fn zoom_out(&mut self) {
        self.zoom = (self.zoom - ZOOM_STEP).max(MIN_ZOOM);
    }

    /// Zoom to a specific level around a focal point (screen coordinates).
    ///
    /// The canvas point under the focal position stays fixed after the zoom.
    /// This is for scroll-wheel zoom centered on the cursor.
    pub fn zoom_to(&mut self, level: f32, focal_x: f32, focal_y: f32) {
        let clamped_level = level.clamp(MIN_ZOOM, MAX_ZOOM);

        // Canvas point under the focal position before zoom.
        let (canvas_x, canvas_y) = self.screen_to_canvas(focal_x, focal_y);

        self.zoom = clamped_level;

        // Recalculate offset so the same canvas point maps to the same screen position.
        self.offset_x = canvas_x - focal_x / self.zoom;
        self.offset_y = canvas_y - focal_y / self.zoom;
    }

    /// Reset zoom to 1.0 (100%).
    pub fn reset_zoom(&mut self) {
        self.zoom = 1.0;
    }

    /// Resize the viewport when container dimensions change.
    ///
    /// Preserves offset and zoom level.
    pub fn resize(&mut self, width: f32, height: f32) {
        self.width = width;
        self.height = height;
    }

    /// Get the visible canvas area size (accounts for zoom).
    ///
    /// At zoom > 1.0, fewer canvas units are visible.
    /// At zoom < 1.0, more canvas units are visible.
    pub fn visible_canvas_size(&self) -> (f32, f32) {
        debug_assert!(self.zoom > 0.0, "zoom must be positive");

        let visible_width = self.width / self.zoom;
        let visible_height = self.height / self.zoom;
        (visible_width, visible_height)
    }

    /// Check if a canvas-space rectangle is at least partially visible.
    pub fn is_visible(&self, x: f32, y: f32, w: f32, h: f32) -> bool {
        let (vw, vh) = self.visible_canvas_size();
        let vx = self.offset_x;
        let vy = self.offset_y;

        // Rectangle intersection test.
        x + w > vx && x < vx + vw && y + h > vy && y < vy + vh
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------
