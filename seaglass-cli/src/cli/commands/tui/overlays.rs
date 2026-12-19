//! Pure overlay renderers (column stats, cell diagnostic inspector, help) for `seaglass-cli tui`.

use super::state::TuiExplorerState;

/// Render the column profile statistics overlay for the currently selected column.
pub fn render_stats_overlay(out: &mut String, state: &TuiExplorerState) {
    debug_assert_ne!(state.format_label, "");
    out.push_str("┌─ Column Stats Overlay ────────────────────────────────────────────────────┐\n");
    if let Some(profile) = state.selected_column_profile() {
        out.push_str(&format!(
            "│ column: {} ({}) | rows: {} | nulls: {} ({:.1}%) | unique: {}\n",
            profile.column_name,
            profile.dtype,
            profile.row_count,
            profile.null_count,
            profile.null_pct,
            profile.unique_count,
        ));
        out.push_str(&format!(
            "│ min: {} | max: {} | mean: {} | top: {} (x{})\n",
            profile.min.as_deref().unwrap_or("-"),
            profile.max.as_deref().unwrap_or("-"),
            profile
                .mean
                .map(|m| format!("{m:.3}"))
                .unwrap_or_else(|| "-".to_string()),
            profile.top_value.as_deref().unwrap_or("-"),
            profile.top_freq,
        ));
    } else {
        out.push_str("│ (no column profile available)\n");
    }
    out.push_str("└───────────────────────────────────────────────────────────────────────────┘\n");
    debug_assert_ne!(out.len(), 0);
}

/// Render the cell-pinned diagnostic inspector for the active cursor cell.
pub fn render_diagnostic_inspector(out: &mut String, state: &TuiExplorerState) {
    debug_assert_ne!(state.format_label, "");
    out.push_str("┌─ Cell Diagnostic Inspector ───────────────────────────────────────────────┐\n");
    let col_name = state
        .table
        .column_names
        .get(state.selected_col)
        .map(String::as_str)
        .unwrap_or("<none>");
    let src_row = state.selected_source_row();
    let val = src_row
        .and_then(|r| state.table.rows.get(r))
        .and_then(|row| row.get(state.selected_col))
        .map(String::as_str)
        .unwrap_or("<none>");
    out.push_str(&format!(
        "│ cell: row={:?}, col={} | value={:?}\n",
        src_row, col_name, val
    ));
    let pinned = state.diagnostics_for_selected_cell();
    if pinned.is_empty() {
        out.push_str("│ diagnostics: none pinned on active cell\n");
    } else {
        for diag in pinned {
            out.push_str(&format!(
                "│ [{}] {} ({}): {}\n",
                diag.severity, diag.code, diag.column_name, diag.message
            ));
        }
    }
    out.push_str("└───────────────────────────────────────────────────────────────────────────┘\n");
    debug_assert_ne!(out.len(), 0);
}

/// Render the keybinding and command help overlay.
pub fn render_help_overlay(out: &mut String) {
    out.push_str("┌─ Keyboard & Command Help ─────────────────────────────────────────────────┐\n");
    out.push_str("│ j/k: row down/up | h/l: col left/right | n/p: page down/up               │\n");
    out.push_str("│ /text or /col=val: live filter | c: clear filter                         │\n");
    out.push_str("│ s: toggle column stats | d: toggle cell diagnostic inspector | q: quit   │\n");
    out.push_str("└───────────────────────────────────────────────────────────────────────────┘\n");
}
