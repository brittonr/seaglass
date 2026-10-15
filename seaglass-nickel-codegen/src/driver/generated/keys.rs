// ── keybindings.rs ───────────────────────────────────────────────────────────

const TABLE_NAVIGATION_BINDINGS: FieldPairs = &[
    ("TABLE_MOVE_UP", "move_up"),
    ("TABLE_MOVE_DOWN", "move_down"),
    ("TABLE_MOVE_LEFT", "move_left"),
    ("TABLE_MOVE_RIGHT", "move_right"),
    ("TABLE_MOVE_TO_START", "move_to_start"),
    ("TABLE_MOVE_TO_END", "move_to_end"),
    ("TABLE_PAGE_UP", "page_up"),
    ("TABLE_PAGE_DOWN", "page_down"),
    ("TABLE_SELECT_CELL", "select_cell"),
    ("TABLE_SELECT_COLUMN", "select_column"),
    ("TABLE_SELECT_ROW", "select_row"),
    ("TABLE_ESCAPE_SELECTION", "escape_selection"),
    ("TABLE_SELECT_ALL", "select_all"),
    ("TABLE_ADD_TO_SELECTION", "add_to_selection"),
    ("TABLE_RANGE_SELECTION", "range_selection"),
    ("TABLE_ENTER_VISUAL_MODE", "enter_visual_mode"),
    ("TABLE_EXIT_VISUAL_MODE", "exit_visual_mode"),
    ("TABLE_SELECT_LINE", "select_line"),
    ("TABLE_EXTEND_LINE_BELOW", "extend_line_below"),
    ("TABLE_SELECT_COLUMN_HELIX", "select_column_helix"),
    ("TABLE_SELECT_WORD", "select_word"),
    ("TABLE_EXTEND_WORD", "extend_word"),
    ("TABLE_GOTO_LINE_START", "goto_line_start"),
    ("TABLE_GOTO_LINE_END", "goto_line_end"),
];
const HEADER_NAVIGATION_BINDINGS: FieldPairs = &[
    ("HEADER_MOVE_LEFT", "move_left"),
    ("HEADER_MOVE_RIGHT", "move_right"),
    ("HEADER_TOGGLE_SORT", "toggle_sort"),
    ("HEADER_SHOW_TYPE_MENU", "show_type_menu"),
    ("HEADER_SELECT_COLUMN", "select_column"),
];
const SEARCH_NAVIGATION_BINDINGS: FieldPairs = &[
    ("SEARCH_OPEN", "open_search"),
    ("SEARCH_CLOSE", "close_search"),
    ("SEARCH_NEXT_RESULT", "next_result"),
    ("SEARCH_PREVIOUS_RESULT", "previous_result"),
    ("SEARCH_CLEAR", "clear_search"),
];
const SHORTCUT_BINDINGS: FieldPairs = &[
    ("SHORTCUT_COPY_CELL", "copy_cell"),
    ("SHORTCUT_COPY_COLUMN", "copy_column"),
    ("SHORTCUT_COPY_ROW", "copy_row"),
    ("SHORTCUT_OPEN_COMMAND_PALETTE", "open_command_palette"),
    ("SHORTCUT_CUSTOMIZE_LAYOUT", "customize_layout"),
    ("SHORTCUT_FOCUS_TABLE", "focus_table"),
    ("SHORTCUT_FOCUS_FIRST_CELL", "focus_first_cell"),
    ("SHORTCUT_FOCUS_LAST_CELL", "focus_last_cell"),
    ("SHORTCUT_FOCUS_FIRST_COLUMN", "focus_first_column"),
    ("SHORTCUT_FOCUS_LAST_COLUMN", "focus_last_column"),
    ("SHORTCUT_NEXT_COLUMN", "next_column"),
    ("SHORTCUT_PREVIOUS_COLUMN", "previous_column"),
    ("SHORTCUT_EXPORT_SHORTCUTS", "export_shortcuts"),
    ("SHORTCUT_SELECT_ALL", "select_all"),
];

fn emit_binding_array(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    name: &str,
    arr: &serde_json::Value,
) {
    let items: Vec<String> = value_array(arr, name)
        .iter()
        .map(|value| format!("\"{}\"", value_str(value, name)))
        .collect();
    pushln!(out, "pub const {name}: &[&str] = &[{}];", items.join(", "));
}

struct BindingArraySection<'a> {
    comment: &'a str,
    section_key: &'a str,
    bindings: FieldPairs,
}

fn emit_binding_array_section(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
    section_spec: BindingArraySection<'_>,
) {
    pushln!(out, "{}", section_spec.comment);
    let section = &data[section_spec.section_key];
    for (const_name, key) in section_spec.bindings {
        emit_binding_array(out, const_name, &section[key]);
    }
    pushln!(out);
}

fn emit_shortcut_constants(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    shortcuts: &serde_json::Value,
) {
    pushln!(out, "// Shortcut bindings (action name → key combo)");
    for (const_name, key) in SHORTCUT_BINDINGS {
        pushln!(
            out,
            "pub const {const_name}: &str = \"{}\";",
            s(shortcuts, key)
        );
    }
    pushln!(out);
}

fn emit_default_shortcuts(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    shortcuts: &serde_json::Value,
) {
    pushln!(
        out,
        "/// All default shortcuts as (action_name, key_combo) pairs."
    );
    pushln!(out, "pub const DEFAULT_SHORTCUTS: &[(&str, &str)] = &[");
    for (_, key) in SHORTCUT_BINDINGS {
        pushln!(out, "    (\"{key}\", \"{}\"),", s(shortcuts, key));
    }
    pushln!(out, "];");
}

fn generate_keybindings(cfg: &std::path::Path, out: &std::path::Path) {
    debug_assert!(cfg.is_dir());
    debug_assert!(out.is_dir());
    let d = eval(&cfg.join("keybindings.ncl"));
    let mut o = header("keybindings.ncl");
    emit_binding_array_section(
        &mut o,
        &d,
        BindingArraySection {
            comment: "// Table navigation bindings",
            section_key: "table_navigation",
            bindings: TABLE_NAVIGATION_BINDINGS,
        },
    );
    emit_binding_array_section(
        &mut o,
        &d,
        BindingArraySection {
            comment: "// Header navigation bindings",
            section_key: "header_navigation",
            bindings: HEADER_NAVIGATION_BINDINGS,
        },
    );
    emit_binding_array_section(
        &mut o,
        &d,
        BindingArraySection {
            comment: "// Search navigation bindings",
            section_key: "search_navigation",
            bindings: SEARCH_NAVIGATION_BINDINGS,
        },
    );
    emit_shortcut_constants(&mut o, &d["shortcuts"]);
    emit_default_shortcuts(&mut o, &d["shortcuts"]);
    write_file(GeneratedFile {
        dir: out,
        name: "keybindings.rs",
        content: &o,
    });
}
