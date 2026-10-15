const UI_DISPLAY_HELPERS_SOURCE: &str = include_str!("../src/display/ui_display_helpers.rs");
const FORBIDDEN_SHORTCUT_SHELL_MARKERS: &[&str] = &[
    "dioxus.send",
    "document.addEventListener",
    "web_sys",
    "wasm_bindgen",
];
const FORBIDDEN_SHORTCUT_SHELL_SAMPLE: &str =
    "document.addEventListener('keydown', () => dioxus.send('undo'))";
const BENIGN_DISPLAY_HELPER_SAMPLE: &str =
    "pub fn format_label(value: &str) -> String { value.to_string() }";

fn contains_shortcut_shell_marker(source: &str) -> bool {
    FORBIDDEN_SHORTCUT_SHELL_MARKERS
        .iter()
        .any(|marker| source.contains(marker))
}

#[test]
fn ui_display_helpers_source_has_no_shortcut_shell_markers() {
    assert!(!contains_shortcut_shell_marker(UI_DISPLAY_HELPERS_SOURCE));
}

#[test]
fn ui_display_helpers_guard_rejects_dioxus_dom_shortcut_shell_sample() {
    assert!(contains_shortcut_shell_marker(
        FORBIDDEN_SHORTCUT_SHELL_SAMPLE
    ));
}

#[test]
fn ui_display_helpers_guard_allows_benign_display_helper_sample() {
    assert!(!contains_shortcut_shell_marker(
        BENIGN_DISPLAY_HELPER_SAMPLE
    ));
}
