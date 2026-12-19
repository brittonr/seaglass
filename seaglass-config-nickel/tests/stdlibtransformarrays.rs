#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

#[test]
fn typed_helpers_reject_invalid_numeric_and_array_arguments() {
    for call in [
        "T.aggregate [42] [{ column = \"Quantity\", function = \"sum\", alias = \"total\" }]",
        "T.aggregate [\"Category\"] [{ column = \"Quantity\", function = \"sum\" }]",
        "T.aggregate [\"Category\"] [{ column = \"Quantity\", function = \"sum\", alias = 42 }]",
        "T.filter 42",
        "T.sql_query 42",
        "T.substring \"text\" 1.5 2",
        "T.substring \"text\" 0 (-1)",
        "T.substring \"text\" 0 1.5",
        "T.split \"text\" \",\" (-1)",
        "T.split \"text\" \",\" 1.5",
        "T.pad_left \"text\" (-1) \"0\"",
        "T.pad_left \"text\" 1.5 \"0\"",
        "T.pad_right \"text\" (-1) \"0\"",
        "T.pad_right \"text\" 1.5 \"0\"",
        "T.regex_extract \"text\" \"(x)\" (-1)",
        "T.regex_extract \"text\" \"(x)\" 1.5",
        "T.add_days \"date\" 1.5",
        "T.deduplicate [\"email\", 42] \"first\"",
        "T.deduplicate \"email\" \"first\"",
        "T.sort [\"name\"] true",
        "T.sort \"name\" true",
        "T.sort [{ column = \"name\" }] true",
        "T.sort [{ column = \"name\", descending = \"false\" }] true",
        "T.sort [{ column = \"name\", descending = false }] \"false\"",
    ] {
        let source = format!("let T = import \"transforms.ncl\" in {call}");
        assert!(
            seaglass_config_nickel::evaluate_str::<serde_json::Value>(&source).is_err(),
            "nonconforming typed arguments should fail Nickel evaluation: {call}"
        );
    }
}
