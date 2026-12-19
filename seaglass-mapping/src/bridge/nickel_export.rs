//! Functional core: pure Nickel export logic for mapping transformations.
//!
//! Produces Nickel source using stdlib helpers (M.rename, M.split, etc.)
//! for readable, composable output files.

use seaglass_types::pipeline::Transformation;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy)]
struct NickelCallInput<'a> {
    type_name: &'a str,
    column: &'a str,
}

type TransformationParams<'a> = Option<&'a HashMap<String, String>>;

/// Generate Nickel source for mapping transformations using stdlib helpers.
///
/// Functional core: pure conversion, no I/O.
/// Parallel API to `generate_export_nickel()` for easy format toggling.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::usize_in_public_api,
        reason = "selection indexes refer to caller-owned transformation slices"
    )
)]
pub fn generate_export_nickel(
    node_name: String,
    transformations: &[(usize, Transformation)],
    selected: &HashSet<usize>,
) -> String {
    debug_assert!(!node_name.is_empty());
    debug_assert!(transformations
        .iter()
        .all(|(_, transformation)| !transformation.column.contains('\0')));

    let stdlib = seaglass_config_nickel::stdlib::MAPPINGS;
    let mut mapping_calls = Vec::with_capacity(transformations.len());

    for (idx, transformation) in transformations {
        if !selected.is_empty() && !selected.contains(idx) {
            continue;
        }
        mapping_calls.push(transformation_to_nickel_call(transformation));
    }

    let mappings_str = if mapping_calls.is_empty() {
        "    # No mappings selected".to_string()
    } else {
        mapping_calls
            .iter()
            .map(|call| format!("    {call},"))
            .collect::<Vec<_>>()
            .join("\n")
    };

    let escaped_name = escape_ncl_string(&format!("{node_name} Mappings"));
    let escaped_desc = escape_ncl_string(&format!(
        "Mapping transformations exported from node '{node_name}'"
    ));

    format!(
        r#"let M = {stdlib} in
{{
  metadata = {{ name = "{escaped_name}", version = "1.0", description = "{escaped_desc}" }},
  source = {{ format = "csv" }},
  target = {{ format = "csv" }},
  mappings = [
{mappings_str}
  ],
}}"#
    )
}

/// Convert a single Transformation to a Nickel stdlib call string.
///
/// Maps known transformation types to their corresponding `M.*` helper.
/// Falls back to a plain Nickel record for unmapped types.
fn transformation_to_nickel_call(transformation: &Transformation) -> String {
    debug_assert!(!transformation.column.contains('\0'));
    debug_assert!(!transformation.description.contains('\0'));

    let type_str = transformation.type_name.to_string();
    let column = &transformation.column;
    let params = transformation.params.as_ref();
    let input = NickelCallInput {
        type_name: &type_str,
        column,
    };

    match type_str.as_str() {
        "Rename" | "RenameColumn" => transformation_to_nickel_call_rename(column, params),
        "UpperCase" | "LowerCase" | "Trim" | "Length" => {
            transformation_to_nickel_call_string_ops(input, params)
        }
        "Split" | "RegexReplace" | "ParseDate" => {
            transformation_to_nickel_call_parse_split(input, params)
        }
        "ValueMap" | "Concatenate" => transformation_to_nickel_call_aggregates(input, params),
        _ => transformation_to_nickel_call_fallback(input, params),
    }
}

/// Handle rename transformations.
fn transformation_to_nickel_call_rename(column: &str, params: TransformationParams<'_>) -> String {
    let target = params
        .and_then(|p| p.get("new_name").or(p.get("target_field")))
        .map(|s| s.as_str())
        .unwrap_or(column);
    format!(
        "M.rename \"{}\" \"{}\"",
        escape_ncl_string(column),
        escape_ncl_string(target)
    )
}

/// Handle string operation transformations (UpperCase, LowerCase, Trim, Length).
fn transformation_to_nickel_call_string_ops(
    input: NickelCallInput<'_>,
    params: TransformationParams<'_>,
) -> String {
    debug_assert!(!input.type_name.is_empty());
    debug_assert!(!input.column.contains('\0'));

    let target = params
        .and_then(|p| p.get("target_field"))
        .map(|s| s.as_str())
        .unwrap_or(input.column);

    let operation = match input.type_name {
        "UpperCase" => "upper",
        "LowerCase" => "lower",
        "Trim" => "trim",
        "Length" => "length",
        _ => "unknown",
    };

    format!(
        "M.{} \"{}\" \"{}\"",
        operation,
        escape_ncl_string(input.column),
        escape_ncl_string(target)
    )
}

/// Handle parsing and splitting transformations.
fn transformation_to_nickel_call_parse_split(
    input: NickelCallInput<'_>,
    params: TransformationParams<'_>,
) -> String {
    debug_assert!(!input.type_name.is_empty());
    debug_assert!(!input.column.contains('\0'));

    let target = params
        .and_then(|p| p.get("target_field"))
        .map(|s| s.as_str())
        .unwrap_or(input.column);

    match input.type_name {
        "Split" => {
            let sep = params
                .and_then(|p| p.get("delimiter"))
                .map(|s| s.as_str())
                .unwrap_or(" ");
            let n = params
                .and_then(|p| p.get("index"))
                .map(|s| s.as_str())
                .unwrap_or("0");
            format!(
                "M.split \"{}\" \"{}\" \"{}\" {}",
                escape_ncl_string(input.column),
                escape_ncl_string(target),
                escape_ncl_string(sep),
                n
            )
        }
        "RegexReplace" => {
            let pattern = params
                .and_then(|p| p.get("pattern"))
                .map(|s| s.as_str())
                .unwrap_or("");
            let replacement = params
                .and_then(|p| p.get("replacement"))
                .map(|s| s.as_str())
                .unwrap_or("");
            format!(
                "M.regex_replace \"{}\" \"{}\" \"{}\" \"{}\"",
                escape_ncl_string(input.column),
                escape_ncl_string(target),
                escape_ncl_string(pattern),
                escape_ncl_string(replacement)
            )
        }
        "ParseDate" => {
            let format_str = params
                .and_then(|p| p.get("format"))
                .map(|s| s.as_str())
                .unwrap_or("%Y-%m-%d");
            format!(
                "M.parse_date \"{}\" \"{}\" \"{}\"",
                escape_ncl_string(input.column),
                escape_ncl_string(target),
                escape_ncl_string(format_str)
            )
        }
        _ => format!("# Unknown parse/split operation: {}", input.type_name),
    }
}

/// Handle aggregate and complex transformations.
fn transformation_to_nickel_call_aggregates(
    input: NickelCallInput<'_>,
    params: TransformationParams<'_>,
) -> String {
    debug_assert!(!input.type_name.is_empty());
    debug_assert!(!input.column.contains('\0'));

    let target = params
        .and_then(|p| p.get("target_field"))
        .map(|s| s.as_str())
        .unwrap_or(input.column);

    match input.type_name {
        "ValueMap" => transformation_to_nickel_value_map(input, params, target),
        "Concatenate" => {
            let Some(other_column) = params.and_then(|p| p.get("other_column")) else {
                return raw_mapping_record(input, params, target);
            };
            if input.column.trim().is_empty()
                || other_column.trim().is_empty()
                || params.is_some_and(|p| p.keys().any(|key| {
                    !matches!(key.as_str(), "other_column" | "separator" | "target_field")
                }))
            {
                return raw_mapping_record(input, params, target);
            }
            let separator = params
                .and_then(|p| p.get("separator"))
                .map_or("", String::as_str);
            format!(
                "M.concat [\"{}\", \"{}\"] \"{}\" \"{}\"",
                escape_ncl_string(input.column),
                escape_ncl_string(other_column),
                escape_ncl_string(target),
                escape_ncl_string(separator)
            )
        }
        _ => format!("# Unknown aggregate operation: {}", input.type_name),
    }
}

/// ValueMap uses the helper only when its entire mapping is string-to-string.
/// Preserve the JSON string verbatim in a raw record for other value types,
/// malformed JSON, absent arguments, and extra parameters.
fn transformation_to_nickel_value_map(
    input: NickelCallInput<'_>,
    params: TransformationParams<'_>,
    target: &str,
) -> String {
    let Some(params) = params else {
        return raw_mapping_record(input, None, target);
    };
    let (Some(json), Some(default)) = (params.get("mappings"), params.get("default")) else {
        return raw_mapping_record(input, Some(params), target);
    };
    if params.keys().any(|key| !matches!(key.as_str(), "target_field" | "mappings" | "default")) {
        return raw_mapping_record(input, Some(params), target);
    }
    let Ok(mappings) = serde_json::from_str::<std::collections::BTreeMap<String, String>>(json)
    else {
        return raw_mapping_record(input, Some(params), target);
    };
    let mut fields = String::new();
    for (key, value) in mappings {
        if !fields.is_empty() {
            fields.push_str(", ");
        }
        fields.push('"');
        fields.push_str(&escape_ncl_string(&key));
        fields.push_str("\" = \"");
        fields.push_str(&escape_ncl_string(&value));
        fields.push('"');
    }
    format!(
        "M.value_map \"{}\" \"{}\" {{ {fields} }} \"{}\"",
        escape_ncl_string(input.column),
        escape_ncl_string(target),
        escape_ncl_string(default)
    )
}

/// Unlike the generic fallback, retain the destination override and quote
/// arbitrary parameter names. `target_field` in a Transformation is metadata,
/// not a MappingDocument parameter.
fn raw_mapping_record(
    input: NickelCallInput<'_>,
    params: TransformationParams<'_>,
    target: &str,
) -> String {
    let mut record = format!(
        "{{ source_field = \"{}\", target_field = \"{}\", transformation_type = \"{}\"",
        escape_ncl_string(input.column),
        escape_ncl_string(target),
        escape_ncl_string(input.type_name)
    );
    if let Some(params) = params {
        let mut fields: Vec<_> = params
            .iter()
            .filter(|(key, _)| key.as_str() != "target_field")
            .collect();
        fields.sort_unstable_by_key(|(left, _)| *left);
        record.push_str(", params = {");
        for (index, (key, value)) in fields.iter().enumerate() {
            if index != 0 {
                record.push(',');
            }
            record.push_str(" \"");
            record.push_str(&escape_ncl_string(key));
            record.push_str("\" = \"");
            record.push_str(&escape_ncl_string(value));
            record.push('"');
        }
        record.push_str(" }");
    }
    record.push_str(" }");
    record
}

/// Generate fallback Nickel record for unknown transformation types.
fn transformation_to_nickel_call_fallback(
    input: NickelCallInput<'_>,
    params: TransformationParams<'_>,
) -> String {
    debug_assert!(!input.type_name.is_empty());
    debug_assert!(!input.column.contains('\0'));

    let mut record_fields = vec![
        format!("source_field = \"{}\"", escape_ncl_string(input.column)),
        format!("target_field = \"{}\"", escape_ncl_string(input.column)),
        format!(
            "transformation_type = \"{}\"",
            escape_ncl_string(input.type_name)
        ),
    ];
    if let Some(p) = params {
        let param_fields: Vec<String> = p
            .iter()
            .map(|(k, v)| format!("{k} = \"{}\"", escape_ncl_string(v)))
            .collect();
        if !param_fields.is_empty() {
            record_fields.push(format!("params = {{ {} }}", param_fields.join(", ")));
        }
    }
    format!("{{ {} }}", record_fields.join(", "))
}

/// Escape a string for Nickel, including interpolation and control characters.
fn escape_ncl_string(s: &str) -> String {
    let mut escaped = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            '%' => escaped.push_str("\\%"),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            c if c.is_control() => escaped.push_str(&format!("\\u{{{:04X}}}", c as u32)),
            c => escaped.push(c),
        }
    }
    escaped
}
