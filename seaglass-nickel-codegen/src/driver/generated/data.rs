// ── data_constants.rs ────────────────────────────────────────────────────────

type DataStringSectionPairs = &'static [(&'static str, &'static [&'static str], FieldPairs)];

const DATA_STRING_SECTIONS: DataStringSectionPairs = &[
    (
        "// Common column names",
        &["column_names"],
        &[
            ("COL_ID", "id"),
            ("COL_NAME", "name"),
            ("COL_TYPE", "type"),
            ("COL_VALUE", "value"),
            ("COL_STATUS", "status"),
            ("COL_CREATED_AT", "created_at"),
            ("COL_UPDATED_AT", "updated_at"),
            ("COL_TIMESTAMP", "timestamp"),
            ("COL_DATE", "date"),
            ("COL_AMOUNT", "amount"),
            ("COL_DESCRIPTION", "description"),
            ("COL_CATEGORY", "category"),
            ("COL_COUNT", "count"),
            ("COL_INDEX", "index"),
            ("COL_ERROR", "error"),
            ("COL_MESSAGE", "message"),
        ],
    ),
    (
        "// Data type strings",
        &["data_types"],
        &[
            ("TYPE_STRING", "string"),
            ("TYPE_INT", "int"),
            ("TYPE_FLOAT", "float"),
            ("TYPE_BOOL", "bool"),
            ("TYPE_DATE", "date"),
            ("TYPE_DATETIME", "datetime"),
            ("TYPE_UNKNOWN", "unknown"),
        ],
    ),
    (
        "// Common data formats",
        &["date_formats"],
        &[
            ("DATE_FORMAT_ISO", "iso"),
            ("DATETIME_FORMAT_ISO", "datetime_iso"),
            ("DATE_FORMAT_US", "us"),
            ("DATE_FORMAT_EU", "eu"),
        ],
    ),
    (
        "// File extensions",
        &["file_extensions"],
        &[
            ("EXT_CSV", "csv"),
            ("EXT_JSON", "json"),
            ("EXT_PARQUET", "parquet"),
            ("EXT_EXCEL", "excel"),
            ("EXT_EXCEL_OLD", "excel_old"),
            ("EXT_TOML", "toml"),
        ],
    ),
    (
        "// MIME types",
        &["mime_types"],
        &[
            ("MIME_CSV", "csv"),
            ("MIME_JSON", "json"),
            ("MIME_PARQUET", "parquet"),
            ("MIME_EXCEL", "excel"),
            ("MIME_TOML", "toml"),
        ],
    ),
];
const DEFAULT_VALUE_FIELDS: FieldPairs = &[
    ("DEFAULT_DELIMITER", "delimiter"),
    ("DEFAULT_NULL_VALUE", "null_value"),
    ("DEFAULT_TRUE_VALUE", "true_value"),
    ("DEFAULT_FALSE_VALUE", "false_value"),
];
const VALIDATION_LIMIT_FIELDS: FieldPairs = &[
    ("MAX_COLUMN_NAME_LENGTH", "max_column_name_length"),
    ("MAX_STRING_LENGTH", "max_string_length"),
    ("MAX_DECIMAL_PLACES", "max_decimal_places"),
    (
        "DATAFRAME_HASH_ROW_THRESHOLD",
        "dataframe_hash_row_threshold",
    ),
    ("MAX_CACHE_STRING_LENGTH", "max_cache_string_length"),
];
const SAMPLE_DATA_ARRAY_FIELDS: FieldPairs = &[
    ("SAMPLE_DATA_DEPARTMENTS", "departments"),
    ("SAMPLE_DATA_CITIES", "cities"),
];
const TRANSFORM_CATEGORY_FIELDS: FieldPairs = &[
    ("TRANSFORM_CATEGORY_TEXT", "text"),
    ("TRANSFORM_CATEGORY_NUMERIC", "numeric"),
    ("TRANSFORM_CATEGORY_DATE", "date"),
    ("TRANSFORM_CATEGORY_LOGICAL", "logical"),
    ("TRANSFORM_CATEGORY_DATA", "data"),
];
const COMMON_PATTERN_FIELDS: FieldPairs = &[
    ("PATTERN_EMAIL", "email"),
    ("PATTERN_PHONE_US", "phone_us"),
    ("PATTERN_ZIP_US", "zip_us"),
    ("PATTERN_URL", "url"),
    ("PATTERN_ALPHANUMERIC", "alphanumeric"),
];

fn emit_data_string_sections(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    for (comment, parent, pairs) in DATA_STRING_SECTIONS {
        pushln!(out, "{comment}");
        crate::codegen::engine::emit_str_pairs(pairs, data, parent, out);
        pushln!(out);
    }
}

fn emit_default_chars(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    defaults: &serde_json::Value,
) {
    let quote_char = s(defaults, "quote_char");
    let escape_char = s(defaults, "escape_char");
    pushln!(
        out,
        "pub const DEFAULT_QUOTE_CHAR: char = '{}';",
        quote_char.replace('\'', "\\'")
    );
    pushln!(
        out,
        "pub const DEFAULT_ESCAPE_CHAR: char = '{}';",
        escape_char.replace('\\', "\\\\")
    );
}

fn emit_default_values(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    pushln!(out, "// Default values");
    crate::codegen::engine::emit_str_pairs(DEFAULT_VALUE_FIELDS, data, &["defaults"], out);
    emit_default_chars(out, &data["defaults"]);
    pushln!(out);
}

fn emit_validation_limits(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    pushln!(out, "// Validation constants");
    crate::codegen::engine::emit_int_pairs(
        VALIDATION_LIMIT_FIELDS,
        data,
        &["limits"],
        out,
        "usize",
    );
    pushln!(out);
}

struct SampleDataArraySpec<'a> {
    label: &'a str,
    key: &'a str,
}

fn emit_sample_data_array(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    sample_data: &serde_json::Value,
    spec: SampleDataArraySpec<'_>,
) {
    let items: Vec<String> = canonical_string_items(&sample_data[spec.key], spec.key)
        .into_iter()
        .map(|value| format!("\"{value}\""))
        .collect();
    pushln!(
        out,
        "pub const {}: &[&str] = &[{}];",
        spec.label,
        items.join(", ")
    );
}

fn emit_sample_data_constants(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    let sample_data = &data["sample_data"];
    pushln!(out, "// Sample data constants");
    pushln!(
        out,
        "pub const SAMPLE_DATA_SMALL_ROWS: usize = {};",
        i(sample_data, "small_rows")
    );
    pushln!(
        out,
        "pub const SAMPLE_DATA_LARGE_ROWS: usize = {};",
        i(sample_data, "large_rows")
    );
    for (label, key) in SAMPLE_DATA_ARRAY_FIELDS {
        emit_sample_data_array(out, sample_data, SampleDataArraySpec { label, key });
    }
    pushln!(out);
}

fn emit_transform_categories(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    pushln!(out, "// Transformation categories");
    crate::codegen::engine::emit_str_pairs(
        TRANSFORM_CATEGORY_FIELDS,
        data,
        &["transform_categories"],
        out,
    );
    pushln!(out);
}

fn emit_common_patterns(
    out: &mut impl crate::codegen::engine::CodegenOutput,
    data: &serde_json::Value,
) {
    pushln!(out, "// Common patterns");
    for (const_name, key) in COMMON_PATTERN_FIELDS {
        pushln!(
            out,
            "pub const {const_name}: &str = r\"{}\";",
            s(&data["patterns"], key)
        );
    }
}

fn generate_data_constants(cfg: &std::path::Path, out: &std::path::Path) {
    let d = eval(&cfg.join("data_constants.ncl"));
    let mut o = header("data_constants.ncl");
    emit_data_string_sections(&mut o, &d);
    emit_default_values(&mut o, &d);
    emit_validation_limits(&mut o, &d);
    emit_sample_data_constants(&mut o, &d);
    emit_transform_categories(&mut o, &d);
    emit_common_patterns(&mut o, &d);
    write_file(GeneratedFile {
        dir: out,
        name: "data_constants.rs",
        content: &o,
    });
}
