//! Pure menu logic for docking layout menus.
//!
//! Functional core: testable state transitions for dropdown menus and
//! pipeline run target resolution.

/// Toggle a menu dropdown. Returns the new state as `(menu_name, x, y)`.
/// If the same menu is already open, closes it (returns None).
/// Otherwise opens the new menu at the given position.
pub fn toggle_menu_dropdown(
    current_menu: Option<&str>,
    target_menu: &str,
    x: i32,
    y: i32,
) -> Option<(String, i32, i32)> {
    if current_menu == Some(target_menu) {
        None
    } else {
        Some((target_menu.to_string(), x, y))
    }
}

/// Resolve which node index should be the target for "Run Pipeline".
/// Returns the selected node's positional index, or 0 if no selection
/// but the pipeline is non-empty.
pub fn resolve_run_target_index(
    selected_node_id: Option<&str>,
    node_ids: &[String],
) -> Option<u64> {
    if let Some(selected_id) = selected_node_id {
        node_ids
            .iter()
            .position(|id| id == selected_id)
            .and_then(|index| u64::try_from(index).ok())
    } else if !node_ids.is_empty() {
        Some(0)
    } else {
        None
    }
}
