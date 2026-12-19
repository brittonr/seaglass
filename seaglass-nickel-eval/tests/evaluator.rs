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
fn typed_projection_errors_do_not_quote_authored_values() -> Result<(), Box<dyn Error>> {
    let secret = "violet-anvil";
    let source = r#""violet-anvil""#;
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("source.ncl");
    std::fs::write(&path, source)?;

    for error in [
        seaglass_nickel_eval::evaluate_str::<u64>(source)
            .expect_err("integer projection must reject authored string"),
        seaglass_nickel_eval::evaluate_with_contract::<u64>(
            seaglass_nickel_eval::ContractSource {
                source,
                contract: "{ Text = String }",
                type_name: "Text",
            },
        )
        .expect_err("contracted integer projection must reject authored string"),
        seaglass_nickel_eval::evaluate_file::<u64>(&path)
            .expect_err("integer file projection must reject authored string"),
    ] {
        assert!(matches!(&error, seaglass_nickel_eval::NickelError::Deserialization(_)));
        assert!(!format!("{error:?} {error}").contains(secret), "{error}");
        assert!(!error.diagnostic().safe_message.contains(secret));
    }
    Ok(())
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

#[derive(Debug, serde::Deserialize)]
struct ExactNumbers {
    min: i64,
    safe: u64,
    max: u64,
    nested: Vec<serde_json::Value>,
}

#[test]
fn public_evaluation_preserves_nested_full_width_numbers_and_json_types(
) -> Result<(), Box<dyn Error>> {
    let source = r#"{
      min = -9223372036854775808,
      safe = 9007199254 * 1000000 + 740993,
      max = 18446744073709551615,
      nested = [null, "%{1 + 1}", {fraction = 1.25, large_float = 1e100}],
    }"#;
    let typed: ExactNumbers = seaglass_nickel_eval::evaluate_str(source)?;
    assert_eq!(typed.min, i64::MIN);
    assert_eq!(typed.safe, 9_007_199_254_740_993);
    assert_eq!(typed.max, u64::MAX);
    assert_eq!(
        serde_json::json!(&typed.nested),
        serde_json::json!([null, "2", {"fraction": 1.25, "large_float": 1e100}])
    );

    let value = seaglass_nickel_eval::evaluate_to_json_str(source)?;
    assert_eq!(value["min"], serde_json::json!(i64::MIN));
    assert_eq!(value["safe"], serde_json::json!(9_007_199_254_740_993_u64));
    assert_eq!(value["max"], serde_json::json!(u64::MAX));
    assert_eq!(value["nested"], serde_json::json!(typed.nested));
    let scalar: u64 = seaglass_nickel_eval::evaluate_str("18446744073709551615")?;
    assert_eq!(scalar, u64::MAX);
    let null = seaglass_nickel_eval::evaluate_to_json_str("null")?;
    assert!(null.is_null());
    let interpolation: String = seaglass_nickel_eval::evaluate_str(r#""quoted %{1 + 1}""#)?;
    assert_eq!(interpolation, "quoted 2");
    Ok(())
}

#[test]
fn public_evaluation_resumes_after_empty_nested_containers() -> Result<(), Box<dyn Error>> {
    let value = seaglass_nickel_eval::evaluate_to_json_str(
        r#"{
          first = [],
          nested = [{}, [[], {}], { exact = 9007199254 * 1000000 + 740993 }],
          last = 42,
        }"#,
    )?;
    assert_eq!(
        value,
        serde_json::json!({
            "first": [],
            "nested": [{}, [[], {}], { "exact": 9_007_199_254_740_993_u64 }],
            "last": 42,
        })
    );
    Ok(())
}

#[test]
fn public_file_and_named_contract_evaluation_keep_imports_and_exact_numbers(
) -> Result<(), Box<dyn Error>> {
    let temp = tempfile::tempdir()?;
    let imports = temp.path().join("imports");
    std::fs::create_dir(&imports)?;
    std::fs::write(
        imports.join("payload.ncl"),
        r#"{ min = -9223372036854775808, safe = 9007199254 * 1000000 + 740993,
             max = 18446744073709551615, nested = [null, "%{1 + 1}"] }"#,
    )?;
    std::fs::write(temp.path().join("sibling.ncl"), r#""local""#)?;
    let main = temp.path().join("main.ncl");
    let imported = r#"let payload = import "payload.ncl" in
      payload & { sibling = import "sibling.ncl" }"#;
    std::fs::write(&main, imported)?;
    let paths = [imports];
    let source_paths = [temp.path().to_path_buf(), paths[0].clone()];
    let from_source: serde_json::Value =
        seaglass_nickel_eval::evaluate_str_with_paths(imported, &source_paths)?;
    let from_file: serde_json::Value =
        seaglass_nickel_eval::evaluate_file_with_paths(&main, &paths)?;
    assert_eq!(from_file, from_source);
    assert_eq!(from_file["sibling"], "local");
    assert_eq!(from_file["safe"], serde_json::json!(9_007_199_254_740_993_u64));
    assert_eq!(from_file["max"], serde_json::json!(u64::MAX));
    assert_eq!(from_file["min"], serde_json::json!(i64::MIN));
    let contract = r#"{ Exact = {
      min | Number, safe | Number, max | Number, nested | Array Dyn, sibling | String,
    } }"#;
    let typed: ExactNumbers = seaglass_nickel_eval::evaluate_file_with_contract_and_paths(
        seaglass_nickel_eval::ContractFileWithPaths {
            path: &main,
            contract,
            type_name: "Exact",
            import_paths: &paths,
        },
    )?;
    assert_eq!(typed.max, u64::MAX);
    assert_eq!(typed.safe, 9_007_199_254_740_993);
    assert_eq!(serde_json::json!(&typed.nested), serde_json::json!([null, "2"]));

    let invalid = seaglass_nickel_eval::evaluate_with_contract::<serde_json::Value>(
        seaglass_nickel_eval::ContractSource {
            source: r#"{ min = 0, safe = "invalid", max = 0, nested = [], sibling = "local" }"#,
            contract,
            type_name: "Exact",
        },
    );
    assert!(
        matches!(
            invalid,
            Err(seaglass_nickel_eval::NickelError::ContractViolation { .. })
        ),
        "the original contract must run before JSON serialization: {invalid:?}"
    );
    Ok(())
}
