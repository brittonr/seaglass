//! Pure column width calculation and box-drawing helpers for `seaglass-cli tui`.

const MAX_CELL_DISPLAY_WIDTH: usize = 22;
const MIN_COL_DISPLAY_WIDTH: usize = 6;

/// Box-drawing glyph tuple for one horizontal table rule.
pub(super) struct BorderGlyphs {
    pub(super) left: char,
    pub(super) mid: char,
    pub(super) right: char,
}

pub(super) fn compute_column_widths(
    state: &super::state::TuiExplorerState,
    visible_cols: &[usize],
    visible_rows: &[(usize, usize)],
) -> Vec<usize> {
    debug_assert!(MAX_CELL_DISPLAY_WIDTH >= MIN_COL_DISPLAY_WIDTH);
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
    debug_assert_eq!(widths.len(), visible_cols.len());
    widths
}

pub(super) fn box_border(glyphs: BorderGlyphs, widths: &[usize]) -> String {
    let mut line = String::new();
    line.push(glyphs.left);
    for (idx, width) in widths.iter().enumerate() {
        if idx > 0 {
            line.push(glyphs.mid);
        }
        for _ in 0..width.saturating_add(2) {
            line.push('─');
        }
    }
    line.push(glyphs.right);
    line.push('\n');
    line
}

pub(super) fn pad_cell(raw: &str, width: usize) -> String {
    debug_assert!(width <= MAX_CELL_DISPLAY_WIDTH);
    let clean: String = raw
        .chars()
        .map(|ch| if ch.is_control() { ' ' } else { ch })
        .collect();
    let count = clean.chars().count();
    let result = if count <= width {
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
    };
    debug_assert_eq!(result.chars().count(), width);
    result
}

pub(super) const fn on_off(flag: bool) -> &'static str {
    if flag {
        "on"
    } else {
        "off"
    }
}
