//! Rendered layout calculation for flexible docking.

use dioxus::prelude::{ReadableExt, WritableExt};

const MENU_BAR_HEIGHT_PX: f32 = 28.0;
const VIEWPORT_ORIGIN_PX: f32 = 0.0;

struct ViewportSize {
    width: f32,
    height: f32,
}

impl super::FlexibleDockingService {
    /// Update the rendered layout for a given viewport size.
    pub fn update_rendered_layout(&mut self, viewport_width: f32, viewport_height: f32) {
        tracing::debug!(
            "update_rendered_layout called with viewport: {}x{}",
            viewport_width,
            viewport_height
        );

        let layout_tree = self.adapter.read().get_layout_tree();
        let rendered = layout_for_viewport(
            &layout_tree,
            ViewportSize {
                width: viewport_width,
                height: viewport_height,
            },
        );

        trace_rendered_layout(&rendered);
        self.rendered_layout.set(Some(rendered));
        tracing::debug!("rendered_layout signal updated");
    }
}

fn layout_for_viewport(
    layout_tree: &docking_layout::flexible_layout::LayoutTree,
    viewport: ViewportSize,
) -> docking_layout::flexible_layout::RenderedLayout {
    debug_assert!(viewport.width.is_finite());
    debug_assert!(viewport.height.is_finite());

    let renderer = docking_layout::flexible_layout::LayoutRenderer::new(layout_tree);
    let rect = docking_layout::flexible_layout::Rect::new(
        VIEWPORT_ORIGIN_PX,
        VIEWPORT_ORIGIN_PX,
        viewport.width,
        viewport.height - MENU_BAR_HEIGHT_PX,
    );
    renderer.render(rect)
}

fn trace_rendered_layout(rendered: &docking_layout::flexible_layout::RenderedLayout) {
    debug_assert!(rendered.zone_rects.len() <= rendered.zone_rects.capacity());
    debug_assert!(rendered.split_handles.len() <= rendered.split_handles.capacity());

    tracing::debug!(
        "Updated rendered layout with {} zones and {} split handles",
        rendered.zone_rects.len(),
        rendered.split_handles.len()
    );
    for (zone_id, rect) in &rendered.zone_rects {
        tracing::trace!(
            "  Zone {}: x={:.0}, y={:.0}, w={:.0}, h={:.0}",
            zone_id.0,
            rect.x,
            rect.y,
            rect.width,
            rect.height
        );
    }
    for handle in &rendered.split_handles {
        tracing::trace!(
            "  Split {}: x={:.0}, y={:.0}, w={:.0}, h={:.0}, dir={:?}",
            handle.id.0,
            handle.rect.x,
            handle.rect.y,
            handle.rect.width,
            handle.rect.height,
            handle.direction
        );
    }
}
