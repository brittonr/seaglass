//! Shared Type Definitions for Layout System
//!
//! Contains common types used across layout components.

use dioxus::prelude::*;

/// Props for the main FlexibleDockingLayout component
#[derive(Props, Clone, PartialEq, Default)]
pub struct FlexibleDockingLayoutProps {
    /// Additional CSS classes for the layout container
    #[props(default)]
    pub class: String,

    /// Inline styles for the layout container
    #[props(default)]
    pub style: String,

    /// Additional CSS classes for zone containers
    #[props(default)]
    pub zone_class: String,

    /// Additional CSS classes for zone content areas
    #[props(default)]
    pub content_class: String,
}

/// State for menu dropdown overlays
#[derive(Debug, Clone, PartialEq)]
pub struct MenuDropdownState {
    /// ID of the menu that is open
    pub menu_id: String,

    /// Position of the dropdown (x, y)
    pub position: (f32, f32),

    /// Width of the dropdown
    pub width: f32,
}

impl MenuDropdownState {
    /// Create a new menu dropdown state
    pub fn new(menu_id: impl Into<String>, position: (f32, f32), width: f32) -> Self {
        Self {
            menu_id: menu_id.into(),
            position,
            width,
        }
    }
}

/// Zone rendering data (pre-computed for efficient rendering)
#[derive(Clone, Debug)]
pub struct ZoneRenderData {
    /// Zone's unique identifier (NodeId converted to string)
    pub zone_id: String,

    /// Zone's legacy name for backward compatibility
    pub legacy_name: String,

    /// Position and size rectangle
    pub rect: LayoutRect,

    /// Whether this zone is currently hovered
    pub is_hovered: bool,

    /// Whether a resize operation is in progress
    pub is_resizing: bool,
}

/// A simple rectangle for layout calculations
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LayoutRect {
    /// X position (pixels from left)
    pub x: f32,

    /// Y position (pixels from top)
    pub y: f32,

    /// Width in pixels
    pub width: f32,

    /// Height in pixels
    pub height: f32,
}

impl LayoutRect {
    /// Create a new rectangle
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Check if a point is inside the rectangle
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x <= self.x + self.width && y >= self.y && y <= self.y + self.height
    }

    /// Get the center point
    pub fn center(&self) -> (f32, f32) {
        (self.x + self.width / 2.0, self.y + self.height / 2.0)
    }

    /// Get the area
    pub fn area(&self) -> f32 {
        self.width * self.height
    }
}

impl From<docking_layout::flexible_layout::Rect> for LayoutRect {
    fn from(rect: docking_layout::flexible_layout::Rect) -> Self {
        Self {
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: rect.height,
        }
    }
}

/// Split handle render data
#[derive(Clone, Debug)]
pub struct SplitHandleData {
    /// Handle's unique identifier
    pub id: String,

    /// Position and size
    pub rect: LayoutRect,

    /// Direction of the split (horizontal or vertical)
    pub direction: SplitDirection,

    /// Whether this handle is currently being dragged
    pub is_active: bool,
}

/// Direction of a split
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitDirection {
    /// Horizontal split (children are arranged left to right)
    Horizontal,

    /// Vertical split (children are arranged top to bottom)
    Vertical,
}

impl From<docking_layout::flexible_layout::SplitDirection> for SplitDirection {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "the standard From trait method cannot be declared const"
        )
    )]
    fn from(dir: docking_layout::flexible_layout::SplitDirection) -> Self {
        match dir {
            docking_layout::flexible_layout::SplitDirection::Horizontal => {
                SplitDirection::Horizontal
            }
            docking_layout::flexible_layout::SplitDirection::Vertical => SplitDirection::Vertical,
        }
    }
}

impl From<SplitDirection> for docking_layout::flexible_layout::SplitDirection {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "the standard From trait method cannot be declared const"
        )
    )]
    fn from(dir: SplitDirection) -> Self {
        match dir {
            SplitDirection::Horizontal => {
                docking_layout::flexible_layout::SplitDirection::Horizontal
            }
            SplitDirection::Vertical => docking_layout::flexible_layout::SplitDirection::Vertical,
        }
    }
}
