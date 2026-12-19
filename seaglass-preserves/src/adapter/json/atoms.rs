//! Lossless JSON atoms and the two explicitly supported serde record forms.

use preserves::ValueImpl;

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new Preserves atom classes require an explicit lossless JSON compatibility decision"
    )
)]
pub(super) fn project(
    value: &preserves::Value<preserves::IOValue>,
    class: preserves::AtomClass,
) -> Result<serde_json::Value, crate::PreservesError> {
    match class {
        preserves::AtomClass::Boolean => value
            .as_boolean()
            .map(serde_json::Value::Bool)
            .ok_or_else(|| super::invalid_value("invalid JSON boolean")),
        preserves::AtomClass::SignedInteger => integer(value),
        preserves::AtomClass::Double => {
            let number = value
                .as_double()
                .and_then(serde_json::Number::from_f64)
                .ok_or_else(|| super::invalid_value("JSON number is not finite"))?;
            Ok(serde_json::Value::Number(number))
        }
        preserves::AtomClass::String => value
            .as_string()
            .map(|text| serde_json::Value::String(text.into_owned()))
            .ok_or_else(|| super::invalid_value("invalid JSON string")),
        preserves::AtomClass::ByteString | preserves::AtomClass::Symbol => Err(
            super::invalid_value("Preserves value is not JSON-compatible"),
        ),
    }
}

fn integer(
    value: &preserves::Value<preserves::IOValue>,
) -> Result<serde_json::Value, crate::PreservesError> {
    let integer = value
        .as_signed_integer()
        .ok_or_else(|| super::invalid_value("invalid JSON integer"))?;
    let number = i64::try_from(integer.as_ref())
        .map(serde_json::Number::from)
        .or_else(|_| u64::try_from(integer.as_ref()).map(serde_json::Number::from))
        .map_err(|_| super::invalid_value("JSON integer is out of range"))?;
    Ok(serde_json::Value::Number(number))
}

pub(super) fn record(
    value: &preserves::Value<preserves::IOValue>,
) -> Result<serde_json::Value, crate::PreservesError> {
    if value.is_simple_record("$serde_json::private::Number", Some(1)) {
        return numeric_record(value);
    }
    if value.is_simple_record("tuple", Some(0)) {
        return Ok(serde_json::Value::Null);
    }
    Err(super::invalid_value(
        "Preserves value is not JSON-compatible",
    ))
}

fn numeric_record(
    value: &preserves::Value<preserves::IOValue>,
) -> Result<serde_json::Value, crate::PreservesError> {
    let number = value.index(0);
    let text = number
        .as_string()
        .ok_or_else(|| super::invalid_value("invalid JSON numeric record"))?;
    if !text.contains(['.', 'e', 'E'])
        && text.parse::<i64>().is_err()
        && text.parse::<u64>().is_err()
    {
        return Err(super::invalid_value("JSON integer is out of range"));
    }
    let number = serde_json::from_str::<serde_json::Number>(text.as_ref())
        .map_err(|_| super::invalid_value("invalid JSON numeric record"))?;
    Ok(serde_json::Value::Number(number))
}
