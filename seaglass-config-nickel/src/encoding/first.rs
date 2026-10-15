const MAPPING_STDLIB_IMPORT: &str = "let M = import \"mappings.ncl\" in\n\n";
const MAPPING_STDLIB_PREFIX: &str = "M";
const MAPPING_ITEM_INDENT: u32 = 2;
const RECORD_FIELD_INDENT: u32 = 1;
const RENAME_COLUMN_TRANSFORM: &str = "RenameColumn";
const RENAME_MAPPING_ALIAS: &str = "Rename";

// ═══════════════════════════════════════════════════════════════════════════
// Public API
// ═══════════════════════════════════════════════════════════════════════════

/// Serialize any serde-compatible value to Nickel using stdlib helpers.
pub fn pipeline_to_nickel_with_stdlib<T: serde::Serialize>(
    pipeline: &T,
) -> Result<String, seaglass_nickel_eval::NickelError> {
    let serialized_value = serde_json::to_value(pipeline).map_err(|e| {
        seaglass_nickel_eval::NickelError::Serialization {
            message: e.to_string(),
            context: Some("pipeline".to_string()),
        }
    })?;
    Ok(emit_pipeline_with_stdlib(&serialized_value))
}

/// Serialize a MappingDocument to idiomatic Nickel using `mappings.ncl` helpers.
///
/// Generates `M.rename "src" "tgt"`, `M.lower "src" "tgt"` etc. when the
/// field mapping matches stdlib helpers. Falls back to flat records otherwise.
pub fn mapping_to_nickel_with_stdlib<T: serde::Serialize>(
    mapping: &T,
) -> Result<String, seaglass_nickel_eval::NickelError> {
    let serialized_value = serde_json::to_value(mapping).map_err(|e| {
        seaglass_nickel_eval::NickelError::Serialization {
            message: e.to_string(),
            context: Some("mapping".to_string()),
        }
    })?;
    Ok(emit_mapping_with_stdlib(&serialized_value))
}

// ═══════════════════════════════════════════════════════════════════════════
// Classification engine
// ═══════════════════════════════════════════════════════════════════════════

/// How to extract a parameter value from the transform's params JSON object.
#[derive(Clone, Copy)]
enum ParamExtract {
    /// Extract params[key] as a string → `StdlibArg::Str`.
    Str(&'static str),
    /// Extract params[key], parse as i64 → `StdlibArg::Int`.
    Int(&'static str),
}

/// An argument value extracted from transform params.
#[derive(Debug, Clone, PartialEq, Eq)]
enum StdlibArg {
    Str(String),
    Int(i64),
}

/// A resolved stdlib call: function name + extracted arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
struct StdlibCall {
    fn_name: &'static str,
    args: Vec<StdlibArg>,
}

/// A pipeline transform classified for stdlib emission.
struct TransformCall {
    column: String,
    call: StdlibCall,
}

/// A mapping field classified for stdlib emission.
#[derive(Debug, Clone, PartialEq, Eq)]
struct MappingCall {
    source_field: String,
    target_field: String,
    call: StdlibCall,
}

/// Why a mapping field must fall back to raw record emission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MappingFallbackReason {
    MissingSourceField,
    MissingTargetField,
    MissingTransformationType,
    ConditionalField,
    OutputMode,
    UnknownTransformation,
    UnsupportedMappingFunction,
    MissingOrInvalidArgument,
}

/// The classifier fact consumed by the mapping emitter.
#[derive(Debug, Clone, PartialEq, Eq)]
enum MappingClassification {
    Stdlib(MappingCall),
    Fallback(MappingFallbackReason),
}

impl MappingClassification {
    fn is_stdlib(&self) -> bool {
        matches!(self, Self::Stdlib(_))
    }
}

fn is_documented_mapping_fallback(reason: MappingFallbackReason) -> bool {
    matches!(
        reason,
        MappingFallbackReason::MissingSourceField
            | MappingFallbackReason::MissingTargetField
            | MappingFallbackReason::MissingTransformationType
            | MappingFallbackReason::ConditionalField
            | MappingFallbackReason::OutputMode
            | MappingFallbackReason::UnknownTransformation
            | MappingFallbackReason::UnsupportedMappingFunction
            | MappingFallbackReason::MissingOrInvalidArgument
    )
}

#[derive(Clone, Copy)]
struct SequencePosition {
    item_index: usize,
    item_count: usize,
}

const fn has_following_item(position: SequencePosition) -> bool {
    debug_assert!(position.item_index < position.item_count);
    position.item_index.saturating_add(1) < position.item_count
}

/// Declarative mapping from transformation type names to stdlib function names.
///
/// Each entry: `(type_name, pipeline_fn, mapping_fn, param_specs)`.
/// Empty string for `pipeline_fn` or `mapping_fn` means not available in
/// that context. Adding a new transformation type = one new entry here.
const TRANSFORM_TABLE: &[(&str, &str, &str, &[ParamExtract])] = &[
    // String operations
    ("UpperCase", "upper", "upper", &[]),
    ("LowerCase", "lower", "lower", &[]),
    ("Trim", "trim", "trim", &[]),
    ("Length", "length", "length", &[]),
    ("Capitalize", "capitalize", "capitalize", &[]),
    ("NormalizeWhitespace", "normalize_ws", "normalize_ws", &[]),
    (
        "RemoveNonAlphanumeric",
        "remove_non_alnum",
        "remove_non_alnum",
        &[],
    ),
    (
        "Substring",
        "substring",
        "substring",
        &[ParamExtract::Int("start"), ParamExtract::Int("length")],
    ),
    (
        "RegexReplace",
        "replace",
        "regex_replace",
        &[
            ParamExtract::Str("pattern"),
            ParamExtract::Str("replacement"),
        ],
    ),
    (
        "Split",
        "split",
        "split",
        &[ParamExtract::Str("delimiter"), ParamExtract::Int("index")],
    ),
    (
        "ValueMap",
        "value_map",
        "value_map",
        &[ParamExtract::Str("mappings"), ParamExtract::Str("default")],
    ),
    // Numeric operations
    (
        "Round",
        "round",
        "round",
        &[ParamExtract::Int("decimal_places")],
    ),
    ("Ceil", "ceil", "ceil", &[]),
    ("Floor", "floor", "floor", &[]),
    ("Abs", "abs", "abs", &[]),
    ("Add", "add", "", &[ParamExtract::Str("value")]),
    ("Subtract", "subtract", "", &[ParamExtract::Str("value")]),
    ("Multiply", "multiply", "", &[ParamExtract::Str("value")]),
    ("Divide", "divide", "", &[ParamExtract::Str("value")]),
    // DateTime operations
    (
        "ParseDate",
        "parse_date",
        "parse_date",
        &[ParamExtract::Str("format")],
    ),
    (
        "FormatDate",
        "format_date",
        "format_date",
        &[ParamExtract::Str("format")],
    ),
    (
        "AddDays",
        "add_days",
        "add_days",
        &[ParamExtract::Int("days")],
    ),
    ("ExtractYear", "extract_year", "extract_year", &[]),
    ("ExtractMonth", "extract_month", "extract_month", &[]),
    ("ExtractDay", "extract_day", "extract_day", &[]),
    // Column / type operations
    (
        "RenameColumn",
        "rename_col",
        "rename",
        &[ParamExtract::Str("new_name")],
    ),
    ("Rename", "", "rename", &[]), // Mapping-only alias
    (
        "FillNull",
        "fill_null",
        "fill_null",
        &[ParamExtract::Str("default")],
    ),
    ("ToString", "to_string", "to_string", &[]),
    ("ToInt", "to_int", "to_int", &[]),
    ("ToFloat", "to_float", "to_float", &[]),
    // Computed columns
    (
        "ComputedColumn",
        "computed_column",
        "computed_column",
        &[
            ParamExtract::Str("expression"),
            ParamExtract::Str("output_column"),
        ],
    ),
    // Data operations
    (
        "ConditionalSplit",
        "conditional_split",
        "",
        &[ParamExtract::Str("where_clause")],
    ),
];
