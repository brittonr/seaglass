#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn app_config_defaults_load() -> TestResult {
    let config = seaglass_config_nickel::app_config::load_app_config(None)?;

    assert!(config.theme.name.is_some());
    Ok(())
}

#[test]
fn app_config_override_merges() -> TestResult {
    let config =
        seaglass_config_nickel::app_config::load_app_config(Some(r#"{ theme.name = "Light" }"#))?;

    assert_eq!(config.theme.name.as_deref(), Some("Light"));
    Ok(())
}

#[test]
fn stdlib_imports_resolve_for_string_eval() -> TestResult {
    let value: serde_json::Value = seaglass_config_nickel::evaluate_str(
        r#"let T = import "transforms.ncl" in T.upper "name""#,
    )?;

    assert_eq!(value["type"], "UpperCase");
    assert_eq!(value["column"], "name");
    Ok(())
}

#[test]
fn theme_contract_accepts_valid_source() -> TestResult {
    let source = r##"{
          themes = [{
            name = "Dark",
            colors = {
              primary = "#000000",
              secondary = "#111111",
              background = "#222222",
              text = "#ffffff",
              border = "#333333",
              shadow = "#444444",
              highlight = "#555555",
              apply_button = "#666666",
              apply_button_text = "#777777",
              selected_row = "#888888",
              selected_column = "#999999",
            },
          }],
        }"##;
    debug_assert!(source.contains("themes"));
    debug_assert!(source.contains("colors"));
    let theme: serde_json::Value = seaglass_config_nickel::evaluate_theme_str(source)?;

    assert_eq!(theme["themes"][0]["name"], "Dark");
    Ok(())
}

#[test]
fn theme_contract_rejects_invalid_name_type() {
    let error = seaglass_config_nickel::evaluate_theme_str::<serde_json::Value>(
        r#"{ themes = [{ name = 42, colors = {} }] }"#,
    )
    .expect_err("theme contract should reject non-string name");

    assert!(matches!(
        error,
        seaglass_config_nickel::NickelError::ContractViolation { .. }
            | seaglass_config_nickel::NickelError::Evaluation { .. }
    ));
}

#[test]
fn malformed_app_config_fails() {
    let error = seaglass_config_nickel::app_config::load_app_config(Some("let x = in"))
        .expect_err("malformed config should fail");

    assert!(matches!(
        error,
        seaglass_config_nickel::NickelError::Evaluation { .. }
    ));
}

#[test]
fn chain_from_rewires_explicit_sources_and_preserves_node_data() -> TestResult {
    let actual: serde_json::Value = seaglass_config_nickel::evaluate_str(
        r#"let P = import "patterns.ncl" in
           let T = import "transforms.ncl" in
           P.chain_from "external" [
             P.node_from "first" "First" "stale" [T.trim "name"],
             P.node_from "second" "Second" "stale" [T.upper "name"],
           ]"#,
    )?;
    assert_eq!(actual[0]["input_source"], "external");
    assert_eq!(actual[1]["input_source"], "first");
    assert_eq!(actual[0]["transformations"][0]["type"], "Trim");
    assert_eq!(actual[1]["transformations"][0]["type"], "UpperCase");
    assert_eq!(actual[0]["transformations"][0]["index"], 0);
    Ok(())
}

#[test]
fn chain_from_fails_when_preceding_node_has_no_id() {
    let error = seaglass_config_nickel::evaluate_str::<serde_json::Value>(
        r#"let P = import "patterns.ncl" in
           P.chain_from "original" [{ name = "No ID" }, P.node "next" "Next" []]"#,
    )
    .expect_err("a missing predecessor id must fail during Nickel evaluation");
    assert!(
        error.to_string().contains("id"),
        "Nickel should report the missing id: {error}"
    );
}

#[test]
fn chain_from_accepts_an_empty_column_list() -> TestResult {
    let nodes: serde_json::Value = seaglass_config_nickel::evaluate_str(
        r#"let P = import "patterns.ncl" in P.chain_from "original" []"#,
    )?;
    assert_eq!(nodes, serde_json::json!([]));
    Ok(())
}
