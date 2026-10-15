#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_viewmodel::display::format_helpers::{
    format_group_values as format_helper_group_values, format_params as format_helper_params,
};
use seaglass_viewmodel::display::table_logic::format_group_values as format_table_group_values;
use seaglass_viewmodel::display::transformation_helpers::format_example_params;
use seaglass_viewmodel::display::transformation_params_logic::serialize_params;
use seaglass_viewmodel::display::transformation_validation::build_param_summary;
use seaglass_viewmodel::display::ui_display_helpers::format_params as format_ui_params;
use std::collections::HashMap;

fn ordered_map() -> HashMap<String, String> {
    let mut map = HashMap::new();
    map.insert("beta".to_string(), "2".to_string());
    map.insert("alpha".to_string(), "1".to_string());
    map.insert("gamma".to_string(), "3".to_string());
    map
}

fn reverse_ordered_map() -> HashMap<String, String> {
    let mut map = HashMap::new();
    map.insert("gamma".to_string(), "3".to_string());
    map.insert("alpha".to_string(), "1".to_string());
    map.insert("beta".to_string(), "2".to_string());
    map
}

#[test]
fn display_formatters_ignore_hashmap_insertion_order() {
    let left = ordered_map();
    let right = reverse_ordered_map();

    assert_eq!(format_helper_params(&left), format_helper_params(&right));
    assert_eq!(format_ui_params(&left), format_ui_params(&right));
    assert_eq!(build_param_summary(&left), build_param_summary(&right));
    assert_eq!(format_example_params(&left), format_example_params(&right));
    assert_eq!(
        format_table_group_values(&left),
        format_table_group_values(&right)
    );
    assert_eq!(
        format_helper_group_values(&left),
        format_helper_group_values(&right)
    );
    assert_eq!(
        serialize_params("Custom", &left),
        serialize_params("Custom", &right)
    );
}

#[test]
fn display_formatters_use_sorted_key_order() {
    let params = ordered_map();

    assert_eq!(format_helper_params(&params), "alpha: 1, beta: 2, gamma: 3");
    assert_eq!(
        format_ui_params(&params),
        "alpha: \"1\"\nbeta: \"2\"\ngamma: \"3\""
    );
    assert_eq!(build_param_summary(&params), "alpha=1, beta=2");
    assert_eq!(
        format_example_params(&params),
        "{\"alpha\":\"1\",\"beta\":\"2\",\"gamma\":\"3\"}"
    );
    assert_eq!(
        format_table_group_values(&params),
        "alpha: 1, beta: 2, gamma: 3"
    );
    assert_eq!(format_helper_group_values(&params), "alpha=1, beta=2 (+1)");
    assert_eq!(
        serialize_params("Custom", &params),
        ("alpha=1,beta=2,gamma=3".to_string(), None)
    );
}
