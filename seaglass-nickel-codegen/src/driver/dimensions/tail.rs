fn emit_scrollbar_z_layers_and_dropdown_dimensions(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    debug_assert!(data.get("scrollbar").is_some());
    debug_assert!(data.get("z_layers").is_some());
    pushln!(
        out,
        "pub const SCROLLBAR_WIDTH: &str = \"{}\";",
        s(&data["scrollbar"], "width")
    );
    pushln!(
        out,
        "pub const SCROLLBAR_THUMB_MIN_HEIGHT: &str = \"{}\";\n",
        s(&data["scrollbar"], "thumb_min_height")
    );
    crate::codegen::engine::emit_int_pairs(
        &[
            ("Z_INDEX_DROPDOWN", "dropdown"),
            ("Z_INDEX_MODAL_BACKDROP", "modal_backdrop"),
            ("Z_INDEX_MODAL", "modal"),
            ("Z_INDEX_TOOLTIP", "tooltip"),
            ("Z_INDEX_TOAST", "toast"),
        ],
        data,
        &["z_layers"],
        out,
        "i32",
    );
    pushln!(out);
    pushln!(
        out,
        "pub const DROPDOWN_DEFAULT_MAX_HEIGHT: &str = \"{}\";",
        s(&data["dropdown_default"], "max_height")
    );
    pushln!(
        out,
        "pub const DROPDOWN_DEFAULT_MAX_HEIGHT_VALUE: i32 = {};\n",
        i(&data["dropdown_default"], "max_height_value")
    );
}

fn emit_icon_color_and_indicator_dimensions(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    debug_assert!(data.get("icon").is_some());
    debug_assert!(data.get("indicator").is_some());
    crate::codegen::engine::emit_px_pairs(
        &[("ICON_SIZE_LARGE", "large"), ("ICON_SIZE_XLARGE", "xlarge")],
        data,
        &["icon"],
        out,
    );
    pushln!(out);
    crate::codegen::engine::emit_px_pairs(
        &[
            ("COLOR_SWATCH_WIDTH", "width"),
            ("COLOR_SWATCH_HEIGHT", "height"),
        ],
        data,
        &["color_swatch"],
        out,
    );
    pushln!(out);
    let indicator_px_value = i(&data["indicator"], "size");
    pushln!(
        out,
        "pub const INDICATOR_SIZE: &str = \"{indicator_px_value}px\";"
    );
    pushln!(
        out,
        "pub const INDICATOR_SIZE_VALUE: i32 = {indicator_px_value};\n"
    );
}

fn emit_context_panel_textarea_limits(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    debug_assert!(data.get("context_menu").is_some());
    debug_assert!(data.get("textarea").is_some());
    crate::codegen::engine::emit_px_pairs(
        &[("CONTEXT_MENU_MIN_WIDTH", "min_width")],
        data,
        &["context_menu"],
        out,
    );
    crate::codegen::engine::emit_px_pairs(
        &[("PANEL_CONTENT_MAX_HEIGHT", "max_height")],
        data,
        &["panel_content"],
        out,
    );
    crate::codegen::engine::emit_px_pairs(
        &[("ERROR_LIST_MAX_HEIGHT", "max_height")],
        data,
        &["error_list"],
        out,
    );
    crate::codegen::engine::emit_px_pairs(
        &[
            ("TEXTAREA_MIN_HEIGHT", "min_height"),
            ("TEXTAREA_MEDIUM_HEIGHT", "medium_height"),
        ],
        data,
        &["textarea"],
        out,
    );
    crate::codegen::engine::emit_px_pairs(
        &[("DEBUG_PANEL_MAX_WIDTH", "max_width")],
        data,
        &["debug_panel"],
        out,
    );
    crate::codegen::engine::emit_px_pairs(
        &[("PANEL_HEADER_HEIGHT", "height")],
        data,
        &["panel_header"],
        out,
    );
    pushln!(out);
}

fn emit_resize_drag_and_preview_dimensions(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    debug_assert!(data.get("resize_gutter_visual").is_some());
    debug_assert!(data.get("drag_ghost").is_some());
    let gutter_visual_section = &data["resize_gutter_visual"];
    pushln!(
        out,
        "pub const RESIZE_GUTTER_VISUAL_SIZE: &str = \"{}px\";",
        i(gutter_visual_section, "size")
    );
    pushln!(
        out,
        "pub const RESIZE_GUTTER_VISUAL_SIZE_VALUE: i32 = {};",
        i(gutter_visual_section, "size")
    );
    pushln!(
        out,
        "pub const RESIZE_GUTTER_HALF_SIZE: &str = \"{}px\";",
        i(gutter_visual_section, "half_size")
    );
    pushln!(
        out,
        "pub const RESIZE_GUTTER_HALF_SIZE_VALUE: i32 = {};\n",
        i(gutter_visual_section, "half_size")
    );
    let drag_ghost = &data["drag_ghost"];
    pushln!(
        out,
        "pub const DRAG_GHOST_WIDTH: &str = \"{}px\";",
        i(drag_ghost, "width")
    );
    pushln!(
        out,
        "pub const DRAG_GHOST_WIDTH_VALUE: i32 = {};",
        i(drag_ghost, "width")
    );
    pushln!(
        out,
        "pub const DRAG_GHOST_HEIGHT: &str = \"{}px\";",
        i(drag_ghost, "height")
    );
    pushln!(
        out,
        "pub const DRAG_GHOST_HEIGHT_VALUE: i32 = {};\n",
        i(drag_ghost, "height")
    );
    let preview_max_height = i(&data["preview"], "max_height");
    pushln!(
        out,
        "pub const PREVIEW_MAX_HEIGHT: &str = \"{preview_max_height}px\";"
    );
    pushln!(
        out,
        "pub const PREVIEW_MAX_HEIGHT_VALUE: i32 = {preview_max_height};"
    );
}

fn generate_dimensions(cfg: &std::path::Path, out: &std::path::Path) {
    debug_assert!(cfg.is_dir());
    debug_assert!(out.is_dir());
    let d = eval(&cfg.join("dimensions.ncl"));
    let mut o = header("dimensions.ncl");
    pushln!(
        o,
        "/// UI dimension constants for consistent sizing across the application"
    );
    emit_virtual_table_dimensions(&mut o, &d);
    emit_resize_dimensions(&mut o, &d);
    emit_panel_dimensions(&mut o, &d);
    emit_modal_sidebar_and_spacing_dimensions(&mut o, &d);
    emit_header_component_and_grid_dimensions(&mut o, &d);
    emit_scrollbar_z_layers_and_dropdown_dimensions(&mut o, &d);
    emit_icon_color_and_indicator_dimensions(&mut o, &d);
    emit_context_panel_textarea_limits(&mut o, &d);
    emit_resize_drag_and_preview_dimensions(&mut o, &d);
    write_file(GeneratedFile {
        dir: out,
        name: "dimensions.rs",
        content: &o,
    });
}
