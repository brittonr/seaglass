use super::*;

const SINGLE_PANEL_COUNT: usize = 1;
const MULTI_PANEL_COUNT: usize = 2;
const TARGET_PANEL: &str = "data_table";
const OTHER_PANEL: &str = "flow_view";

#[test]
fn single_panel_tab_is_active_without_explicit_selection() {
    assert!(is_tab_active(SINGLE_PANEL_COUNT, &None, TARGET_PANEL));
}

#[test]
fn multi_panel_tab_activity_follows_active_panel_id() {
    let active_panel = Some(TARGET_PANEL.to_string());

    assert!(is_tab_active(
        MULTI_PANEL_COUNT,
        &active_panel,
        TARGET_PANEL
    ));
    assert!(!is_tab_active(
        MULTI_PANEL_COUNT,
        &active_panel,
        OTHER_PANEL
    ));
}

#[test]
fn zero_panel_tab_count_uses_inactive_safe_fallback() {
    assert!(!is_tab_active(0, &None, TARGET_PANEL));
}

#[test]
fn empty_panel_id_uses_inactive_safe_fallback() {
    assert!(!is_tab_active(SINGLE_PANEL_COUNT, &None, ""));
}
