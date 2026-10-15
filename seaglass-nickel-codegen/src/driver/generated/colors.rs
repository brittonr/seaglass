// ── colors.rs ────────────────────────────────────────────────────────────────

fn emit_validation_and_severity_colors(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    debug_assert!(data.get("validation").is_some());
    debug_assert!(data.get("severity").is_some());
    for (label, key) in [
        ("error", "error"),
        ("warning", "warning"),
        ("success", "success"),
        ("info", "info"),
    ] {
        let group = &data["validation"][key];
        pushln!(
            out,
            "pub const VALIDATION_{}: &str = \"{}\";",
            label.to_uppercase(),
            s(group, "hex")
        );
        pushln!(
            out,
            "pub const VALIDATION_{}_RGB: &str = \"{}\";",
            label.to_uppercase(),
            s(group, "rgb")
        );
        pushln!(
            out,
            "pub const VALIDATION_{}_DARK: &str = \"{}\";\n",
            label.to_uppercase(),
            s(group, "dark")
        );
    }
    crate::codegen::engine::emit_str_pairs(
        &[
            ("SEVERITY_CRITICAL", "critical"),
            ("SEVERITY_HIGH", "high"),
            ("SEVERITY_MEDIUM", "medium"),
            ("SEVERITY_LOW", "low"),
        ],
        data,
        &["severity"],
        out,
    );
    pushln!(out);
}

fn emit_primary_and_secondary_colors(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    debug_assert!(data.get("ui").is_some());
    debug_assert!(data["ui"].get("primary").is_some());
    for (label, key) in [("PRIMARY", "primary"), ("SECONDARY", "secondary")] {
        let group = &data["ui"][key];
        pushln!(out, "pub const {label}: &str = \"{}\";", s(group, "hex"));
        pushln!(
            out,
            "pub const {label}_RGB: &str = \"{}\";",
            s(group, "rgb")
        );
        pushln!(
            out,
            "pub const {label}_DARK: &str = \"{}\";",
            s(group, "dark")
        );
        pushln!(
            out,
            "pub const {label}_LIGHT: &str = \"{}\";\n",
            s(group, "light")
        );
    }
}

fn emit_base_color_groups(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    debug_assert!(data["ui"].get("background").is_some());
    debug_assert!(data["ui"].get("text").is_some());
    crate::codegen::engine::emit_str_pairs(
        &[
            ("BACKGROUND", "base"),
            ("BACKGROUND_DARKER", "darker"),
            ("BACKGROUND_LIGHTER", "lighter"),
            ("BACKGROUND_ELEVATED", "elevated"),
            ("BACKGROUND_SECONDARY", "secondary"),
        ],
        data,
        &["ui", "background"],
        out,
    );
    pushln!(out);
    crate::codegen::engine::emit_str_pairs(
        &[
            ("TEXT", "base"),
            ("TEXT_MUTED_COLOR", "muted"),
            ("TEXT_SECONDARY", "secondary"),
            ("TEXT_DIM", "dim"),
            ("TEXT_LIGHT", "light"),
        ],
        data,
        &["ui", "text"],
        out,
    );
    pushln!(out);
    crate::codegen::engine::emit_str_pairs(
        &[
            ("BORDER", "base"),
            ("BORDER_LIGHT", "light"),
            ("BORDER_DARK", "dark"),
            ("BORDER_FOCUS", "focus"),
        ],
        data,
        &["ui", "border"],
        out,
    );
    pushln!(out);
    crate::codegen::engine::emit_str_pairs(
        &[
            ("SHADOW", "base"),
            ("SHADOW_STRONG", "strong"),
            ("SHADOW_LIGHT", "light"),
        ],
        data,
        &["ui", "shadow"],
        out,
    );
    pushln!(out);
}

fn emit_primary_and_base_colors(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    debug_assert!(data.get("ui").is_some());
    debug_assert!(data["ui"].get("background").is_some());
    emit_primary_and_secondary_colors(out, data);
    emit_base_color_groups(out, data);
}

fn emit_interaction_state_colors(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    debug_assert!(data["ui"].get("hover").is_some());
    debug_assert!(data["ui"].get("selected").is_some());
    pushln!(
        out,
        "pub const HOVER_BACKGROUND: &str = \"{}\";",
        s(&data["ui"]["hover"], "background")
    );
    pushln!(
        out,
        "pub const HOVER_CELL: &str = \"{}\";",
        s(&data["ui"]["hover"], "cell")
    );
    pushln!(
        out,
        "pub const ACTIVE_BACKGROUND: &str = \"{}\";",
        s(&data["ui"]["active"], "background")
    );
    pushln!(
        out,
        "pub const SELECTED_ROW: &str = \"{}\";",
        s(&data["ui"]["selected"], "row")
    );
    pushln!(
        out,
        "pub const SELECTED_COLUMN: &str = \"{}\";",
        s(&data["ui"]["selected"], "column")
    );
    pushln!(
        out,
        "pub const SELECTED_CELL: &str = \"{}\";\n",
        s(&data["ui"]["selected"], "cell")
    );
}

fn emit_button_and_status_backgrounds(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    debug_assert!(data["ui"].get("button").is_some());
    debug_assert!(data["ui"].get("status_bg").is_some());
    crate::codegen::engine::emit_str_pairs(
        &[
            ("BUTTON_PRIMARY", "primary"),
            ("BUTTON_PRIMARY_HOVER", "primary_hover"),
            ("BUTTON_PRIMARY_ACTIVE", "primary_active"),
            ("BUTTON_TEXT", "text"),
        ],
        data,
        &["ui", "button"],
        out,
    );
    pushln!(out);
    crate::codegen::engine::emit_str_pairs(
        &[
            ("ERROR_BG", "error"),
            ("WARNING_BG", "warning"),
            ("SUCCESS_BG", "success"),
            ("INFO_BG", "info"),
        ],
        data,
        &["ui", "status_bg"],
        out,
    );
    pushln!(out);
}

fn emit_surface_colors(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    pushln!(
        out,
        "pub const PANEL: &str = \"{}\";",
        s(&data["ui"]["surface"], "panel")
    );
    pushln!(
        out,
        "pub const SURFACE: &str = \"{}\";",
        s(&data["ui"]["surface"], "base")
    );
    pushln!(
        out,
        "pub const INPUT_BG: &str = \"{}\";\n",
        s(&data["ui"]["surface"], "input")
    );
}

fn emit_interaction_colors(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    emit_interaction_state_colors(out, data);
    emit_button_and_status_backgrounds(out, data);
    emit_surface_colors(out, data);
}

fn emit_color_css_vars(out: &mut impl CssModuleOutput, data: &serde_json::Value) {
    debug_assert!(data.get("css_vars").is_some());
    debug_assert!(!CSS_VARS_MODULE_MARKER.is_empty());
    emit_cohesive_constant_namespace_allow(
        out,
        "generated CSS variable namespace preserves stable downstream constant paths",
    );
    pushln!(out, "pub mod css_vars {{");
    crate::codegen::engine::emit_str_pairs(
        &[
            ("PRIMARY", "primary"),
            ("SECONDARY", "secondary"),
            ("BACKGROUND", "background"),
            ("TEXT", "text"),
            ("BORDER", "border"),
            ("SHADOW", "shadow"),
            ("HIGHLIGHT", "highlight"),
            ("ERROR", "error"),
            ("WARNING", "warning"),
            ("SUCCESS", "success"),
            ("INFO", "info"),
            ("TEXT_SECONDARY", "text_secondary"),
            ("TEXT_MUTED_COLOR", "text_muted"),
            ("HOVER_BACKGROUND", "hover_background"),
            ("ACTIVE", "active"),
            ("SURFACE", "surface"),
        ],
        data,
        &["css_vars"],
        out,
    );
    if let Err(message) = out.indent_after_marker(CSS_VARS_MODULE_MARKER) {
        exit_with_error(message);
    }
    pushln!(out, "}}");
}

fn generate_colors(cfg: &std::path::Path, out: &std::path::Path) {
    let d = eval(&cfg.join("colors.ncl"));
    let mut o = header("colors.ncl");
    emit_validation_and_severity_colors(&mut o, &d);
    emit_primary_and_base_colors(&mut o, &d);
    emit_interaction_colors(&mut o, &d);
    emit_color_css_vars(&mut o, &d);
    write_file(GeneratedFile {
        dir: out,
        name: "colors.rs",
        content: &o,
    });
}
