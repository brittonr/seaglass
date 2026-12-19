// Scalar-coercing deserializer for `TransformationSpec::params`.
//
// The canonical JSON shape writes every parameter as a string, but a hand-written pipeline
// naturally writes `"nulls_last": true` or `"limit": 5`, which failed with
// `invalid type: boolean \`true\`, expected a string at line 1 column 325` and named
// neither the parameter nor the fix. Scalars load as their text form; a sequence or map is
// refused with a hint about the JSON-string form the executor reads. Both JSON and the
// Preserves projection decode through `serde_json`, so `deserialize_any` is available.

type ParamMap = alloc::collections::BTreeMap<alloc::string::String, alloc::string::String>;

/// Cap on the capacity reserved from a deserializer size hint, so a hostile hint cannot
/// request a large allocation up front.
const PARAM_MAP_RESERVATION_LIMIT: usize = 256;

/// Deserialize `params`, coercing scalar JSON values to their text form.
pub(crate) fn deserialize_param_map<'de, D>(deserializer: D) -> Result<Option<ParamMap>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    deserializer.deserialize_option(OptionalParamMapVisitor)
}

struct OptionalParamMapVisitor;

impl<'de> serde::de::Visitor<'de> for OptionalParamMapVisitor {
    type Value = Option<ParamMap>;

    fn expecting(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str("a map of parameter names to values")
    }

    fn visit_none<E: serde::de::Error>(self) -> Result<Self::Value, E> {
        Ok(None)
    }

    fn visit_unit<E: serde::de::Error>(self) -> Result<Self::Value, E> {
        Ok(None)
    }

    fn visit_some<D2: serde::Deserializer<'de>>(
        self,
        deserializer: D2,
    ) -> Result<Self::Value, D2::Error> {
        deserializer.deserialize_map(ParamMapVisitor).map(Some)
    }
}

struct ParamMapVisitor;

impl<'de> serde::de::Visitor<'de> for ParamMapVisitor {
    type Value = ParamMap;

    fn expecting(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str("a map of parameter names to values")
    }

    fn visit_map<A: serde::de::MapAccess<'de>>(
        self,
        mut access: A,
    ) -> Result<Self::Value, A::Error> {
        let reservation = access
            .size_hint()
            .unwrap_or(0)
            .min(PARAM_MAP_RESERVATION_LIMIT);
        let mut entries = alloc::vec::Vec::with_capacity(reservation);
        while let Some(key) = access.next_key::<alloc::string::String>()? {
            entries.push((key, access.next_value::<ParamText>()?.0));
        }
        Ok(entries.into_iter().collect())
    }
}

struct ParamText(alloc::string::String);

impl<'de> serde::Deserialize<'de> for ParamText {
    fn deserialize<D2: serde::Deserializer<'de>>(deserializer: D2) -> Result<Self, D2::Error> {
        deserializer.deserialize_any(ParamTextVisitor).map(ParamText)
    }
}

struct ParamTextVisitor;

impl serde::de::Visitor<'_> for ParamTextVisitor {
    type Value = alloc::string::String;

    fn expecting(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str(
            "a parameter value (text, a number, or a boolean; write an array or object as a JSON string)",
        )
    }

    fn visit_str<E: serde::de::Error>(self, value: &str) -> Result<Self::Value, E> {
        Ok(alloc::string::String::from(value))
    }

    fn visit_string<E: serde::de::Error>(
        self,
        value: alloc::string::String,
    ) -> Result<Self::Value, E> {
        Ok(value)
    }

    fn visit_bool<E: serde::de::Error>(self, value: bool) -> Result<Self::Value, E> {
        Ok(alloc::string::ToString::to_string(&value))
    }

    fn visit_i64<E: serde::de::Error>(self, value: i64) -> Result<Self::Value, E> {
        Ok(alloc::string::ToString::to_string(&value))
    }

    fn visit_u64<E: serde::de::Error>(self, value: u64) -> Result<Self::Value, E> {
        Ok(alloc::string::ToString::to_string(&value))
    }

    fn visit_f64<E: serde::de::Error>(self, value: f64) -> Result<Self::Value, E> {
        Ok(alloc::string::ToString::to_string(&value))
    }
}

