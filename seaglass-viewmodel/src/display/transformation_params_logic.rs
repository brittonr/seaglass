//! Pure functions for parsing and serializing transformation parameter strings.
//!
//! Functional core: no I/O, no framework dependencies.
//! Converts between the legacy string parameter format and HashMap<String, String>.

use std::collections::HashMap;

#[derive(Debug, Clone, Copy)]
struct ParamEntry<'a> {
    key: &'a str,
    value: &'a str,
}

#[derive(Debug, Clone, Copy)]
struct PositionalPairSpec<'a> {
    params_str: &'a str,
    first_key: &'a str,
    second_key: &'a str,
}

/// Input strings for parsing legacy transformation parameters.
#[derive(Debug, Clone, Copy)]
pub struct ParseParamsInput<'a> {
    pub transformation_type: &'a str,
    pub params_str: &'a str,
    pub separator_str: &'a str,
}

fn insert_if_non_empty(params_map: &mut HashMap<String, String>, entry: ParamEntry<'_>) {
    if !entry.value.is_empty() {
        params_map.insert(entry.key.to_string(), entry.value.to_string());
    }
}

fn insert_key_value_pairs(params_map: &mut HashMap<String, String>, params_str: &str) {
    for part in params_str.split(',') {
        if let Some((key, value)) = part.split_once('=') {
            params_map.insert(key.trim().to_string(), value.trim().to_string());
        }
    }
}

fn insert_positional_pair(params_map: &mut HashMap<String, String>, spec: PositionalPairSpec<'_>) {
    let mut parts = spec.params_str.split(',');
    if let (Some(first_value), Some(second_value)) = (parts.next(), parts.next()) {
        params_map.insert(spec.first_key.to_string(), first_value.trim().to_string());
        params_map.insert(spec.second_key.to_string(), second_value.trim().to_string());
    }
}

fn insert_where_clause(params_map: &mut HashMap<String, String>, params_str: &str) {
    insert_if_non_empty(
        params_map,
        ParamEntry {
            key: "where_clause",
            value: params_str,
        },
    );
}

fn insert_replace_pair(params_map: &mut HashMap<String, String>, params_str: &str) {
    insert_positional_pair(
        params_map,
        PositionalPairSpec {
            params_str,
            first_key: "from",
            second_key: "to",
        },
    );
}

fn insert_concatenate_params(
    params_map: &mut HashMap<String, String>,
    input: ParseParamsInput<'_>,
) {
    insert_if_non_empty(
        params_map,
        ParamEntry {
            key: "other_column",
            value: input.params_str,
        },
    );
    insert_if_non_empty(
        params_map,
        ParamEntry {
            key: "separator",
            value: input.separator_str,
        },
    );
}

fn insert_decimals(params_map: &mut HashMap<String, String>, params_str: &str) {
    insert_if_non_empty(
        params_map,
        ParamEntry {
            key: "decimals",
            value: params_str,
        },
    );
}

fn insert_value(params_map: &mut HashMap<String, String>, params_str: &str) {
    insert_if_non_empty(
        params_map,
        ParamEntry {
            key: "value",
            value: params_str,
        },
    );
}

fn insert_substring_pair(params_map: &mut HashMap<String, String>, params_str: &str) {
    insert_positional_pair(
        params_map,
        PositionalPairSpec {
            params_str,
            first_key: "start",
            second_key: "length",
        },
    );
}

fn insert_mappings(params_map: &mut HashMap<String, String>, params_str: &str) {
    insert_if_non_empty(
        params_map,
        ParamEntry {
            key: "mappings",
            value: params_str,
        },
    );
}

fn insert_expression(params_map: &mut HashMap<String, String>, params_str: &str) {
    insert_if_non_empty(
        params_map,
        ParamEntry {
            key: "expression",
            value: params_str,
        },
    );
}

/// Parse the old params string format into HashMap for dynamic form.
///
/// Each transformation type has its own serialization convention (comma-separated,
/// key=value pairs, JSON, etc.). This function normalizes them all to a uniform
/// HashMap representation.
pub fn parse_params_string(input: ParseParamsInput<'_>) -> HashMap<String, String> {
    let mut params_map = HashMap::new();
    let params_str = input.params_str;
    // New Add forms send lossless JSON: commas, equals signs, and a literal
    // single-space fill character are values, not delimiters.
    if params_str.trim_start().starts_with('{') {
        return serde_json::from_str(params_str).unwrap_or_default();
    }

    match input.transformation_type {
        "Filter" => insert_where_clause(&mut params_map, params_str),
        "Replace" if params_str.contains('=') => {
            insert_key_value_pairs(&mut params_map, params_str);
        }
        "Replace" => insert_replace_pair(&mut params_map, params_str),
        "Concatenate" => insert_concatenate_params(&mut params_map, input),
        "Round" => insert_decimals(&mut params_map, params_str),
        "Add" | "Subtract" | "Multiply" | "Divide" => insert_value(&mut params_map, params_str),
        "Substring" => insert_substring_pair(&mut params_map, params_str),
        "ValueMap" => insert_mappings(&mut params_map, params_str),
        "ValueMapExpr" => insert_expression(&mut params_map, params_str),
        _ if params_str.contains('=') => insert_key_value_pairs(&mut params_map, params_str),
        _ => insert_value(&mut params_map, params_str),
    }

    debug_assert!(params_map.len() <= params_map.capacity());
    let n = params_str.len().saturating_add(input.separator_str.len());
    debug_assert!(params_map.len() <= n.saturating_add(1));

    params_map
}

/// Convert HashMap back to the string format expected by TransformationFactory.
///
/// Returns (params_string, optional_separator_string).
pub fn serialize_params(
    transformation_type: &str,
    params: &HashMap<String, String>,
) -> (String, Option<String>) {
    match transformation_type {
        "Filter" => {
            let params_str = params.get("where_clause").cloned().unwrap_or_default();
            (params_str, None)
        }
        "Replace" => {
            let params_str = if let (Some(from), Some(to)) = (params.get("from"), params.get("to"))
            {
                format!("{from},{to}")
            } else {
                String::new()
            };
            (params_str, None)
        }
        "Concatenate" => {
            let params_str = params.get("other_column").cloned().unwrap_or_default();
            let separator = params.get("separator").cloned();
            (params_str, separator)
        }
        "Round" => {
            let params_str = params.get("decimals").cloned().unwrap_or_default();
            (params_str, None)
        }
        "Add" | "Subtract" | "Multiply" | "Divide" => {
            let params_str = params.get("value").cloned().unwrap_or_default();
            (params_str, None)
        }
        "Substring" => {
            let start = params.get("start").cloned().unwrap_or_default();
            let span = params.get("length").cloned().unwrap_or_default();
            let params_str = format!("{start},{span}");
            (params_str, None)
        }
        "ValueMap" => {
            let params_str = params.get("mappings").cloned().unwrap_or_default();
            (params_str, None)
        }
        "ValueMapExpr" => {
            let params_str = params.get("expression").cloned().unwrap_or_default();
            (params_str, None)
        }
        _ => {
            let params_str = if params.len() == 1 && params.contains_key("value") {
                params.get("value").cloned().unwrap_or_default()
            } else {
                let mut entries: Vec<_> = params.iter().collect();
                entries.sort_unstable_by_key(|(left, _)| *left);
                entries
                    .into_iter()
                    .map(|(k, v)| format!("{k}={v}"))
                    .collect::<Vec<_>>()
                    .join(",")
            };
            (params_str, None)
        }
    }
}

/// Serialize dynamic registry forms without the legacy comma-delimited loss.
pub fn serialize_registry_params(params: &HashMap<String, String>) -> String {
    serde_json::to_string(params).expect("string parameter maps are JSON serializable")
}

#[cfg(test)]
mod registry_form_tests {
    use super::*;

    #[test]
    fn dynamic_form_roundtrip_keeps_sql_punctuation_and_literal_space() {
        let params = HashMap::from([
            (
                "query".to_string(),
                "SELECT id, name FROM input WHERE name = 'A,B'".to_string(),
            ),
            ("fill_char".to_string(), " ".to_string()),
        ]);
        let serialized = serialize_registry_params(&params);
        let parsed = parse_params_string(ParseParamsInput {
            transformation_type: "SqlQuery",
            params_str: &serialized,
            separator_str: "",
        });
        assert_eq!(parsed, params);
    }
}
