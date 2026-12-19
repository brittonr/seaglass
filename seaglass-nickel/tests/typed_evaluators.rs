#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

use seaglass_config_nickel::{
    evaluate_keybindings_str, evaluate_mapping_strict_str, evaluate_pipeline_strict_str, evaluate_theme_str,
};
use serde_json::Value;

#[test]
fn canonical_typed_evaluators_accept_valid_contract_documents() {
    let pipeline: Value = evaluate_pipeline_strict_str(
        r#"{ version = "0.1.0", pipeline = [{ id = "node-a", name = "Node", transformations = [{ "type" = "Trim", column = "name" }] }] }"#,
    )
    .expect("pipeline contract should accept a valid document");
    let mapping: Value = evaluate_mapping_strict_str(
        r#"{ metadata = { name = "Map", version = "0.1.0" }, source = { format = "csv" }, target = { format = "parquet" }, mappings = [{ source_field = "name", target_field = "name", transformation_type = "RenameColumn", params = { new_name = "name" } }] }"#,
    )
    .expect("mapping contract should accept a valid document");
    let theme: Value = evaluate_theme_str(
        r##"{ themes = [{ name = "Dark", colors = { primary = "#000000", secondary = "#111111", background = "#222222", text = "#ffffff", border = "#333333", shadow = "#444444", highlight = "#555555", apply_button = "#666666", apply_button_text = "#777777", selected_row = "#888888", selected_column = "#999999" } }] }"##,
    )
    .expect("theme contract should accept a valid document");
    let keybindings: Value = evaluate_keybindings_str(
        r#"{ table_navigation = { move_up = ["ArrowUp"], move_down = ["ArrowDown"], move_left = ["ArrowLeft"], move_right = ["ArrowRight"], move_to_start = ["Home"], move_to_end = ["End"], page_up = ["PageUp"], page_down = ["PageDown"], select_cell = ["Enter"], select_column = ["Ctrl+Space"], select_row = ["Shift+Space"], escape_selection = ["Escape"], select_all = ["Ctrl+a"], add_to_selection = ["Ctrl+Enter"], range_selection = ["Shift+Enter"], enter_visual_mode = ["v"], exit_visual_mode = ["Escape"], select_line = ["x"], extend_line_below = ["Shift+x"], select_column_helix = ["Alt+x"], select_word = ["w"], extend_word = ["Shift+w"], goto_line_start = ["Home"], goto_line_end = ["End"] }, header_navigation = { move_left = ["ArrowLeft"], move_right = ["ArrowRight"], toggle_sort = ["s"], show_type_menu = ["t"], select_column = ["Enter"] }, search_navigation = { open_search = ["Ctrl+f"], close_search = ["Escape"], next_result = ["Enter"], previous_result = ["Shift+Enter"], clear_search = ["Ctrl+l"] }, shortcuts = {} }"#,
    )
    .expect("keybindings contract should accept a valid document");

    assert_eq!(pipeline["pipeline"][0]["id"], "node-a");
    assert_eq!(mapping["metadata"]["name"], "Map");
    assert_eq!(theme["themes"][0]["name"], "Dark");
    assert_eq!(keybindings["table_navigation"]["move_up"][0], "ArrowUp");
}
