/// Canonical transformation `type` name for mid-pipeline provider transform steps.
pub const PROVIDER_TRANSFORM_TYPE_NAME: &str = "ProviderTransform";

/// Upper bound on extra parameters accepted by one `ProviderTransform` step.
const MAX_PROVIDER_TRANSFORM_PARAMS: usize = 128;

/// Validate a symbolic alias key used in `io.source_endpoints` or `io.sink_endpoints`.
pub fn validate_named_endpoint_alias(alias: &str) -> Result<(), &'static str> {
    let trimmed = alias.trim();
    if trimmed.is_empty() || trimmed != alias {
        return Err("named endpoint alias must be non-empty without surrounding whitespace");
    }
    let bytes = alias.as_bytes();
    if !bytes[0].is_ascii_alphanumeric()
        || !bytes
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
    {
        return Err("named endpoint alias must be a symbolic identifier");
    }
    if ProviderEndpointSpec::param_is_sensitive(alias)
        || ProviderEndpointSpec::value_contains_inline_credentials(alias)
    {
        return Err("named endpoint alias must not embed inline credential material");
    }
    Ok(())
}

/// Durable mid-pipeline provider transform request (`InvokeTransform`); zero credentials.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(transparent)]
pub struct ProviderTransformSpec {
    endpoint: ProviderEndpointSpec,
}

impl<'de> serde::Deserialize<'de> for ProviderTransformSpec {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let endpoint = <ProviderEndpointSpec as serde::Deserialize>::deserialize(deserializer)?;
        Ok(Self { endpoint })
    }
}

impl ProviderTransformSpec {
    /// Construct a credential-free mid-pipeline provider transform request.
    pub fn new(request: ProviderEndpointRequest) -> Result<Self, &'static str> {
        Ok(Self {
            endpoint: ProviderEndpointSpec::new(request)?,
        })
    }

    /// Wrap an already-validated endpoint request as a mid-pipeline provider transform.
    pub fn from_endpoint(endpoint: ProviderEndpointSpec) -> Self {
        Self { endpoint }
    }

    /// Borrow the underlying credential-free `ProviderEndpointSpec`.
    pub fn as_endpoint(&self) -> &ProviderEndpointSpec {
        &self.endpoint
    }

    /// Consume and return the underlying `ProviderEndpointSpec`.
    pub fn into_endpoint(self) -> ProviderEndpointSpec {
        self.endpoint
    }

    pub fn provider(&self) -> &str {
        self.endpoint.provider()
    }

    pub fn endpoint(&self) -> &str {
        self.endpoint.endpoint()
    }

    pub fn params(
        &self,
    ) -> &alloc::collections::BTreeMap<alloc::string::String, alloc::string::String> {
        self.endpoint.params()
    }

    /// Parse and validate a `ProviderTransform` step from `(key, value)` parameter pairs.
    ///
    /// Expects required `"provider"` and `"endpoint"` keys; all other keys are forwarded
    /// as typed scalar endpoint parameters after inline-credential screening.
    pub fn from_param_pairs<'a, I>(pairs: I) -> Result<Self, &'static str>
    where
        I: IntoIterator<Item = (&'a str, &'a str)>,
    {
        let mut provider: Option<alloc::string::String> = None;
        let mut endpoint: Option<alloc::string::String> = None;
        let mut params = alloc::collections::BTreeMap::new();
        for (key, value) in pairs {
            match key {
                "provider" => provider = Some(alloc::string::String::from(value)),
                "endpoint" => endpoint = Some(alloc::string::String::from(value)),
                _ => {
                    if params.len() >= MAX_PROVIDER_TRANSFORM_PARAMS && !params.contains_key(key) {
                        return Err("ProviderTransform exceeds maximum parameter count");
                    }
                    params.insert(
                        alloc::string::String::from(key),
                        alloc::string::String::from(value),
                    );
                }
            }
        }
        let provider = provider.ok_or("ProviderTransform requires a 'provider' parameter")?;
        let endpoint = endpoint.ok_or("ProviderTransform requires an 'endpoint' parameter")?;
        Self::new(ProviderEndpointRequest {
            provider,
            endpoint,
            params,
        })
    }

    /// Parse and validate a `ProviderTransform` step from a `TransformationSpec::params` map.
    pub fn from_transformation_params(
        params: &alloc::collections::BTreeMap<alloc::string::String, alloc::string::String>,
    ) -> Result<Self, &'static str> {
        Self::from_param_pairs(
            params
                .iter()
                .map(|(key, value)| (key.as_str(), value.as_str())),
        )
    }

    /// Parse and validate a `ProviderTransform` step from a `TransformationSpec`.
    pub fn from_transformation_spec(spec: &TransformationSpec) -> Result<Self, &'static str> {
        if spec.type_name != PROVIDER_TRANSFORM_TYPE_NAME {
            return Err("transformation is not a ProviderTransform");
        }
        let params = spec
            .params
            .as_ref()
            .ok_or("ProviderTransform requires params with provider and endpoint")?;
        Self::from_transformation_params(params)
    }

    /// Project back into flat `TransformationSpec::params` entries.
    pub fn to_transformation_params(
        &self,
    ) -> alloc::collections::BTreeMap<alloc::string::String, alloc::string::String> {
        let mut out = self.endpoint.params().clone();
        out.insert(
            alloc::string::String::from("provider"),
            alloc::string::String::from(self.endpoint.provider()),
        );
        out.insert(
            alloc::string::String::from("endpoint"),
            alloc::string::String::from(self.endpoint.endpoint()),
        );
        out
    }
}
