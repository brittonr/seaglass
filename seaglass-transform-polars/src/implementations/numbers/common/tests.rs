use super::*;
type HashMap<K, V> = std::collections::HashMap<K, V>;

const VALID_NUMBER_TEXT: &str = "2.5";
const VALID_NUMBER: f64 = 2.5;
const INVALID_NUMBER_TEXT: &str = "not-a-number";
const NON_FINITE_NUMBER_TEXT: &str = "NaN";
const ZERO_NUMBER_TEXT: &str = "0";
const EXTRA_PARAM: &str = "extra";
const EXTRA_PARAM_VALUE: &str = "unused";

fn numeric_value_params(value: &str) -> HashMap<String, String> {
    HashMap::from([(PARAM_VALUE.to_string(), value.to_string())])
}

#[test]
fn typed_numeric_value_param_accepts_finite_number() {
    let params = numeric_value_params(VALID_NUMBER_TEXT);
    let parsed = parse_required_numeric_value_param(&params, PARAM_VALUE)
        .expect("finite numeric value should parse");

    assert_eq!(parsed.value(), VALID_NUMBER);
}

#[test]
fn typed_numeric_value_param_rejects_missing_value() {
    let params = HashMap::new();
    let error = parse_required_numeric_value_param(&params, PARAM_VALUE)
        .expect_err("missing numeric value should fail");

    assert_eq!(
        error,
        NumericValueParamError::Missing {
            parameter: PARAM_VALUE.to_string()
        }
    );
}

#[test]
fn typed_numeric_value_param_rejects_malformed_number() {
    let params = numeric_value_params(INVALID_NUMBER_TEXT);
    let error = parse_required_numeric_value_param(&params, PARAM_VALUE)
        .expect_err("malformed numeric value should fail");

    assert_eq!(
        error,
        NumericValueParamError::InvalidNumber {
            parameter: PARAM_VALUE.to_string(),
            value: INVALID_NUMBER_TEXT.to_string()
        }
    );
}

#[test]
fn typed_numeric_value_param_rejects_non_finite_number() {
    let params = numeric_value_params(NON_FINITE_NUMBER_TEXT);
    let error = parse_required_numeric_value_param(&params, PARAM_VALUE)
        .expect_err("non-finite numeric value should fail");

    assert_eq!(
        error,
        NumericValueParamError::NonFinite {
            parameter: PARAM_VALUE.to_string(),
            value: NON_FINITE_NUMBER_TEXT.to_string()
        }
    );
}

#[test]
fn typed_numeric_value_param_rejects_zero_when_non_zero_required() {
    let params = numeric_value_params(ZERO_NUMBER_TEXT);
    let error = parse_non_zero_numeric_value_param(&params, PARAM_VALUE)
        .expect_err("zero numeric value should fail for non-zero contract");

    assert_eq!(
        error,
        NumericValueParamError::Zero {
            parameter: PARAM_VALUE.to_string(),
            value: ZERO_NUMBER_TEXT.to_string()
        }
    );
}

#[test]
fn typed_numeric_value_param_rejects_unknown_keys() {
    let params = HashMap::from([
        (PARAM_VALUE.to_string(), VALID_NUMBER_TEXT.to_string()),
        (EXTRA_PARAM.to_string(), EXTRA_PARAM_VALUE.to_string()),
    ]);
    let error = parse_required_numeric_value_param(&params, PARAM_VALUE)
        .expect_err("unknown numeric parameter key should fail");

    assert_eq!(
        error,
        NumericValueParamError::UnsupportedParameter {
            parameter: EXTRA_PARAM.to_string(),
            value: EXTRA_PARAM_VALUE.to_string()
        }
    );
}

#[test]
fn create_numeric_example_preserves_single_parameter() {
    let example = create_numeric_example(NumericExample {
        input: "10",
        output: "15",
        param_name: PARAM_VALUE,
        param_value: "5",
        description: "Add 5 to get 15",
    });

    assert_eq!(example.params.get(PARAM_VALUE), Some(&"5".to_string()));
}

#[test]
fn create_simple_numeric_example_has_empty_parameters() {
    let example = create_simple_numeric_example(SimpleNumericExample {
        input: "-5.5",
        output: "5.5",
        description: "Convert negative to positive",
    });

    assert!(example.params.is_empty());
}
