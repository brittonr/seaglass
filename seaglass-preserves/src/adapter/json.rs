//! JSON-specific envelope validation and feature-independent serialization.

use preserves::ValueImpl;
use serde::ser::{SerializeMap, SerializeSeq};

mod atoms;
mod projection;

/// Preserve logical JSON numbers independently of serde_json feature unification.
pub(super) struct ValueRef<'a>(pub(super) &'a serde_json::Value);

impl serde::Serialize for ValueRef<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.0 {
            serde_json::Value::Null => serializer.serialize_unit(),
            serde_json::Value::Bool(value) => serializer.serialize_bool(*value),
            serde_json::Value::Number(number) => {
                if let Some(value) = number.as_i64() {
                    return serializer.serialize_i64(value);
                }
                if let Some(value) = number.as_u64() {
                    return serializer.serialize_u64(value);
                }
                let text = number.to_string();
                if !text.contains(['.', 'e', 'E']) {
                    return Err(serde::ser::Error::custom("JSON integer is out of range"));
                }
                let value = number
                    .as_f64()
                    .filter(|value| value.is_finite())
                    .ok_or_else(|| serde::ser::Error::custom("JSON number is out of range"))?;
                serializer.serialize_f64(value)
            }
            serde_json::Value::String(value) => serializer.serialize_str(value),
            serde_json::Value::Array(values) => {
                let mut sequence = serializer.serialize_seq(Some(values.len()))?;
                for value in values {
                    sequence.serialize_element(&ValueRef(value))?;
                }
                sequence.end()
            }
            serde_json::Value::Object(values) => {
                let mut object = serializer.serialize_map(Some(values.len()))?;
                for (name, value) in values {
                    object.serialize_entry(name, &ValueRef(value))?;
                }
                object.end()
            }
        }
    }
}

fn invalid_value(reason: &'static str) -> crate::PreservesError {
    crate::PreservesError::TypedDecode(reason.to_string())
}

pub(super) fn decode_envelope(
    envelope: preserves::Value<preserves::IOValue>,
    profile: crate::PreservesProfile<'_>,
    limits: crate::PreservesLimits,
) -> Result<serde_json::Value, crate::PreservesError> {
    if !envelope.is_simple_record(crate::PRESERVES_ENVELOPE_ROOT, Some(3)) {
        return Err(crate::PreservesError::Malformed(
            "Preserves envelope requires schema version, kind, and payload".to_string(),
        ));
    }
    validate_envelope_profile(&envelope, profile)?;
    projection::project(projection::Request {
        payload: envelope.index(2),
        limits,
    })
}

fn validate_envelope_profile(
    envelope: &preserves::Value<preserves::IOValue>,
    profile: crate::PreservesProfile<'_>,
) -> Result<(), crate::PreservesError> {
    let version = envelope.index(0);
    let kind = envelope.index(1);
    let version = version
        .as_string()
        .ok_or_else(|| invalid_value("invalid Preserves schema version"))?;
    let kind = kind
        .as_string()
        .ok_or_else(|| invalid_value("invalid Preserves kind"))?;
    validate_profile_identity((version, kind), profile)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "Cow string comparison, ownership conversion, and allocated error strings use non-const APIs"
    )
)]
fn validate_profile_identity(
    (version, kind): (std::borrow::Cow<'_, str>, std::borrow::Cow<'_, str>),
    profile: crate::PreservesProfile<'_>,
) -> Result<(), crate::PreservesError> {
    // Both fields have been type-checked before reporting profile mismatches.
    if version != profile.schema_version {
        return Err(crate::PreservesError::UnsupportedSchemaVersion {
            expected: profile.schema_version.to_string(),
            actual: version.into_owned(),
        });
    }
    if kind != profile.kind {
        return Err(crate::PreservesError::UnsupportedKind {
            expected: profile.kind.to_string(),
            actual: kind.into_owned(),
        });
    }
    Ok(())
}
