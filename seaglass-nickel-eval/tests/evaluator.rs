#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
// Evaluator tests cover bounded diagnostics and the shared-core product boundary.
// r[impl nickel-stdlib.bounded-evaluator-errors]
// r[verify nickel-stdlib.bounded-evaluator-errors.scenario.compatibility]
// r[verify nickel-stdlib.bounded-evaluator-errors.scenario.strict-gate]
// r[impl seaglass.shared_nickel_eval.boundary]
// r[verify seaglass.shared_nickel_eval.boundary.scenario.product-coupling]
// r[verify seaglass.shared_nickel_eval.compatibility]
// r[verify seaglass.shared_nickel_eval.compatibility.scenario.agreement]
// r[verify seaglass.shared_nickel_eval.compatibility.scenario.difference]
// r[verify seaglass.shared_nickel_eval.cutover]
// r[verify seaglass.shared_nickel_eval.cutover.scenario.accepted]
// r[verify seaglass.shared_nickel_eval.cutover.scenario.non-claim]
// r[verify seaglass.shared_nickel_eval.publication]
// r[verify seaglass.shared_nickel_eval.publication.scenario.blocked]

use std::error::Error;

#[test]
fn evaluate_literals_and_records() -> Result<(), Box<dyn Error>> {
    let integer: i64 = seaglass_nickel_eval::evaluate_str("42")?;
    let record: serde_json::Value =
        seaglass_nickel_eval::evaluate_str(r#"{ name = "demo", count = 3 }"#)?;

    assert_eq!(integer, 42);
    assert_eq!(record["name"], "demo");
    assert_eq!(record["count"], 3);
    Ok(())
}

#[test]
fn evaluate_json_export_array() -> Result<(), Box<dyn Error>> {
    let json = seaglass_nickel_eval::evaluate_to_json_str("[1, 2, 3]")?;

    assert_eq!(json, serde_json::json!([1, 2, 3]));
    Ok(())
}

#[test]
fn evaluate_file_resolves_sibling_import() -> Result<(), Box<dyn Error>> {
    let temp = tempfile::tempdir()?;
    let helper = temp.path().join("helper.ncl");
    let main = temp.path().join("main.ncl");
    std::fs::write(&helper, "{ value = 7 }")?;
    std::fs::write(&main, "let h = import \"helper.ncl\" in h.value")?;

    let value: i64 = seaglass_nickel_eval::evaluate_file(&main)?;

    assert_eq!(value, 7);
    Ok(())
}

#[test]
fn contract_rejects_wrong_type() {
    let contract = r#"{ Foo = { name | String } }"#;
    let result = seaglass_nickel_eval::evaluate_with_contract::<serde_json::Value>(
        seaglass_nickel_eval::ContractSource {
            source: r#"{ name = 42 }"#,
            contract,
            type_name: "Foo",
        },
    );

    assert!(
        result.is_err(),
        "wrong type should fail contract: {result:?}"
    );
    let error = match result {
        Ok(_) => return,
        Err(error) => error,
    };
    assert!(matches!(
        error,
        seaglass_nickel_eval::NickelError::ContractViolation { .. }
            | seaglass_nickel_eval::NickelError::Evaluation { .. }
    ));
}

#[test]
fn malformed_source_is_evaluation_error() {
    let result = seaglass_nickel_eval::evaluate_str::<i64>("let x = in");

    assert!(result.is_err(), "malformed source should fail: {result:?}");
    let error = match result {
        Ok(_) => return,
        Err(error) => error,
    };
    assert!(matches!(
        error,
        seaglass_nickel_eval::NickelError::Evaluation { .. }
    ));
}

#[test]
fn deserialization_mismatch_is_error() {
    let result = seaglass_nickel_eval::evaluate_str::<Vec<i64>>(r#""not an array""#);

    assert!(result.is_err(), "serde mismatch should fail: {result:?}");
    let error = match result {
        Ok(_) => return,
        Err(error) => error,
    };
    assert!(matches!(
        error,
        seaglass_nickel_eval::NickelError::Deserialization(_)
    ));
}

#[test]
fn missing_import_is_evaluation_error() {
    let result = seaglass_nickel_eval::evaluate_str::<serde_json::Value>(r#"import "missing.ncl""#);

    assert!(result.is_err(), "missing import should fail: {result:?}");
    let error = match result {
        Ok(_) => return,
        Err(error) => error,
    };
    assert!(matches!(
        error,
        seaglass_nickel_eval::NickelError::Evaluation { .. }
    ));
}
