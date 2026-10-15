// ── dimensions.rs ────────────────────────────────────────────────────────────

fn emit_virtual_table_dimensions(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    crate::codegen::engine::emit_group(
        &[
            crate::codegen::engine::ConstField {
                const_name: "VIRTUAL_TABLE_ROW_HEIGHT",
                json_path: &["virtual_table", "row_height"],
                output_type: crate::codegen::engine::OutputType::F64,
                doc: None,
                cfg_attr: None,
            },
            crate::codegen::engine::ConstField {
                const_name: "VIRTUAL_TABLE_BUFFER_ROWS",
                json_path: &["virtual_table", "buffer_rows"],
                output_type: crate::codegen::engine::OutputType::Usize,
                doc: None,
                cfg_attr: None,
            },
        ],
        data,
        out,
        None,
    );
}

fn emit_resize_dimensions(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    crate::codegen::engine::emit_group(
        &[
            crate::codegen::engine::ConstField {
                const_name: "RESIZE_GUTTER_SIZE",
                json_path: &["resize", "gutter_size"],
                output_type: crate::codegen::engine::OutputType::F64,
                doc: None,
                cfg_attr: None,
            },
            crate::codegen::engine::ConstField {
                const_name: "MIN_DRAG_DROP_Y",
                json_path: &["resize", "min_drag_drop_y"],
                output_type: crate::codegen::engine::OutputType::F64,
                doc: None,
                cfg_attr: None,
            },
        ],
        data,
        out,
        None,
    );
}

fn emit_panel_dimensions(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    debug_assert!(data.get("panel").is_some());
    debug_assert!(data["panel"].get("min_width_pct").is_some());
    crate::codegen::engine::emit_group(
        &[
            crate::codegen::engine::ConstField {
                const_name: "MIN_PANEL_WIDTH_PCT",
                json_path: &["panel", "min_width_pct"],
                output_type: crate::codegen::engine::OutputType::F64,
                doc: None,
                cfg_attr: None,
            },
            crate::codegen::engine::ConstField {
                const_name: "MAX_PANEL_WIDTH_PCT",
                json_path: &["panel", "max_width_pct"],
                output_type: crate::codegen::engine::OutputType::F64,
                doc: None,
                cfg_attr: None,
            },
        ],
        data,
        out,
        None,
    );
    crate::codegen::engine::emit_group(
        &[
            crate::codegen::engine::ConstField {
                const_name: "DEFAULT_LEFT_PANEL_WIDTH",
                json_path: &["panel", "default_left_width"],
                output_type: crate::codegen::engine::OutputType::F64,
                doc: None,
                cfg_attr: None,
            },
            crate::codegen::engine::ConstField {
                const_name: "DEFAULT_RIGHT_PANEL_WIDTH",
                json_path: &["panel", "default_right_width"],
                output_type: crate::codegen::engine::OutputType::F64,
                doc: None,
                cfg_attr: None,
            },
            crate::codegen::engine::ConstField {
                const_name: "DEFAULT_BOTTOM_PANEL_HEIGHT",
                json_path: &["panel", "default_bottom_height"],
                output_type: crate::codegen::engine::OutputType::F64,
                doc: None,
                cfg_attr: None,
            },
        ],
        data,
        out,
        None,
    );
}

fn emit_modal_sidebar_and_spacing_dimensions(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    debug_assert!(data.get("modal").is_some());
    debug_assert!(data.get("sidebar").is_some());
    crate::codegen::engine::emit_str_pairs(
        &[
            ("MODAL_SMALL_WIDTH", "small_width"),
            ("MODAL_MEDIUM_WIDTH", "medium_width"),
            ("MODAL_LARGE_WIDTH", "large_width"),
            ("MODAL_MIN_HEIGHT", "min_height"),
            ("MODAL_MAX_HEIGHT", "max_height"),
        ],
        data,
        &["modal"],
        out,
    );
    pushln!(out);
    crate::codegen::engine::emit_str_pairs(
        &[
            ("SIDEBAR_WIDTH", "width"),
            ("SIDEBAR_COLLAPSED_WIDTH", "collapsed_width"),
            ("SIDEBAR_MIN_WIDTH", "min_width"),
            ("SIDEBAR_MAX_WIDTH", "max_width"),
        ],
        data,
        &["sidebar"],
        out,
    );
    pushln!(out);
    pushln!(out, "pub const SPACING_XS: &str = \"4px\";");
    pushln!(out, "pub const SPACING_SM: &str = \"8px\";");
    pushln!(out, "pub const SPACING_MD: &str = \"16px\";");
    pushln!(out, "pub const SPACING_LG: &str = \"24px\";");
    pushln!(out, "pub const SPACING_XL: &str = \"32px\";\n");
}

fn emit_header_component_and_grid_dimensions(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    debug_assert!(data.get("header").is_some());
    debug_assert!(data.get("component").is_some());
    crate::codegen::engine::emit_str_pairs(
        &[
            ("HEADER_HEIGHT", "height"),
            ("FOOTER_HEIGHT", "footer_height"),
            ("TOOLBAR_HEIGHT", "toolbar_height"),
        ],
        data,
        &["header"],
        out,
    );
    pushln!(out);
    crate::codegen::engine::emit_str_pairs(
        &[
            ("BUTTON_HEIGHT", "button_height"),
            ("INPUT_HEIGHT", "input_height"),
            ("DROPDOWN_MAX_HEIGHT", "dropdown_max_height"),
            ("TOAST_WIDTH", "toast_width"),
            ("TOOLTIP_MAX_WIDTH", "tooltip_max_width"),
        ],
        data,
        &["component"],
        out,
    );
    pushln!(out);
    crate::codegen::engine::emit_str_pairs(
        &[
            ("GRID_HEADER_HEIGHT", "header_height"),
            ("GRID_CELL_PADDING", "cell_padding"),
            ("GRID_MIN_COLUMN_WIDTH", "min_column_width"),
            ("GRID_MAX_COLUMN_WIDTH", "max_column_width"),
        ],
        data,
        &["grid"],
        out,
    );
    pushln!(out);
}
