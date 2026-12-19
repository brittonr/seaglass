//! Pure Unicode/ANSI box-drawn frame renderer for `seaglass-cli tui`.

use super::state::TuiExplorerState;

const MAX_CELL_DISPLAY_WIDTH: usize = 22;
const MIN_COL_DISPLAY_WIDTH: usize = 6;
const ANSI_BOLD: &str = "\x1b[1m";
const ANSI_REVERSE: &str = "\x1b[7m";
const ANSI_DIM: &str = "\x1b[2m";
const ANSI_RESET: &str = "\x1b[0m";

/// Functional core: render a deterministic Unicode/ANSI frame for the current explorer state.
pub fn render_frame(state: &TuiExplorerState, ansi_enabled: bool) -> String {
    let mut out = String::new();
    render_header(&mut out, state, ansi_enabled);
    render_table_grid(&mut out, state, ansi_enabled);
    if state.show_stats {
        super::overlays::render_stats_overlay(&mut out, state);
    }
    if state.show_diagnostics {
        super::overlays::render_diagnostic_inspector(&mut out, state);
    }
    if state.show_help {
        super::overlays::render_help_overlay(&mut out);
    }
    render_footer(&mut out, state, ansi_enabled);
    out
}

fn render_header(out: &mut String, state: &TuiExplorerState, ansi: bool) {
    let filter_badge = match &state.filter_expr {
        Some(expr) => format!(" | filter: /{expr}"),
        None => String::new(),
    };
    let line = format!(
        " Seaglass TUI | {} [{}] | rows {}/{} (loaded {}) | cols {} | diags {}{} ",
        state.source_label,
        state.format_label,
        state.filtered_row_indices.len(),
        state.table.total_rows,
        state.table.rows.len(),
        state.table.column_names.len(),
        state.diagnostics.len(),
        filter_badge,
    );
    if ansi {
        out.push_str(ANSI_BOLD);
        out.push_str(&line);
        out.push_str(ANSI_RESET);
    } else {
        out.push_str(&line);
    }
    out.push('\n');
}

fn render_table_grid(out: &mut String, state: &TuiExplorerState, ansi: bool) {
    let total_cols = state.table.column_names.len();
    if total_cols == 0 {
        out.push_str("┌──────────────────────────┐\n");
        out.push_str("│ (empty table: 0 columns) │\n");
        out.push_str("└──────────────────────────┘\n");
        return;
    }
    let col_end = state
        .col_offset
        .saturating_add(state.viewport_cols)
        .min(total_cols);
    let visible_cols: Vec<usize> = (state.col_offset..col_end).collect();
    let row_end = state
        .row_offset
        .saturating_add(state.viewport_rows)
        .min(state.filtered_row_indices.len());
    let visible_rows: Vec<(usize, usize)> = (state.row_offset..row_end)
        .filter_map(|view_idx| {
            state
                .filtered_row_indices
                .get(view_idx)
                .map(|src_idx| (view_idx, *src_idx))
        })
        .collect();

    let widths = compute_column_widths(state, &visible_cols, &visible_rows);
    let mut all_widths = Vec::with_capacity(widths.len() + 1);
    all_widths.push(5); // `#` row index column
    all_widths.extend_from_slice(&widths);

    out.push_str(&box_border('┌', '┬', '┐', &all_widths));
    render_header_row(out, state, &visible_cols, &widths, ansi);
    out.push_str(&box_border('├', '┼', '┤', &all_widths));

    if visible_rows.is_empty() {
        let inner = all_widths
            .iter()
            .fold(0usize, |acc, w| acc.saturating_add(*w).saturating_add(3))
            .saturating_sub(1);
        out.push_str(&format!(
            "│{:<width$}│\n",
            " (no matching rows)",
            width = inner
        ));
    } else {
        for (view_idx, src_idx) in &visible_rows {
            render_data_row(
                out,
                state,
                *view_idx,
                *src_idx,
                &visible_cols,
                &widths,
                ansi,
            );
        }
    }
    out.push_str(&box_border('└', '┴', '┘', &all_widths));
}

fn render_header_row(
    out: &mut String,
    state: &TuiExplorerState,
    visible_cols: &[usize],
    widths: &[usize],
    ansi: bool,
) {
    out.push_str("│ ");
    out.push_str(&pad_cell("#", 5));
    for (idx, col_idx) in visible_cols.iter().enumerate() {
        out.push_str(" │ ");
        let name = state
            .table
            .column_names
            .get(*col_idx)
            .map(String::as_str)
            .unwrap_or("");
        let dtype = state
            .table
            .column_types
            .get(*col_idx)
            .map(String::as_str)
            .unwrap_or("");
        let label = if dtype.is_empty() {
            name.to_string()
        } else {
            format!("{name}:{dtype}")
        };
        let cell = pad_cell(&label, widths[idx]);
        if ansi && *col_idx == state.selected_col {
            out.push_str(ANSI_BOLD);
            out.push_str(&cell);
            out.push_str(ANSI_RESET);
        } else {
            out.push_str(&cell);
        }
    }
    out.push_str(" │\n");
}

fn render_data_row(
    out: &mut String,
    state: &TuiExplorerState,
    view_idx: usize,
    src_idx: usize,
    visible_cols: &[usize],
    widths: &[usize],
    ansi: bool,
) {
    let row_marker = if view_idx == state.selected_row {
        format!(">{src_idx}")
    } else {
        format!(" {src_idx}")
    };
    out.push_str("│ ");
    out.push_str(&pad_cell(&row_marker, 5));
    let row = state.table.rows.get(src_idx);
    for (idx, col_idx) in visible_cols.iter().enumerate() {
        out.push_str(" │ ");
        let raw = row
            .and_then(|cells| cells.get(*col_idx))
            .map(String::as_str)
            .unwrap_or("");
        let is_selected = view_idx == state.selected_row && *col_idx == state.selected_col;
        let cell = pad_cell(raw, widths[idx]);
        if ansi && is_selected {
            out.push_str(ANSI_REVERSE);
            out.push_str(&cell);
            out.push_str(ANSI_RESET);
        } else {
            out.push_str(&cell);
        }
    }
    out.push_str(" │\n");
}

fn render_footer(out: &mut String, state: &TuiExplorerState, ansi: bool) {
    let col_name = state
        .table
        .column_names
        .get(state.selected_col)
        .map(String::as_str)
        .unwrap_or("-");
    let footer = format!(
        " cursor=({}, {}) | [j/k row] [h/l col] [/filter] [c clear] [s stats:{}] [d diag:{}] [? help] [q quit] ",
        state.selected_row,
        col_name,
        on_off(state.show_stats),
        on_off(state.show_diagnostics),
    );
    if ansi {
        out.push_str(ANSI_DIM);
        out.push_str(&footer);
        out.push_str(ANSI_RESET);
    } else {
        out.push_str(&footer);
    }
    out.push('\n');
}

fn compute_column_widths(
    state: &TuiExplorerState,
    visible_cols: &[usize],
    visible_rows: &[(usize, usize)],
) -> Vec<usize> {
    let mut widths = Vec::with_capacity(visible_cols.len());
    for col_idx in visible_cols {
        let name_len = state
            .table
            .column_names
            .get(*col_idx)
            .map(|s| s.chars().count())
            .unwrap_or(0);
        let dtype_len = state
            .table
            .column_types
            .get(*col_idx)
            .map(|s| s.chars().count().saturating_add(1))
            .unwrap_or(0);
        let mut width = name_len
            .saturating_add(dtype_len)
            .max(MIN_COL_DISPLAY_WIDTH);
        for (_, src_idx) in visible_rows {
            if let Some(cell) = state
                .table
                .rows
                .get(*src_idx)
                .and_then(|row| row.get(*col_idx))
            {
                width = width.max(cell.chars().count());
            }
        }
        widths.push(width.min(MAX_CELL_DISPLAY_WIDTH));
    }
    widths
}

fn box_border(left: char, mid: char, right: char, widths: &[usize]) -> String {
    let mut line = String::new();
    line.push(left);
    for (idx, width) in widths.iter().enumerate() {
        if idx > 0 {
            line.push(mid);
        }
        for _ in 0..width.saturating_add(2) {
            line.push('─');
        }
    }
    line.push(right);
    line.push('\n');
    line
}

fn pad_cell(raw: &str, width: usize) -> String {
    let clean: String = raw
        .chars()
        .map(|ch| if ch.is_control() { ' ' } else { ch })
        .collect();
    let count = clean.chars().count();
    if count <= width {
        let mut padded = clean;
        for _ in 0..width.saturating_sub(count) {
            padded.push(' ');
        }
        padded
    } else if width <= 1 {
        clean.chars().take(width).collect()
    } else {
        let mut truncated: String = clean.chars().take(width.saturating_sub(1)).collect();
        truncated.push('…');
        truncated
    }
}

const fn on_off(flag: bool) -> &'static str {
    if flag {
        "on"
    } else {
        "off"
    }
}
