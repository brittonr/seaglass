//! Visual two-column mapping editor with SVG connection lines.
//!
//! Imperative shell: Dioxus component that renders source/target columns
//! and delegates layout computation to the viewmodel (pure functions).
//! Component-pure: all platform I/O lives in services.

mod bar;
mod lines;
mod model;
mod side;

use dioxus::prelude::*;

const MAX_COLUMNS: usize = 200;
const ROW_HEIGHT_PX: f64 = 32.0;

/// Visual field-to-field mapping editor.
#[component]
pub fn VisualMappingEditor(
    source_columns: Vec<String>,
    target_columns: Vec<String>,
    initial_mappings: Vec<(String, String)>,
    on_mapping_change: EventHandler<Vec<(String, String)>>,
) -> Element {
    let selected_source: Signal<Option<String>> = use_signal(|| None);
    let mut mappings: Signal<Vec<(String, String)>> = use_signal(move || initial_mappings.clone());

    let current_mappings = mappings.read().clone();
    let src_cols: Vec<String> = source_columns.iter().take(MAX_COLUMNS).cloned().collect();
    let tgt_cols: Vec<String> = target_columns.iter().take(MAX_COLUMNS).cloned().collect();
    let layout = seaglass_viewmodel::display::mapping_display::compute_canvas_layout(
        &src_cols,
        &tgt_cols,
        &current_mappings,
        ROW_HEIGHT_PX,
    );
    let lines = seaglass_viewmodel::display::mapping_display::compute_connection_lines(
        &layout,
        &current_mappings,
    );
    let coverage_text = model::coverage_text(&src_cols, &tgt_cols, &current_mappings);
    let svg_height = layout.canvas_height;

    rsx! {
        div {
            class: "visual-mapping-editor",
            "data-testid": "mapping-canvas",
            bar::MappingToolbar {
                coverage_text,
                selected_source: selected_source.read().clone(),
                on_auto_map: {
                    let src = src_cols.clone();
                    let tgt = tgt_cols.clone();
                    move |_| {
                        let current = mappings.read().clone();
                        let new_matches = seaglass_viewmodel::display::mapping_display::auto_match_columns(
                            &src,
                            &tgt,
                            &current,
                        );
                        if !new_matches.is_empty() {
                            let mut combined = current;
                            combined.extend(new_matches);
                            mappings.set(combined.clone());
                            on_mapping_change.call(combined);
                        }
                    }
                },
            }
            div {
                class: "mapping-canvas-body",
                style: "position: relative; display: flex; min-height: {svg_height}px;",
                side::SourceColumn {
                    fields: layout.source_positions.clone(),
                    selected_source,
                }
                lines::ConnectionSvg {
                    lines: lines.clone(),
                    canvas_width: layout.canvas_width,
                    svg_height,
                    mappings,
                    on_mapping_change,
                }
                side::TargetColumn {
                    fields: layout.target_positions.clone(),
                    selected_source,
                    mappings,
                    on_mapping_change,
                }
            }
        }
    }
}
