// ── regex_patterns.rs ────────────────────────────────────────────────────────

fn generate_regex_patterns(cfg: &std::path::Path, out: &std::path::Path) {
    debug_assert!(cfg.is_dir());
    debug_assert!(out.is_dir());
    let d = eval(&cfg.join("regex_patterns.ncl"));
    let mut o = header("regex_patterns.ncl");
    pushln!(
        o,
        "//! Regex pattern constants for the transformation builder\n"
    );

    pushln!(
        o,
        "#[derive(Debug, Clone, PartialEq)]\npub struct RegexPattern {{\n    pub name: &'static str,\n    pub pattern: &'static str,\n    pub description: &'static str,\n    pub category: &'static str,\n}}\n"
    );
    pushln!(
        o,
        "#[derive(Debug, Clone)]\npub struct RegexBlock {{\n    pub name: &'static str,\n    pub pattern: &'static str,\n    pub description: &'static str,\n}}\n"
    );

    pushln!(o, "pub const COMMON_PATTERNS: &[RegexPattern] = &[");
    for p in canonical_array_items(
        &d["common_patterns"],
        "common_patterns",
        &["category", "name", "pattern"],
    ) {
        pushln!(
            o,
            "    RegexPattern {{ name: \"{}\", pattern: r\"{}\", description: \"{}\", category: \"{}\" }},",
            s(p, "name"),
            s(p, "pattern"),
            s(p, "description"),
            s(p, "category")
        );
    }
    pushln!(o, "];\n");

    pushln!(o, "pub const BUILDING_BLOCKS: &[RegexBlock] = &[");
    for b in canonical_array_items(
        &d["building_blocks"],
        "building_blocks",
        &["name", "pattern"],
    ) {
        pushln!(
            o,
            "    RegexBlock {{ name: \"{}\", pattern: r\"{}\", description: \"{}\" }},",
            s(b, "name"),
            s(b, "pattern"),
            s(b, "description")
        );
    }
    pushln!(o, "];");

    write_file(GeneratedFile {
        dir: out,
        name: "regex_patterns.rs",
        content: &o,
    });
}

// ── error_messages.rs ────────────────────────────────────────────────────────

type FieldPairs = &'static [(&'static str, &'static str)];
type CategorizedFieldPairs = &'static [(&'static str, &'static str, FieldPairs)];

const FILE_ERROR_MESSAGE_FIELDS: FieldPairs = &[
    ("open_excel", "ERR_FAILED_OPEN_EXCEL"),
    ("create_dataframe", "ERR_FAILED_CREATE_DATAFRAME"),
    ("load_data", "ERR_FAILED_LOAD_DATA"),
    ("apply_transformation", "ERR_FAILED_APPLY_TRANSFORMATION"),
    ("apply_transformations", "ERR_FAILED_APPLY_TRANSFORMATIONS"),
];
const STORAGE_ERROR_MESSAGE_FIELDS: FieldPairs = &[
    ("access_localstorage", "ERR_FAILED_ACCESS_LOCALSTORAGE"),
    ("store_item", "ERR_FAILED_STORE_ITEM"),
    ("retrieve_item", "ERR_FAILED_RETRIEVE_ITEM"),
    ("remove_item", "ERR_FAILED_REMOVE_ITEM"),
    ("get_storage_length", "ERR_FAILED_GET_STORAGE_LENGTH"),
    ("clear_storage", "ERR_FAILED_CLEAR_STORAGE"),
];
const PIPELINE_ERROR_MESSAGE_FIELDS: FieldPairs = &[
    ("parse", "ERR_FAILED_PARSE_PIPELINE"),
    ("execute", "ERR_FAILED_EXECUTE_PIPELINE"),
    ("save", "ERR_FAILED_SAVE_PIPELINE"),
    ("export", "ERR_FAILED_EXPORT_PIPELINE"),
];
const VALIDATION_ERROR_MESSAGE_FIELDS: FieldPairs = &[
    ("validate", "ERR_FAILED_VALIDATE"),
    ("failed", "ERR_VALIDATION_FAILED"),
    ("invalid_condition", "ERR_INVALID_CONDITION"),
    ("invalid_regex", "ERR_INVALID_REGEX"),
];
const NODE_ERROR_MESSAGE_FIELDS: FieldPairs = &[
    ("add", "ERR_FAILED_ADD_NODE"),
    ("remove", "ERR_FAILED_REMOVE_NODE"),
    ("update", "ERR_FAILED_UPDATE_NODE"),
    ("not_found", "ERR_NODE_NOT_FOUND"),
];
const COLUMN_ERROR_MESSAGE_FIELDS: FieldPairs = &[
    ("not_found", "ERR_COLUMN_NOT_FOUND"),
    ("duplicate", "ERR_DUPLICATE_COLUMN"),
    ("invalid_type", "ERR_INVALID_COLUMN_TYPE"),
];
const COMMAND_ERROR_MESSAGE_FIELDS: FieldPairs = &[
    ("undo", "ERR_FAILED_UNDO"),
    ("redo", "ERR_FAILED_REDO"),
    ("execution_failed", "ERR_COMMAND_EXECUTION_FAILED"),
];
const CACHE_ERROR_MESSAGE_FIELDS: FieldPairs = &[
    ("write_failed", "ERR_CACHE_WRITE_FAILED"),
    ("read_failed", "ERR_CACHE_READ_FAILED"),
    ("clear_failed", "ERR_CACHE_CLEAR_FAILED"),
];
const EXPORT_ERROR_MESSAGE_FIELDS: FieldPairs = &[
    ("failed", "ERR_EXPORT_FAILED"),
    ("create_failed", "ERR_FAILED_CREATE_EXPORT"),
    ("download_failed", "ERR_FAILED_DOWNLOAD_FILE"),
];
const ERROR_MESSAGE_CATEGORIES: CategorizedFieldPairs = &[
    (
        "file",
        "// File operation errors",
        FILE_ERROR_MESSAGE_FIELDS,
    ),
    ("storage", "// Storage errors", STORAGE_ERROR_MESSAGE_FIELDS),
    (
        "pipeline",
        "// Pipeline errors",
        PIPELINE_ERROR_MESSAGE_FIELDS,
    ),
    (
        "validation",
        "// Validation errors",
        VALIDATION_ERROR_MESSAGE_FIELDS,
    ),
    (
        "node",
        "// Node operation errors",
        NODE_ERROR_MESSAGE_FIELDS,
    ),
    ("column", "// Column errors", COLUMN_ERROR_MESSAGE_FIELDS),
    ("command", "// Command errors", COMMAND_ERROR_MESSAGE_FIELDS),
    ("cache", "// Cache errors", CACHE_ERROR_MESSAGE_FIELDS),
    ("export", "// Export errors", EXPORT_ERROR_MESSAGE_FIELDS),
];

fn emit_field_pairs(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    section: &serde_json::Value,
    pairs: FieldPairs,
) {
    for (json_key, const_name) in pairs {
        pushln!(
            out,
            "pub const {const_name}: &str = \"{}\";",
            s(section, json_key)
        );
    }
}

fn emit_error_message_categories(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    for (category_key, comment, pairs) in ERROR_MESSAGE_CATEGORIES {
        pushln!(out, "{comment}");
        emit_field_pairs(out, &data[*category_key], pairs);
        pushln!(out);
    }
}

fn generate_error_messages(cfg: &std::path::Path, out: &std::path::Path) {
    let d = eval(&cfg.join("error_messages.ncl"));
    let mut o = header("error_messages.ncl");
    emit_error_message_categories(&mut o, &d);
    trim_trailing_blank_lines(&mut o);
    write_file(GeneratedFile {
        dir: out,
        name: "error_messages.rs",
        content: &o,
    });
}
