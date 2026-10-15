//! SVG connection-line shell for visual mapping canvas.

use dioxus::prelude::*;

type ConnectionLine = seaglass_viewmodel::display::mapping_display::ConnectionLine;

#[component]
pub(super) fn ConnectionSvg(
    lines: Vec<ConnectionLine>,
    canvas_width: f64,
    svg_height: f64,
    mut mappings: Signal<Vec<(String, String)>>,
    on_mapping_change: EventHandler<Vec<(String, String)>>,
) -> Element {
    rsx! {
        svg {
            class: "mapping-svg-overlay",
            style: "position: absolute; left: 0; top: 24px; width: 100%; pointer-events: none;",
            height: "{svg_height}",
            view_box: "0 0 {canvas_width} {svg_height}",
            preserve_aspect_ratio: "none",
            for line in lines.iter() {
                {
                    let src_name = line.source.clone();
                    let tgt_name = line.target.clone();
                    let test_id = format!("mapping-connection-{}-{}", src_name, tgt_name);

                    rsx! {
                        path {
                            key: "conn-{src_name}-{tgt_name}",
                            class: "mapping-connection-line",
                            "data-testid": "{test_id}",
                            d: "{line.path_data}",
                            stroke: "var(--color-accent-primary, #1a3b73)",
                            stroke_width: "2",
                            fill: "none",
                            style: "pointer-events: stroke; cursor: pointer;",
                            onclick: {
                                let src = src_name.clone();
                                let tgt = tgt_name.clone();
                                move |_| {
                                    let mut current = mappings.read().clone();
                                    current.retain(|(source, target)| !(source == &src && target == &tgt));
                                    mappings.set(current.clone());
                                    on_mapping_change.call(current);
                                }
                            },
                        }
                    }
                }
            }
        }
    }
}
