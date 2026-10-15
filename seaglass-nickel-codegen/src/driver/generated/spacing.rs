// ── spacing.rs ───────────────────────────────────────────────────────────────

const SPACING_FIELDS: &'static [(&'static str, &'static str, &'static str)] = &[
    ("XS", "xs", "Extra small spacing"),
    ("SM", "sm", "Small spacing"),
    ("SM_MD", "sm_md", "Small-medium spacing"),
    ("MD", "md", "Medium spacing"),
    ("LG", "lg", "Large spacing"),
    ("XL", "xl", "Extra large spacing"),
    ("XL2", "xl2", "2x Extra large spacing"),
    ("XL3", "xl3", "3x Extra large spacing"),
    ("XL4", "xl4", "4x Extra large spacing"),
];
const PADDING_MARGIN_ALIAS_LABELS: &'static [&'static str] = &["XS", "SM", "MD", "LG", "XL"];
const RADIUS_FIELDS: &'static [(&'static str, &'static str, &'static str)] = &[
    ("XS", "xs", "Extra small"),
    ("SM", "sm", "Small"),
    ("MD", "md", "Medium"),
    ("LG", "lg", "Large"),
    ("XL", "xl", "Extra large"),
];
const Z_INDEX_FIELDS: &'static [(&'static str, &'static str, &'static str)] = &[
    ("DROPDOWN", "dropdown", "Base level for dropdowns"),
    ("OVERLAY", "overlay", "Mid level for overlays"),
    ("MODAL", "modal", "High level for modals"),
    ("TOOLTIP", "tooltip", "Highest level for tooltips"),
];
const FONT_SIZE_FIELDS: &'static [(&'static str, &'static str, &'static str)] = &[
    ("XS", "xs", "Extra small font"),
    ("SM", "sm", "Small font"),
    ("SM_LG", "sm_lg", "Small-large font"),
    ("SM_MD", "sm_md", "Small-medium font"),
    ("MD_SM", "md_sm", "Medium-small font"),
    ("MD", "md", "Medium font - base size"),
    ("LG", "lg", "Large font"),
    ("XL", "xl", "Extra large font"),
    ("XL2", "xl2", "2x Extra large font"),
    ("XL3", "xl3", "3x Extra large font"),
];
const SPACING_CSS_VAR_LABELS: &'static [&'static str] =
    &["XS", "SM", "SM_MD", "MD", "LG", "XL", "XL2", "XL3", "XL4"];
const RADIUS_CSS_VAR_LABELS: &'static [&'static str] = &["XS", "SM", "MD", "LG", "XL"];
const FONT_SIZE_CSS_VAR_LABELS: &'static [&'static str] =
    &["XS", "SM", "SM_MD", "MD", "LG", "XL", "XL2", "XL3"];

fn emit_spacing_module(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    debug_assert!(!SPACING_FIELDS.is_empty());
    debug_assert!(data.get("spacing").is_some());
    pushln!(
        out,
        "// Generated module name matches the stable downstream import path."
    );
    pushln!(out, "#[allow(clippy::module_inception)]");
    emit_cohesive_constant_namespace_allow(
        out,
        "generated spacing token namespace preserves stable downstream constant paths",
    );
    pushln!(out, "pub mod spacing {{");
    let spacing = &data["spacing"];
    for (label, key, doc) in SPACING_FIELDS {
        let value = i(spacing, key);
        pushln!(out, "    /// {doc} ({value}px)");
        pushln!(out, "    pub const {label}: &str = \"{value}px\";");
        pushln!(out, "    pub const {label}_VALUE: i32 = {value};\n");
    }
    pushln!(out, "}}\n");
}

fn emit_spacing_aliases(out: &mut impl crate::codegen::engine::CodegenOutput, owner_path: &str) {
    for label in PADDING_MARGIN_ALIAS_LABELS {
        pushln!(out, "    pub const {label}: &str = {owner_path}::{label};");
    }
}

fn emit_padding_module(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    pushln!(out, "pub mod padding {{");
    pushln!(out, "    pub const NONE: &str = \"0\";");
    emit_spacing_aliases(out, "super::spacing");
    pushln!(
        out,
        "    pub const BUTTON: &str = \"{}\";",
        s(&data["padding"], "button")
    );
    pushln!(
        out,
        "    pub const INPUT: &str = \"{}\";",
        s(&data["padding"], "input")
    );
    pushln!(out, "    pub const CARD: &str = super::spacing::XL;");
    pushln!(out, "    pub const MODAL: &str = super::spacing::XL2;");
    pushln!(out, "}}\n");
}

fn emit_margin_module(out: &mut impl crate::codegen::engine::CodegenOutput) {
    pushln!(out, "pub mod margin {{");
    pushln!(out, "    pub const NONE: &str = \"0\";");
    emit_spacing_aliases(out, "super::spacing");
    pushln!(out, "    pub const AUTO: &str = \"auto\";");
    pushln!(out, "    pub const SECTION: &str = super::spacing::XL3;");
    pushln!(out, "}}\n");
}

fn emit_radius_module(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    emit_cohesive_constant_namespace_allow(
        out,
        "generated radius token namespace preserves stable downstream constant paths",
    );
    pushln!(out, "pub mod radius {{");
    for (label, key, doc) in RADIUS_FIELDS {
        let value = i(&data["radius"], key);
        pushln!(out, "    /// {doc} radius ({value}px)");
        pushln!(out, "    pub const {label}: &str = \"{value}px\";");
        pushln!(out, "    pub const {label}_VALUE: i32 = {value};\n");
    }
    pushln!(out, "    pub const FULL: &str = \"50%\";");
    pushln!(out, "    pub const NONE: &str = \"0\";");
    pushln!(out, "}}\n");
}

fn emit_z_index_module(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    pushln!(out, "pub mod z_index {{");
    for (label, key, doc) in Z_INDEX_FIELDS {
        let value = i(&data["z_index"], key);
        pushln!(out, "    /// {doc}");
        pushln!(out, "    pub const {label}: &str = \"{value}\";");
        pushln!(out, "    pub const {label}_VALUE: i32 = {value};\n");
    }
    pushln!(out, "}}\n");
}

fn emit_font_size_module(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    emit_cohesive_constant_namespace_allow(
        out,
        "generated font-size token namespace preserves stable downstream constant paths",
    );
    pushln!(out, "pub mod font_size {{");
    for (label, key, doc) in FONT_SIZE_FIELDS {
        let value = i(&data["font_size"], key);
        pushln!(out, "    /// {doc} ({value}px)");
        pushln!(out, "    pub const {label}: &str = \"{value}px\";");
        pushln!(out, "    pub const {label}_VALUE: i32 = {value};\n");
    }
    pushln!(out, "}}\n");
}

fn emit_spacing_css_vars(out: &mut impl crate::codegen::engine::CodegenOutput) {
    debug_assert!(!SPACING_CSS_VAR_LABELS.is_empty());
    debug_assert!(!RADIUS_CSS_VAR_LABELS.is_empty());
    emit_cohesive_constant_namespace_allow(
        out,
        "generated CSS variable families preserve stable nested downstream constant paths",
    );
    pushln!(out, "pub mod css_vars {{");
    pushln!(out, "    pub mod spacing {{");
    for label in SPACING_CSS_VAR_LABELS {
        let var = label.to_lowercase().replace('_', "-");
        pushln!(
            out,
            "        pub const {label}: &str = \"var(--spacing-{var})\";"
        );
    }
    pushln!(out, "    }}\n    pub mod radius {{");
    for label in RADIUS_CSS_VAR_LABELS {
        pushln!(
            out,
            "        pub const {label}: &str = \"var(--radius-{})\";",
            label.to_lowercase()
        );
    }
    pushln!(out, "    }}\n    pub mod font_size {{");
    for label in FONT_SIZE_CSS_VAR_LABELS {
        let var = label.to_lowercase().replace('_', "-");
        pushln!(
            out,
            "        pub const {label}: &str = \"var(--font-size-{var})\";"
        );
    }
    pushln!(out, "    }}\n}}");
}

fn generate_spacing(cfg: &std::path::Path, out: &std::path::Path) {
    let d = eval(&cfg.join("spacing.ncl"));
    let mut o = header("spacing.ncl");
    emit_spacing_module(&mut o, &d);
    emit_padding_module(&mut o, &d);
    emit_margin_module(&mut o);
    emit_radius_module(&mut o, &d);
    emit_z_index_module(&mut o, &d);
    emit_font_size_module(&mut o, &d);
    emit_spacing_css_vars(&mut o);
    write_file(GeneratedFile {
        dir: out,
        name: "spacing.rs",
        content: &o,
    });
}
