#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "test fixture construction depends on non-const external or harness APIs"))]
fn value_array_contains(value: &serde_json::Value, needle: &str) -> bool {
    match value.as_array() {
        Some(values) => values.iter().any(|value| value.as_str() == Some(needle)),
        None => false,
    }
}

fn fixture_source(json: &str) -> Result<String, seaglass_config_nickel::NickelError> {
    let value: serde_json::Value = serde_json::from_str(json).map_err(|error| seaglass_config_nickel::NickelError::Serialization {
        message: error.to_string(),
        context: Some("rust-derived contract fixture".to_string()),
    })?;
    seaglass_config_nickel::to_nickel(&value)
}
