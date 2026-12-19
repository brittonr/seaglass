#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
// Closed contracts judge the exported shape: `not_exported` helper fields never
// reach the data, so they are never extra fields.

use std::error::Error;

const CLOSED_CONTRACT: &str = r#"{ Closed = {
  version | String | optional | default = "0.1.0",
  pipeline | Array Number,
  note | String | optional,
  big | Number | optional,
  min | Number | optional,
  ratio | Number | optional,
  nothing | Dyn | optional,
} }"#;

/// A preset-style source: `columns` is a parameter that must never be exported.
const PRESET_SOURCE: &str = r#"({
  columns | not_exported,
  pipeline = std.array.map (fun column => std.string.length column) columns,
}) & { columns = ["ab", "cde"] }"#;

fn evaluate_closed(source: &str) -> Result<serde_json::Value, seaglass_nickel_eval::NickelError> {
    seaglass_nickel_eval::evaluate_with_contract(seaglass_nickel_eval::ContractSource {
        source,
        contract: CLOSED_CONTRACT,
        type_name: "Closed",
    })
}

#[test]
fn closed_contract_accepts_not_exported_helper_fields() -> Result<(), Box<dyn Error>> {
    let value = evaluate_closed(PRESET_SOURCE)?;

    assert_eq!(
        value,
        serde_json::json!({ "pipeline": [2, 3], "version": "0.1.0" }),
        "helper fields feed exported data, are absent from it, and contract defaults still apply"
    );
    Ok(())
}

#[test]
fn closed_contract_reports_exported_extra_field_not_the_hidden_helper() -> Result<(), Box<dyn Error>>
{
    let result = evaluate_closed(r#"{ pipeline = [1], typo = 1, helper | not_exported = 2 }"#);

    let message = match result {
        Err(seaglass_nickel_eval::NickelError::ContractViolation { message, .. }) => message,
        other => {
            assert!(
                false,
                "an exported extra field must violate the contract: {other:?}"
            );
            return Ok(());
        }
    };
    assert!(
        message.contains("typo"),
        "the exported extra field is named: {message}"
    );
    assert!(
        !message.contains("helper"),
        "the hidden helper is not blamed: {message}"
    );
    Ok(())
}

#[test]
fn exported_shape_diagnostics_do_not_quote_the_whole_export_on_one_line()
-> Result<(), Box<dyn Error>> {
    let numbers = (0..300)
        .map(|number| number.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    let source =
        format!(r#"{{ columns | not_exported = ["a"], typo = 1, pipeline = [{numbers}] }}"#);

    let message = match evaluate_closed(&source) {
        Err(seaglass_nickel_eval::NickelError::ContractViolation { message, .. }) => message,
        other => {
            assert!(
                false,
                "an exported extra field must violate the contract: {other:?}"
            );
            return Ok(());
        }
    };
    let longest = message
        .lines()
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(0);
    assert!(
        longest < 400,
        "a {longest}-character line would bury the diagnostic: {message}"
    );
    assert!(
        message.contains("typo"),
        "the exported extra field is still named: {message}"
    );
    Ok(())
}

#[test]
fn closed_contract_reports_real_violation_when_helper_fields_are_present()
-> Result<(), Box<dyn Error>> {
    let result =
        evaluate_closed(r#"{ pipeline = "not an array", columns | not_exported = ["a"] }"#);

    let message = match result {
        Err(seaglass_nickel_eval::NickelError::ContractViolation { message, .. }) => message,
        other => {
            assert!(
                false,
                "a wrongly typed exported field must violate the contract: {other:?}"
            );
            return Ok(());
        }
    };
    assert!(
        !message.contains("extra field `columns`"),
        "the helper must not mask the real violation: {message}"
    );
    Ok(())
}

#[test]
fn undefined_helper_is_reported_as_missing_not_as_an_extra_field() -> Result<(), Box<dyn Error>> {
    let result = evaluate_closed(
        r#"{ columns | not_exported, pipeline = std.array.map (fun column => std.string.length column) columns }"#,
    );

    let message = match result {
        Err(seaglass_nickel_eval::NickelError::Evaluation { message, .. }) => message,
        other => {
            assert!(
                false,
                "an undefined helper is an evaluation failure: {other:?}"
            );
            return Ok(());
        }
    };
    assert!(
        message.contains("columns"),
        "the undefined helper is named: {message}"
    );
    Ok(())
}

#[test]
fn contract_checked_export_beside_hidden_fields_keeps_every_exported_value()
-> Result<(), Box<dyn Error>> {
    let source = r#"{
      columns | not_exported = ["secret"],
      pipeline = [1, -2, 2.5],
      big = 18446744073709551615,
      min = -9223372036854775808,
      ratio = 0.1,
      nothing = null,
      note = "a\"b\\c\%{d}\n\r\t\u{8}\u{c}\u{1}é%",
    }"#;
    let value = evaluate_closed(source)?;

    assert_eq!(value["pipeline"], serde_json::json!([1, -2, 2.5]));
    assert_eq!(
        value["big"],
        serde_json::json!(u64::MAX),
        "integers above i64::MAX stay exact"
    );
    assert_eq!(value["min"], serde_json::json!(i64::MIN));
    assert_eq!(value["ratio"], serde_json::json!(0.1));
    assert!(
        value.get("nothing").is_some_and(serde_json::Value::is_null),
        "null fields stay present: {value}"
    );
    assert_eq!(value["note"], "a\"b\\c%{d}\n\r\t\u{8}\u{c}\u{1}é%");
    assert!(
        value.get("columns").is_none(),
        "hidden fields never reach the export: {value}"
    );
    Ok(())
}

#[test]
fn hidden_field_fallback_reuses_import_paths_and_source_origin() -> Result<(), Box<dyn Error>> {
    let temp = tempfile::tempdir()?;
    let shapes = temp.path().join("shapes");
    std::fs::create_dir(&shapes)?;
    std::fs::write(shapes.join("shape.ncl"), "{ pipeline | Array Number }")?;
    std::fs::write(temp.path().join("helper.ncl"), "{ base = 41 }")?;
    let source = r#"let helper = import "helper.ncl" in
      { columns | not_exported = ["a"], pipeline = [helper.base + 1] }"#;
    let main = temp.path().join("main.ncl");
    std::fs::write(&main, source)?;
    // The contract text itself imports from the extra directory.
    let contract = r#"{ Shape = import "shape.ncl" }"#;
    let paths = [shapes];
    let expected = serde_json::json!({ "pipeline": [42] });

    let from_file: serde_json::Value = seaglass_nickel_eval::evaluate_file_with_contract_and_paths(
        seaglass_nickel_eval::ContractFileWithPaths {
            path: &main,
            contract,
            type_name: "Shape",
            import_paths: &paths,
        },
    )?;
    let at_path: serde_json::Value = seaglass_nickel_eval::evaluate_source_with_contract_at_path(
        seaglass_nickel_eval::ContractSourceAtPath {
            source,
            path: &main,
            contract,
            type_name: "Shape",
            import_paths: &paths,
        },
    )?;
    let inline: serde_json::Value = seaglass_nickel_eval::evaluate_with_contract_and_paths(
        seaglass_nickel_eval::ContractSourceWithPaths {
            source: r#"{ columns | not_exported = ["a"], pipeline = [42] }"#,
            contract,
            type_name: "Shape",
            import_paths: &paths,
        },
    )?;

    assert_eq!(from_file, expected);
    assert_eq!(at_path, expected);
    assert_eq!(inline, expected);
    Ok(())
}
