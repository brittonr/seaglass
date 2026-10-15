#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use insta::assert_debug_snapshot;
use seaglass_viewmodel::display::transformation_params_logic::*;
use std::collections::HashMap;

// ---------- parse_params_string ----------

#[test]
fn parse_filter() {
    let result = parse_params_string(ParseParamsInput {
        transformation_type: "Filter",
        params_str: "age > 18 AND status = 'active'",
        separator_str: "",
    });
    assert_debug_snapshot!(result);
}

#[test]
fn parse_replace_key_value() {
    let result = parse_params_string(ParseParamsInput {
        transformation_type: "Replace",
        params_str: "from=old_value,to=new_value",
        separator_str: "",
    });
    let mut sorted: Vec<_> = result.into_iter().collect();
    sorted.sort_by_key(|(k, _)| k.clone());
    assert_debug_snapshot!(sorted);
}

#[test]
fn parse_replace_positional() {
    let result = parse_params_string(ParseParamsInput {
        transformation_type: "Replace",
        params_str: "NULL,N/A",
        separator_str: "",
    });
    let mut sorted: Vec<_> = result.into_iter().collect();
    sorted.sort_by_key(|(k, _)| k.clone());
    assert_debug_snapshot!(sorted);
}

#[test]
fn parse_concatenate_with_separator() {
    let result = parse_params_string(ParseParamsInput {
        transformation_type: "Concatenate",
        params_str: "last_name",
        separator_str: " ",
    });
    let mut sorted: Vec<_> = result.into_iter().collect();
    sorted.sort_by_key(|(k, _)| k.clone());
    assert_debug_snapshot!(sorted);
}

#[test]
fn parse_substring() {
    let result = parse_params_string(ParseParamsInput {
        transformation_type: "Substring",
        params_str: "0, 10",
        separator_str: "",
    });
    let mut sorted: Vec<_> = result.into_iter().collect();
    sorted.sort_by_key(|(k, _)| k.clone());
    assert_debug_snapshot!(sorted);
}

#[test]
fn parse_arithmetic_ops() {
    for op in &["Add", "Subtract", "Multiply", "Divide"] {
        let result = parse_params_string(ParseParamsInput {
            transformation_type: op,
            params_str: "42",
            separator_str: "",
        });
        assert_debug_snapshot!(format!("parse_{}", op.to_lowercase()), result);
    }
}

#[test]
fn parse_round() {
    let result = parse_params_string(ParseParamsInput {
        transformation_type: "Round",
        params_str: "2",
        separator_str: "",
    });
    assert_debug_snapshot!(result);
}

#[test]
fn parse_unknown_type_key_value() {
    let result = parse_params_string(ParseParamsInput {
        transformation_type: "CustomTransform",
        params_str: "key1=val1,key2=val2",
        separator_str: "",
    });
    let mut sorted: Vec<_> = result.into_iter().collect();
    sorted.sort_by_key(|(k, _)| k.clone());
    assert_debug_snapshot!(sorted);
}

#[test]
fn parse_unknown_type_bare_value() {
    let result = parse_params_string(ParseParamsInput {
        transformation_type: "CustomTransform",
        params_str: "some_value",
        separator_str: "",
    });
    assert_debug_snapshot!(result);
}

// ---------- serialize_params ----------

#[test]
fn roundtrip_filter() {
    let mut params = HashMap::new();
    params.insert("where_clause".to_string(), "x > 10".to_string());
    let (s, sep) = serialize_params("Filter", &params);
    assert_debug_snapshot!("serialize_filter", (s, sep));
}

#[test]
fn roundtrip_replace() {
    let mut params = HashMap::new();
    params.insert("from".to_string(), "old".to_string());
    params.insert("to".to_string(), "new".to_string());
    let (s, sep) = serialize_params("Replace", &params);
    assert_debug_snapshot!("serialize_replace", (s, sep));
}

#[test]
fn roundtrip_concatenate() {
    let mut params = HashMap::new();
    params.insert("other_column".to_string(), "last_name".to_string());
    params.insert("separator".to_string(), " ".to_string());
    let (s, sep) = serialize_params("Concatenate", &params);
    assert_debug_snapshot!("serialize_concatenate", (s, sep));
}

#[test]
fn roundtrip_substring() {
    let mut params = HashMap::new();
    params.insert("start".to_string(), "0".to_string());
    params.insert("length".to_string(), "10".to_string());
    let (s, sep) = serialize_params("Substring", &params);
    assert_debug_snapshot!("serialize_substring", (s, sep));
}
