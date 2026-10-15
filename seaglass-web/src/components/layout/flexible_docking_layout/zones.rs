//! Zone rendering components and content mapping
//!
//! This module provides:
//! - Re-exports of generic zone components from seaglass-ui
//! - Helper functions for zone hit detection
//!
//! ## Migration Note
//!
//! The concrete `FlexibleZone` and `FlexibleZoneWithContent` components have been
//! migrated to the generic trait-based `Zone<S, F>` and `ZoneWithContent<S, F>` in
//! seaglass-ui. The main layout now uses these generic components directly.
//!
//! For backwards compatibility, old code can continue to import from this module.

use docking_layout::flexible_layout::{NodeId, Rect, RenderedLayout};
use seaglass_constants::dimensions;

#[derive(Clone, Copy)]
pub struct ZonePoint {
    pub x: f32,
    pub y: f32,
}

/// Helper to find zone at point for drag operations
pub fn find_zone_at_point(layout: &RenderedLayout, point: ZonePoint) -> Option<NodeId> {
    debug_assert!(point.x.is_finite());
    debug_assert!(point.y.is_finite());

    for (zone_id, rect) in &layout.zone_rects {
        if point_inside_rect(point, *rect) {
            return Some(zone_id.clone());
        }
    }

    let menu_h = dimensions::PANEL_HEADER_HEIGHT_VALUE as f32;
    let adjusted = ZonePoint {
        x: point.x,
        y: point.y - menu_h,
    };

    for (zone_id, rect) in &layout.zone_rects {
        if point_inside_rect(adjusted, *rect) {
            return Some(zone_id.clone());
        }
    }

    None
}

fn point_inside_rect(point: ZonePoint, rect: Rect) -> bool {
    debug_assert!(rect.width >= 0.0);
    debug_assert!(rect.height >= 0.0);

    let is_after_left = point.x >= rect.x;
    let is_before_right = point.x <= rect.x + rect.width;
    let is_after_top = point.y >= rect.y;
    let is_before_bottom = point.y <= rect.y + rect.height;

    if !is_after_left {
        return false;
    }
    if !is_before_right {
        return false;
    }
    if !is_after_top {
        return false;
    }
    is_before_bottom
}
