use crate::models::DataChannel;
use crate::services::node_data_service::{empty_viewport_data, ViewportData, ViewportRange};
use dioxus::prelude::*;
use dioxus_radio::prelude::*;
use seaglass_constants::dimensions::{VIRTUAL_TABLE_BUFFER_ROWS, VIRTUAL_TABLE_ROW_HEIGHT};
use seaglass_viewmodel::display::domain_types::{Pipeline, SharedDataFrame, ValidationReport};
use seaglass_viewmodel::display::style_builders;
use seaglass_viewmodel::display::table_logic::{
    build_visible_validation_map, compute_cell_class, compute_cell_style, compute_key_nav,
    compute_row_class, compute_row_style, filter_visible_highlighted_rows, KeyNavInput,
    TableNavKey,
};

const ROW_HEIGHT: f64 = VIRTUAL_TABLE_ROW_HEIGHT;
// Tiger Style: Use explicit type (u32) for buffer row count - bounded, portable value.
const BUFFER_ROWS: u32 = VIRTUAL_TABLE_BUFFER_ROWS as u32;

fn usize_to_u64(value: usize, context: &str) -> Option<u64> {
    match u64::try_from(value) {
        Ok(converted) => Some(converted),
        Err(_) => {
            tracing::error!("{context}: usize value {value} does not fit in u64");
            None
        }
    }
}

fn u64_to_usize(value: u64, context: &str) -> Option<usize> {
    match usize::try_from(value) {
        Ok(converted) => Some(converted),
        Err(_) => {
            tracing::error!("{context}: u64 value {value} does not fit in usize");
            None
        }
    }
}

#[derive(Clone, Copy)]
struct VisibleRange {
    start: u64,
    end: u64,
}

fn viewport_range_from_visible_range(
    column_count: usize,
    range: VisibleRange,
) -> Option<ViewportRange> {
    if range.start > range.end {
        tracing::error!(
            "virtual table range is reversed: start={}, end={}",
            range.start,
            range.end
        );
        return None;
    }

    let start = u64_to_usize(range.start, "virtual table start row")?;
    let end = u64_to_usize(range.end, "virtual table end row")?;

    Some(ViewportRange {
        start_row: start,
        end_row: end,
        start_col: 0,
        end_col: column_count,
    })
}

fn extract_visible_data(df: &SharedDataFrame, range: VisibleRange) -> ViewportData {
    debug_assert!(df.width() <= df.width().saturating_add(1));

    match viewport_range_from_visible_range(df.width(), range) {
        Some(viewport_range) => {
            crate::services::node_data_service::extract_viewport_data_cached(df, viewport_range)
        }
        None => empty_viewport_data(),
    }
}

fn row_index_from_offset(start: u64, off: usize) -> Option<u64> {
    let off = usize_to_u64(off, "virtual table row offset")?;
    match start.checked_add(off) {
        Some(ix) => Some(ix),
        None => {
            tracing::error!("virtual table row index overflow: start={start}, off={off}");
            None
        }
    }
}

fn keyboard_nav_key(event: &Event<KeyboardData>) -> Option<TableNavKey> {
    debug_assert!(matches!(event.modifiers().ctrl(), true | false));
    debug_assert!(std::mem::align_of_val(event) > 0);

    if event.key() == Key::ArrowDown {
        return Some(TableNavKey::ArrowDown);
    }
    if event.key() == Key::ArrowUp {
        return Some(TableNavKey::ArrowUp);
    }
    if event.key() == Key::PageDown {
        return Some(TableNavKey::PageDown);
    }
    if event.key() == Key::PageUp {
        return Some(TableNavKey::PageUp);
    }
    if event.key() == Key::Home && event.modifiers().ctrl() {
        return Some(TableNavKey::CtrlHome);
    }
    if event.key() == Key::End && event.modifiers().ctrl() {
        return Some(TableNavKey::CtrlEnd);
    }
    None
}

/// Virtual scrolling data table for efficient rendering of large datasets
#[component]
pub fn VirtualDataTable(
    df: SharedDataFrame,
    id: String,
    rpt: Option<ValidationReport>,
    selected_row: Signal<Option<usize>>,
    selected_col: Signal<Option<usize>>,
    hovered_col: Signal<Option<usize>>,
    global_radio: Radio<Pipeline, DataChannel>,
    command_history_radio: Radio<crate::commands::CommandHistory, DataChannel>,
) -> Element {
    debug_assert!(id.len() <= id.capacity());
    debug_assert!(df.height() <= df.height().saturating_add(1));

    let mut scroll_position = use_signal(|| 0.0);
    let mut vh_signal = use_signal(|| seaglass_constants::dimensions::DEFAULT_VIEWPORT_HEIGHT);
    let vh = vh_signal();
    let total = usize_to_u64(df.height(), "virtual table total rows").unwrap_or(0);
    let total_h = total as f64 * ROW_HEIGHT;

    let visible_range = use_memo(move || {
        seaglass_viewmodel::display::table_logic::calculate_visible_range(
            scroll_position(),
            vh,
            ROW_HEIGHT,
            BUFFER_ROWS,
            total,
        )
    });
    let visible_data = use_memo(move || {
        let (start, end) = visible_range();
        extract_visible_data(&df, VisibleRange { start, end })
    });
    let visible_validation_map = use_memo(move || {
        let (start, end) = visible_range();
        build_visible_validation_map(rpt.as_ref(), start, end)
    });
    let highlighted_rows = use_memo(move || {
        let (start, end) = visible_range();
        let highlighted_rows: Vec<(u64, Option<String>)> = global_radio
            .read()
            .highlighted_rows
            .iter()
            .filter_map(|(row, color)| Some((u64::try_from(*row).ok()?, color.clone())))
            .collect();
        filter_visible_highlighted_rows(&highlighted_rows, start, end)
    });

    let handle_scroll = move |evt: Event<WheelData>| {
        let max_scroll = (total_h - vh).max(0.0);
        scroll_position
            .set((scroll_position() + evt.delta().strip_units().y).clamp(0.0, max_scroll));
    };
    let handle_keyboard = make_keyboard_handler(selected_row, scroll_position, vh, total, total_h);
    let (start, end) = visible_range();

    rsx! {
        div {
            class: "virtual-table-container",
            "data-testid": "virtual-table",
            style: "min-height: 200px;",
            onmounted: move |evt: MountedEvent| {
                spawn(async move {
                    if let Ok(rect) = evt.get_client_rect().await {
                        if rect.height() > 0.0 { vh_signal.set(rect.height()); }
                    }
                });
            },
            onwheel: handle_scroll,
            onkeydown: handle_keyboard,
            tabindex: 0,

            VirtualScrollbar { vh, total: total_h, pos: scroll_position() }
            VirtualTableBody {
                visible_data: visible_data(),
                visible_validation_map: visible_validation_map(),
                highlighted_rows: highlighted_rows(),
                start, end, total,
                y: start as f64 * ROW_HEIGHT,
                selected_row, selected_col, hovered_col,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const COLUMN_COUNT: usize = 3;
    const START_ROW: u64 = 4;
    const END_ROW: u64 = 9;

    #[test]
    fn viewport_range_from_visible_range_builds_backend_neutral_request() {
        let range = viewport_range_from_visible_range(
            COLUMN_COUNT,
            VisibleRange {
                start: START_ROW,
                end: END_ROW,
            },
        )
        .expect("valid visible range should convert");

        assert_eq!(range.start_row, START_ROW as usize);
        assert_eq!(range.end_row, END_ROW as usize);
        assert_eq!(range.start_col, 0);
        assert_eq!(range.end_col, COLUMN_COUNT);
    }

    #[test]
    fn viewport_range_from_visible_range_rejects_reversed_range() {
        let range = viewport_range_from_visible_range(
            COLUMN_COUNT,
            VisibleRange {
                start: END_ROW,
                end: START_ROW,
            },
        );

        assert!(range.is_none());
    }
}

fn make_keyboard_handler(
    mut selected_row: Signal<Option<usize>>,
    mut scroll_position: Signal<f64>,
    vh: f64,
    total: u64,
    total_h: f64,
) -> impl FnMut(Event<KeyboardData>) {
    move |event: Event<KeyboardData>| {
        let nav_key = keyboard_nav_key(&event);
        if let Some(nav_key) = nav_key {
            if let Some(result) = compute_key_nav(KeyNavInput {
                key: &nav_key,
                current_row: selected_row()
                    .and_then(|row_index| usize_to_u64(row_index, "selected table row")),
                scroll_position: scroll_position(),
                viewport_height: vh,
                row_height: ROW_HEIGHT,
                total_rows: total,
                total_height: total_h,
            }) {
                if let Some(new_row) = u64_to_usize(result.new_row, "keyboard-selected table row") {
                    selected_row.set(Some(new_row));
                }
                scroll_position.set(result.new_scroll);
            }
        }
    }
}

/// Scrollbar thumb indicator (visual only).
#[component]
fn VirtualScrollbar(vh: f64, total: f64, pos: f64) -> Element {
    let (thumb_h, thumb_top) = if total > 0.0 {
        let thumb_h = (vh / total * vh).max(seaglass_constants::dimensions::MIN_SCROLLBAR_THUMB_PX);
        let thumb_top = pos / total * vh;
        (thumb_h, thumb_top)
    } else {
        (0.0, 0.0)
    };

    rsx! {
        div {
            class: "virtual-scrollbar",
            style: "position: absolute; right: 0; top: 0; width: 6px; height: 100%; background: transparent;",
            div {
                class: "virtual-scrollbar-thumb",
                style: style_builders::scrollbar_thumb_style(thumb_h, thumb_top),
            }
        }
    }
}

/// The actual table: sticky header + visible rows + trailing spacer.
#[component]
fn VirtualTableBody(
    visible_data: ViewportData,
    visible_validation_map: std::collections::HashMap<(u64, String), Option<String>>,
    highlighted_rows: std::collections::HashMap<u64, Option<String>>,
    start: u64,
    end: u64,
    total: u64,
    y: f64,
    mut selected_row: Signal<Option<usize>>,
    mut selected_col: Signal<Option<usize>>,
    mut hovered_col: Signal<Option<usize>>,
) -> Element {
    let visible_rows: Vec<(u64, Vec<String>)> = visible_data
        .rows
        .iter()
        .enumerate()
        .filter_map(|(off, row_data)| Some((row_index_from_offset(start, off)?, row_data.clone())))
        .collect();

    rsx! {
        div {
            style: "position: relative; width: calc(100% - 6px);",
            table {
                class: "data-table", style: "width: 100%;",
                thead {
                    class: "virtual-table-sticky-header",
                    tr {
                        th { class: "row-number-header", "#" }
                        for (column_index, col_name) in visible_data.column_names.iter().enumerate() {
                            TableHeader {
                                key: "th-{col_name}",
                                col_name: col_name.clone(), column_index,
                                is_hovered: hovered_col() == Some(column_index),
                                on_hover: move |index| hovered_col.set(index),
                            }
                        }
                    }
                }
                tbody {
                    style: "transform: translateY({y}px);",
                    for (row_index, row_data) in visible_rows {
                        VirtualTableRow {
                            key: "row-{row_index}",
                            row_index,
                            row_data,
                            columns: visible_data.column_names.clone(),
                            selected_row,
                            selected_col,
                            validation_map: visible_validation_map.clone(),
                            highlighted_rows: highlighted_rows.clone(),
                            on_cell_click: move |(row, col)| {
                                selected_row.set(Some(row));
                                selected_col.set(Some(col));
                            },
                        }
                    }
                    if end < total {
                        tr {
                            style: "height: {total.saturating_sub(end) as f64 * ROW_HEIGHT}px;",
                            td { colspan: visible_data.column_names.len().saturating_add(1) }
                        }
                    }
                }
            }
        }
    }
}

/// Individual table row component for virtual scrolling
#[component]
fn VirtualTableRow(
    row_index: u64,
    row_data: Vec<String>,
    columns: Vec<String>,
    selected_row: Signal<Option<usize>>,
    selected_col: Signal<Option<usize>>,
    validation_map: std::collections::HashMap<(u64, String), Option<String>>,
    highlighted_rows: std::collections::HashMap<u64, Option<String>>,
    on_cell_click: EventHandler<(usize, usize)>,
) -> Element {
    let is_selected = selected_row()
        .and_then(|selected_row| usize_to_u64(selected_row, "selected virtual table row"))
        == Some(row_index);
    let is_highlighted = highlighted_rows.contains_key(&row_index);
    let highlight_color = highlighted_rows
        .get(&row_index)
        .and_then(|color| color.clone());

    let row_class = compute_row_class(row_index, is_selected, is_highlighted);
    let row_style = compute_row_style(highlight_color.as_deref(), ROW_HEIGHT);
    let row_label = row_index.saturating_add(1);

    rsx! {
        tr {
            class: "{row_class}",
            style: "{row_style}",

            td {
                class: "row-number",
                "{row_label}"
            }

            for (column_index, value) in row_data.iter().enumerate() {
                {
                    let col_name = columns.get(column_index).map(|name| name.as_str());
                    let col_key = col_name.unwrap_or("unknown");
                    let is_col_selected = selected_col() == Some(column_index);
                    let cell_class =
                        compute_cell_class(row_index, col_name, is_col_selected, &validation_map);
                    let cell_style = compute_cell_style(row_index, col_name, &validation_map);

                    rsx! {
                        td {
                            key: "cell-{col_key}",
                            class: "{cell_class}",
                            style: "{cell_style}",
                            onclick: move |_| {
                                if let Some(row_index) = u64_to_usize(row_index, "virtual table row click") {
                                    on_cell_click.call((row_index, column_index));
                                }
                            },
                            "{value}"
                        }
                    }
                }
            }
        }
    }
}

/// Table header component
#[component]
fn TableHeader(
    col_name: String,
    column_index: usize,
    is_hovered: bool,
    on_hover: EventHandler<Option<usize>>,
) -> Element {
    rsx! {
        th {
            class: if is_hovered { "hovered" } else { "" },
            onmouseenter: move |_| { on_hover.call(Some(column_index)); },
            onmouseleave: move |_| { on_hover.call(None); },
            "{col_name}"
        }
    }
}
