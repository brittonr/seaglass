const INTEGER_FRACTION: f64 = 0.0;

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "legacy test coercion uses serde numeric conversion APIs unavailable as const"
    )
)]
fn coerce_legacy_number(number: serde_json::Number) -> serde_json::Value {
    let Some(value) = number.as_f64() else {
        return serde_json::Value::Number(number);
    };
    let is_integer = value.fract() == INTEGER_FRACTION;
    let is_in_range = value >= i64::MIN as f64 && value <= i64::MAX as f64;
    if is_integer && is_in_range {
        return serde_json::Value::Number(serde_json::Number::from(value as i64));
    }
    serde_json::Value::Number(number)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "legacy test coercion recursively rebuilds owned serde collections through non-const APIs"
    )
)]
fn coerce_legacy_value(value: serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Number(number) => coerce_legacy_number(number),
        serde_json::Value::Array(values) => {
            serde_json::Value::Array(values.into_iter().map(coerce_legacy_value).collect())
        }
        serde_json::Value::Object(values) => serde_json::Value::Object(
            values
                .into_iter()
                .map(|(key, value)| (key, coerce_legacy_value(value)))
                .collect(),
        ),
        other => other,
    }
}

fn legacy_json(source: &str) -> Result<serde_json::Value, String> {
    let mut context = nickel_lang::Context::new();
    let expression = context
        .eval_deep_for_export(source)
        .map_err(|error| format!("{error:?}"))?;
    expression
        .to_serde::<serde_json::Value>()
        .map(coerce_legacy_value)
        .map_err(|error| error.to_string())
}

#[test]
fn legacy_and_radicle_paths_agree_on_positive_fixtures() -> Result<(), String> {
    let fixtures = ["42", r#"{ name = "demo", enabled = true }"#, "[1, 2, 3]"];

    for fixture in fixtures {
        let legacy = legacy_json(fixture)?;
        let shared = seaglass_nickel_eval::evaluate_to_json_str(fixture)
            .map_err(|error| error.to_string())?;
        assert_eq!(legacy, shared, "fixture differs: {fixture}");
    }
    Ok(())
}

#[test]
fn legacy_and_radicle_paths_reject_negative_fixtures() {
    let fixtures = ["let x = in", r#"import "missing.ncl""#];

    for fixture in fixtures {
        assert!(legacy_json(fixture).is_err(), "legacy accepted: {fixture}");
        let shared = seaglass_nickel_eval::evaluate_to_json_str(fixture);
        assert!(shared.is_err(), "shared accepted: {fixture}");
    }
}

#[test]
fn shared_path_rejects_invalid_requests_before_runtime() {
    let error =
        seaglass_nickel_eval::evaluate_to_json_str(" ").expect_err("empty source must fail");

    assert!(matches!(
        error,
        seaglass_nickel_eval::NickelError::InvalidRequest(_)
    ));
}
