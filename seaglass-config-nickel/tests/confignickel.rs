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
