/// Named fields supplied before a provider request is validated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderEndpointRequest {
    pub provider: alloc::string::String,
    pub endpoint: alloc::string::String,
    pub params: alloc::collections::BTreeMap<alloc::string::String, alloc::string::String>,
}

/// An owned provider parameter supplied for validation before insertion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderParameter {
    pub key: alloc::string::String,
    pub value: alloc::string::String,
}

/// A borrowed provider parameter screened without allocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProviderParameterRef<'a> {
    pub key: &'a str,
    pub value: &'a str,
}

/// Durable endpoint request; the host, never the pipeline, supplies authority.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ProviderEndpointSpec {
    provider: alloc::string::String,
    endpoint: alloc::string::String,
    #[serde(skip_serializing_if = "alloc::collections::BTreeMap::is_empty")]
    params: alloc::collections::BTreeMap<alloc::string::String, alloc::string::String>,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ProviderEndpointWire {
    provider: alloc::string::String,
    endpoint: alloc::string::String,
    #[serde(
        default = "default_provider_params",
        deserialize_with = "deserialize_scalar_provider_params"
    )]
    params: alloc::collections::BTreeMap<alloc::string::String, alloc::string::String>,
}

struct ScalarEndpointParam(alloc::string::String);

impl<'de> serde::Deserialize<'de> for ScalarEndpointParam {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ScalarVisitor;

        impl serde::de::Visitor<'_> for ScalarVisitor {
            type Value = ScalarEndpointParam;

            fn expecting(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                formatter.write_str("a string, integer, or boolean endpoint parameter")
            }

            fn visit_str<E: serde::de::Error>(self, value: &str) -> Result<Self::Value, E> {
                Ok(ScalarEndpointParam(alloc::string::String::from(value)))
            }

            fn visit_string<E: serde::de::Error>(
                self,
                value: alloc::string::String,
            ) -> Result<Self::Value, E> {
                Ok(ScalarEndpointParam(value))
            }

            fn visit_bool<E: serde::de::Error>(self, value: bool) -> Result<Self::Value, E> {
                Ok(ScalarEndpointParam(alloc::string::String::from(if value {
                    "true"
                } else {
                    "false"
                })))
            }

            fn visit_i64<E: serde::de::Error>(self, value: i64) -> Result<Self::Value, E> {
                Ok(ScalarEndpointParam(alloc::string::ToString::to_string(
                    &value,
                )))
            }

            fn visit_u64<E: serde::de::Error>(self, value: u64) -> Result<Self::Value, E> {
                Ok(ScalarEndpointParam(alloc::string::ToString::to_string(
                    &value,
                )))
            }
        }

        deserializer.deserialize_any(ScalarVisitor)
    }
}

fn deserialize_scalar_provider_params<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<alloc::collections::BTreeMap<alloc::string::String, alloc::string::String>, D::Error> {
    let raw = <alloc::collections::BTreeMap<alloc::string::String, ScalarEndpointParam> as serde::Deserialize>::deserialize(
        deserializer,
    )?;
    Ok(raw.into_iter().map(|(key, value)| (key, value.0)).collect())
}

impl<'de> serde::Deserialize<'de> for ProviderEndpointSpec {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire = <ProviderEndpointWire as serde::Deserialize>::deserialize(deserializer)?;
        Self::new(ProviderEndpointRequest {
            provider: wire.provider,
            endpoint: wire.endpoint,
            params: wire.params,
        })
        .map_err(serde::de::Error::custom)
    }
}

impl ProviderEndpointSpec {
    /// Construct a credential-free request. This does not authorize host access.
    pub fn new(request: ProviderEndpointRequest) -> Result<Self, &'static str> {
        let ProviderEndpointRequest {
            provider,
            endpoint,
            params,
        } = request;
        if provider.trim().is_empty() || endpoint.trim().is_empty() {
            return Err("provider and endpoint must be nonempty");
        }
        if Self::value_contains_inline_credentials(&provider)
            || Self::value_contains_inline_credentials(&endpoint)
            || params.iter().any(|(key, value)| {
                Self::param_contains_inline_credentials(ProviderParameterRef { key, value })
            })
        {
            return Err("provider endpoint contains inline credential material");
        }
        Ok(Self {
            provider,
            endpoint,
            params,
        })
    }

    pub fn provider(&self) -> &str {
        &self.provider
    }

    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }

    pub fn params(
        &self,
    ) -> &alloc::collections::BTreeMap<alloc::string::String, alloc::string::String> {
        &self.params
    }

    pub fn set_param(&mut self, parameter: ProviderParameter) -> Result<(), &'static str> {
        let ProviderParameter { key, value } = parameter;
        if Self::param_contains_inline_credentials(ProviderParameterRef {
            key: &key,
            value: &value,
        }) {
            return Err("provider endpoint contains inline credential material");
        }
        self.params.insert(key, value);
        Ok(())
    }

    /// Identify parameter names which would persist raw authority rather than
    /// a host-resolved reference. Credential `_ref` fields require a host-owned
    /// `cred://` value (checked by `param_contains_inline_credentials`).
    pub fn param_is_sensitive(key: &str) -> bool {
        let bytes = key.as_bytes();
        if bytes
            .get(bytes.len().saturating_sub(4)..)
            .is_some_and(|suffix| suffix.eq_ignore_ascii_case(b"_ref"))
        {
            return false;
        }
        const SENSITIVE_PARTS: &[&str] = &[
            "password",
            "passwd",
            "pwd",
            "secret",
            "token",
            "credential",
            "cookie",
            "api_key",
            "api-key",
            "api.key",
            "apikey",
            "private_key",
            "private-key",
            "private.key",
            "privatekey",
            "access_key",
            "access-key",
            "access.key",
            "accesskey",
            "authorization",
            "dsn",
        ];
        SENSITIVE_PARTS.iter().any(|part| {
            let part = part.as_bytes();
            bytes
                .windows(part.len())
                .any(|window| window.eq_ignore_ascii_case(part))
        }) || (bytes.contains(&b'%')
            && SENSITIVE_PARTS
                .iter()
                .any(|part| contains_percent_decoded_part(bytes, part.as_bytes())))
    }

    /// Reject inline authority in a provider parameter. Credential `_ref` fields must
    /// contain a non-empty host-owned `cred://` reference, not a raw credential.
    pub fn param_contains_inline_credentials(parameter: ProviderParameterRef<'_>) -> bool {
        parameter_key_or_reference_is_sensitive(parameter)
            || Self::value_contains_inline_credentials(parameter.value)
    }

    /// Detect inline URL authority, credential assignments, and HTTP authorization
    /// values without allocating. Opaque `cred://` references remain safe.
    pub fn value_contains_inline_credentials(value: &str) -> bool {
        let value = value.trim();
        if contains_sensitive_assignment(value) || contains_http_authorization(value) {
            return true;
        }
        if contains_uri_userinfo(value.as_bytes()) {
            return true;
        }
        let value = if value
            .get(..5)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("jdbc:"))
        {
            &value[5..]
        } else {
            value
        };
        let Some((scheme, rest)) = value.split_once("://") else {
            return false;
        };
        if scheme.is_empty()
            || !scheme
                .bytes()
                .next()
                .is_some_and(|byte| byte.is_ascii_alphabetic())
            || !scheme
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'-' | b'.'))
        {
            return false;
        }
        // URI userinfo (including embedded and percent-encoded URIs) is handled
        // above; retain the existing query/connection-option key policy here.
        rest.split('#')
            .next()
            .unwrap_or_default()
            .split(['?', ';', '&'])
            .skip(1)
            .any(|pair| {
                pair.split_once('=').is_some_and(|(key, value)| {
                    parameter_key_or_reference_is_sensitive(ProviderParameterRef { key, value })
                })
            })
    }
}

fn default_provider_params(
) -> alloc::collections::BTreeMap<alloc::string::String, alloc::string::String> {
    alloc::collections::BTreeMap::new()
}
