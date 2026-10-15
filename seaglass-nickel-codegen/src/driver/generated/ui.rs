// ── ui_constants.rs ──────────────────────────────────────────────────────────

const BUTTON_CLASS_FIELDS: FieldPairs = &[
    ("BTN_PRIMARY", "primary"),
    ("BTN_SECONDARY", "secondary"),
    ("BTN_DANGER", "danger"),
    ("BTN_SUCCESS", "success"),
    ("BTN_ICON", "icon"),
];
const TABLE_CLASS_FIELDS: FieldPairs = &[
    ("TABLE_HEADER", "header"),
    ("TABLE_CELL", "cell"),
    ("TABLE_ROW_HOVER", "row_hover"),
];
const STATUS_CLASS_FIELDS: FieldPairs = &[
    ("STATUS_INDICATOR_SUCCESS", "success"),
    ("STATUS_INDICATOR_ERROR", "error"),
    ("STATUS_INDICATOR_WARNING", "warning"),
    ("STATUS_INDICATOR_IDLE", "idle"),
];
const TEXT_COLOR_CLASS_FIELDS: FieldPairs = &[
    ("TEXT_ERROR", "error"),
    ("TEXT_SUCCESS", "success"),
    ("TEXT_WARNING", "warning"),
    ("TEXT_MUTED", "muted"),
    ("TEXT_PRIMARY", "primary"),
];
const MESSAGE_CLASS_FIELDS: FieldPairs = &[
    ("ERROR_MESSAGE", "error"),
    ("SUCCESS_MESSAGE", "success"),
    ("WARNING_MESSAGE", "warning"),
];
const BADGE_CLASS_FIELDS: FieldPairs = &[
    ("BADGE_BASE", "base"),
    ("BADGE_PRIMARY", "primary"),
    ("BADGE_SUCCESS", "success"),
    ("BADGE_WARNING", "warning"),
    ("BADGE_ERROR", "error"),
];
const LAYOUT_CLASS_FIELDS: FieldPairs = &[
    ("CONTAINER_PADDING", "container_padding"),
    ("SECTION_SPACING", "section_spacing"),
    ("GRID_COLS_2", "grid_cols_2"),
    ("GRID_COLS_3", "grid_cols_3"),
];
const TRANSITION_CLASS_FIELDS: FieldPairs = &[
    ("TRANSITION_COLORS", "colors"),
    ("TRANSITION_ALL", "all"),
    ("TRANSITION_OPACITY", "opacity"),
];
const Z_INDEX_CLASS_FIELDS: FieldPairs = &[
    ("Z_DROPDOWN", "dropdown"),
    ("Z_MODAL", "modal"),
    ("Z_TOOLTIP", "tooltip"),
    ("Z_NOTIFICATION", "notification"),
];
const UI_TEXT_FIELDS: FieldPairs = &[
    ("LOADING_TEXT", "loading"),
    ("SAVING_TEXT", "saving"),
    ("PROCESSING_TEXT", "processing"),
    ("NO_DATA_TEXT", "no_data"),
    ("REQUIRED_FIELD_TEXT", "required_field"),
    ("CANCEL_TEXT", "cancel"),
    ("SAVE_TEXT", "save"),
    ("DELETE_TEXT", "delete"),
    ("CONFIRM_TEXT", "confirm"),
    ("CLOSE_TEXT", "close"),
];
const DISPLAY_LIMIT_FIELDS: FieldPairs = &[
    ("MAX_TABLE_ERRORS", "max_table_errors"),
    ("MAX_RECENT_COMMANDS", "max_recent_commands"),
    ("MAX_ROW_ERRORS_DISPLAYED", "max_row_errors_displayed"),
    ("MAX_VALIDATION_PREVIEW", "max_validation_preview"),
    (
        "MAX_AGGREGATE_ERRORS_PREVIEW",
        "max_aggregate_errors_preview",
    ),
    ("MAX_WARNINGS_PREVIEW", "max_warnings_preview"),
    ("TRUNCATE_ERROR_LENGTH", "truncate_error_length"),
    ("TRUNCATE_WARNING_LENGTH", "truncate_warning_length"),
    ("TRUNCATE_ROW_KEY_LENGTH", "truncate_row_key_length"),
    ("MAX_GROUP_VALUES_COMPACT", "max_group_values_compact"),
    ("MAX_DEPENDENCIES_TOOLTIP", "max_dependencies_tooltip"),
    ("MAX_PATTERN_EXAMPLES", "max_pattern_examples"),
    ("MAX_PATTERNS_DISPLAY", "max_patterns_display"),
    ("MAX_CELL_ERROR_DISPLAY", "max_cell_error_display"),
    (
        "PREVIEW_ERROR_ROWS_DISPLAYED",
        "preview_error_rows_displayed",
    ),
];
const FILENAME_LIMIT_FIELDS: FieldPairs = &[
    ("MAX_FILENAME_PART_LENGTH", "max_part_length"),
    ("MAX_FILENAME_LENGTH", "max_length"),
    ("MIN_VALIDATION_FILENAME_PARTS", "min_validation_parts"),
];

fn emit_css_section(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    comment: &str,
    section: &serde_json::Value,
    pairs: FieldPairs,
) {
    pushln!(out, "{comment}");
    for (const_name, key) in pairs {
        pushln!(
            out,
            "pub const {const_name}: &str = \"{}\";",
            s(section, key)
        );
    }
    pushln!(out);
}

fn emit_modal_and_panel_classes(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    css_classes: &serde_json::Value,
) {
    debug_assert!(css_classes.get("modal").is_some());
    debug_assert!(css_classes.get("panel").is_some());
    pushln!(out, "// Modal and overlay classes");
    pushln!(
        out,
        "pub const MODAL_OVERLAY: &str = \"{}\";",
        s(&css_classes["modal"], "overlay")
    );
    pushln!(
        out,
        "pub const MODAL_CONTENT: &str = \"{}\";\n",
        s(&css_classes["modal"], "content")
    );
    pushln!(out, "// Card and panel classes");
    pushln!(
        out,
        "pub const CARD_BASE: &str = \"{}\";",
        s(&css_classes["card"], "base")
    );
    pushln!(
        out,
        "pub const PANEL_HEADER: &str = \"{}\";",
        s(&css_classes["panel"], "header")
    );
    pushln!(
        out,
        "pub const PANEL_BODY: &str = \"{}\";\n",
        s(&css_classes["panel"], "body")
    );
}

fn emit_form_element_classes(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    css_classes: &serde_json::Value,
) {
    pushln!(out, "// Form elements");
    pushln!(
        out,
        "pub const INPUT_BASE: &str = \"{}\";",
        s(&css_classes["form"], "input")
    );
    pushln!(
        out,
        "pub const LABEL_BASE: &str = \"{}\";",
        s(&css_classes["form"], "label")
    );
    pushln!(
        out,
        "pub const REQUIRED_ASTERISK: &str = \"{}\";\n",
        s(&css_classes["form"], "required_asterisk")
    );
}

fn emit_ui_class_sections(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    css_classes: &serde_json::Value,
) {
    debug_assert!(css_classes.get("btn").is_some());
    debug_assert!(css_classes.get("table").is_some());
    emit_css_section(
        out,
        "// Common CSS classes for buttons",
        &css_classes["btn"],
        BUTTON_CLASS_FIELDS,
    );
    emit_modal_and_panel_classes(out, css_classes);
    emit_css_section(
        out,
        "// Table classes",
        &css_classes["table"],
        TABLE_CLASS_FIELDS,
    );
    emit_css_section(
        out,
        "// Status indicators",
        &css_classes["status"],
        STATUS_CLASS_FIELDS,
    );
    emit_css_section(
        out,
        "// Text colors",
        &css_classes["text_color"],
        TEXT_COLOR_CLASS_FIELDS,
    );
    emit_css_section(
        out,
        "// Common error text classes",
        &css_classes["message"],
        MESSAGE_CLASS_FIELDS,
    );
    emit_css_section(
        out,
        "// Badge classes",
        &css_classes["badge"],
        BADGE_CLASS_FIELDS,
    );
    emit_form_element_classes(out, css_classes);
    emit_css_section(
        out,
        "// Layout constants",
        &css_classes["layout"],
        LAYOUT_CLASS_FIELDS,
    );
    emit_css_section(
        out,
        "// Animation classes",
        &css_classes["transition"],
        TRANSITION_CLASS_FIELDS,
    );
    emit_css_section(
        out,
        "// Z-index levels",
        &css_classes["z"],
        Z_INDEX_CLASS_FIELDS,
    );
}

fn emit_ui_text_constants(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    pushln!(out, "// Common UI text");
    crate::codegen::engine::emit_str_pairs(UI_TEXT_FIELDS, data, &["ui_text"], out);
    pushln!(out);
}

fn emit_display_limit_constants(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    pushln!(out, "// Display limit constants");
    crate::codegen::engine::emit_int_pairs(
        DISPLAY_LIMIT_FIELDS,
        data,
        &["display_limits"],
        out,
        "usize",
    );
    pushln!(out);
}

fn emit_filename_limit_constants(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    pushln!(out, "// String and filename limits");
    crate::codegen::engine::emit_int_pairs(
        FILENAME_LIMIT_FIELDS,
        data,
        &["filename_limits"],
        out,
        "usize",
    );
}

fn generate_ui_constants(cfg: &std::path::Path, out: &std::path::Path) {
    let d = eval(&cfg.join("ui_constants.ncl"));
    let mut o = header("ui_constants.ncl");
    emit_ui_class_sections(&mut o, &d["css_classes"]);
    emit_ui_text_constants(&mut o, &d);
    emit_display_limit_constants(&mut o, &d);
    emit_filename_limit_constants(&mut o, &d);
    write_file(GeneratedFile {
        dir: out,
        name: "ui_constants.rs",
        content: &o,
    });
}
