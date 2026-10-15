//! Tree visualization section component.
//!
//! Why a separate module: Wraps the tree visualization with its section
//! header and container styling, keeping the orchestrator cleaner.

use dioxus::prelude::*;
use docking_layout::flexible_layout::LayoutTree;

use super::tree_visualization::LayoutTreeViz;

/// Tree visualization section with header and container.
#[component]
pub fn TreeSection(layout_tree: LayoutTree, selected_zone: Signal<Option<String>>) -> Element {
    rsx! {
        div {
            class: "layout-tree-section",
            "data-testid": "tree-section",
            h4 { "Current Layout Structure" }
            div {
                class: "layout-tree-viz",
                LayoutTreeViz {
                    node: layout_tree.root().clone(),
                    selected_zone: selected_zone,
                    on_select: move |zone_id| {
                        selected_zone.set(Some(zone_id));
                    }
                }
            }
        }
    }
}
