const BLAKE3_HEX_DIGEST_LEN: usize = 64;

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "ProviderHostError contains owned String whose destructor cannot run in const fn"
    )
)]
pub(crate) fn adapter_error_to_executor(
    error: seaglass_registry_model::ProviderHostError,
) -> crate::executor::ExecutorError {
    match error {
        seaglass_registry_model::ProviderHostError::Configuration(message) => {
            crate::executor::ExecutorError::Configuration(message)
        }
        seaglass_registry_model::ProviderHostError::BoundaryViolation(message) => {
            crate::executor::ExecutorError::BoundaryViolation(message)
        }
    }
}

struct EndpointParamInput<'a> {
    key: &'a str,
    value: &'a str,
    kind: Option<&'a seaglass_registry_model::ParameterValueType>,
}

pub(crate) fn endpoint_params(
    requested: &seaglass_kernel::pipeline::config::ProviderEndpointSpec,
    metadata: &seaglass_registry_model::EndpointMetadata,
    policy: &seaglass_registry_model::ProviderEndpointPolicy,
) -> Result<
    std::collections::BTreeMap<String, seaglass_registry_model::AbiValue>,
    crate::executor::ExecutorError,
> {
    debug_assert_ne!(requested.provider().len(), 0);
    debug_assert_ne!(metadata.name.len(), 0);
    let Ok(param_count) = u32::try_from(requested.params().len()) else {
        return Err(crate::executor::ExecutorError::Configuration(
            "provider parameters exceed host limit".into(),
        ));
    };
    if param_count > policy.limits.max_parameters {
        return Err(crate::executor::ExecutorError::Configuration(
            "provider parameters exceed host limit".into(),
        ));
    }
    let params = requested
        .params()
        .iter()
        .map(|(key, value)| {
            let field = metadata
                .parameter_schema
                .fields
                .iter()
                .find(|entry| entry.name == *key);
            if field.is_none() && !metadata.parameter_schema.allow_extra {
                return Err(crate::executor::ExecutorError::Configuration(format!(
                    "unknown provider parameter: {key}"
                )));
            }
            let converted = convert_endpoint_param(EndpointParamInput {
                key,
                value,
                kind: field.map(|entry| &entry.value_type),
            })?;
            Ok((key.clone(), converted))
        })
        .collect::<Result<std::collections::BTreeMap<_, _>, _>>()?;
    for field in &metadata.parameter_schema.fields {
        if field.required && !params.contains_key(&field.name) && field.default_value.is_none() {
            return Err(crate::executor::ExecutorError::Configuration(format!(
                "missing provider parameter: {}",
                field.name
            )));
        }
    }
    seaglass_registry_model::validate_capabilities(
        &metadata.capabilities,
        &policy.allowed_capabilities,
    )
    .map_err(|error| crate::executor::ExecutorError::BoundaryViolation(error.message))?;
    Ok(params)
}

fn convert_endpoint_param(
    input: EndpointParamInput<'_>,
) -> Result<seaglass_registry_model::AbiValue, crate::executor::ExecutorError> {
    let key = input.key;
    let value = input.value;
    debug_assert_ne!(key.len(), 0);
    debug_assert_ne!(key.trim().len(), 0);
    match input.kind {
        Some(seaglass_registry_model::ParameterValueType::Integer) => Ok(
            seaglass_registry_model::AbiValue::I64(value.parse().map_err(|_| {
                crate::executor::ExecutorError::Configuration(format!(
                    "invalid integer provider parameter: {key}"
                ))
            })?),
        ),
        Some(seaglass_registry_model::ParameterValueType::Float) => Ok(
            seaglass_registry_model::AbiValue::F64(value.parse().map_err(|_| {
                crate::executor::ExecutorError::Configuration(format!(
                    "invalid float provider parameter: {key}"
                ))
            })?),
        ),
        Some(seaglass_registry_model::ParameterValueType::Boolean) => Ok(
            seaglass_registry_model::AbiValue::Bool(value.parse().map_err(|_| {
                crate::executor::ExecutorError::Configuration(format!(
                    "invalid boolean provider parameter: {key}"
                ))
            })?),
        ),
        Some(
            seaglass_registry_model::ParameterValueType::Array(_)
            | seaglass_registry_model::ParameterValueType::Object(_),
        ) => Err(crate::executor::ExecutorError::Configuration(format!(
            "provider parameter requires a structured host binding: {key}"
        ))),
        Some(seaglass_registry_model::ParameterValueType::Enum(allowed)) => {
            if !allowed.iter().any(|candidate| candidate == value) {
                return Err(crate::executor::ExecutorError::Configuration(format!(
                    "invalid enum provider parameter: {key}"
                )));
            }
            Ok(seaglass_registry_model::AbiValue::String(value.to_string()))
        }
        Some(
            seaglass_registry_model::ParameterValueType::String
            | seaglass_registry_model::ParameterValueType::Column
            | seaglass_registry_model::ParameterValueType::Regex,
        )
        | None => Ok(seaglass_registry_model::AbiValue::String(value.to_string())),
    }
}

pub(crate) fn invocation(
    endpoint: &seaglass_kernel::pipeline::config::ProviderEndpointSpec,
    metadata: &seaglass_registry_model::EndpointMetadata,
    policy: &seaglass_registry_model::ProviderEndpointPolicy,
    node_id: &str,
) -> Result<crate::provider_boundary::ProviderEndpointInvocation, crate::executor::ExecutorError> {
    Ok(crate::provider_boundary::ProviderEndpointInvocation::new(
        endpoint.provider(),
        endpoint.endpoint(),
        node_id,
    )
    .with_params(endpoint_params(endpoint, metadata, policy)?))
}

pub(crate) fn endpoint_params_hash(
    params: &std::collections::BTreeMap<String, seaglass_registry_model::AbiValue>,
) -> Result<blake3::Hash, crate::executor::ExecutorError> {
    let mut hasher = blake3::Hasher::new();
    serde_json::to_writer(&mut hasher, params).map_err(|error| {
        crate::executor::ExecutorError::Configuration(format!(
            "provider parameters cannot be hashed: {error}"
        ))
    })?;
    Ok(hasher.finalize())
}

pub(crate) fn canonical_blake3_digest(digest: &str) -> bool {
    digest.len() == BLAKE3_HEX_DIGEST_LEN
        && digest
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

pub(crate) fn ensure_receipt_identity(
    receipt: &seaglass_registry_model::ExecutionReceipt,
    endpoint: &seaglass_kernel::pipeline::config::ProviderEndpointSpec,
    mode: seaglass_registry_model::ExecutionMode,
    params_hash: &blake3::Hash,
) -> Result<(), crate::executor::ExecutorError> {
    if receipt.provider != endpoint.provider()
        || receipt.operation != endpoint.endpoint()
        || receipt.mode != mode
    {
        return Err(crate::executor::ExecutorError::BoundaryViolation(
            "provider returned a mismatched endpoint receipt".into(),
        ));
    }
    if receipt.params_hash != params_hash.to_hex().as_str() {
        return Err(crate::executor::ExecutorError::BoundaryViolation(
            "provider endpoint receipt does not match requested parameters".into(),
        ));
    }
    Ok(())
}

/// Coordinates identifying one mid-pipeline provider transform invocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ReceiptStep {
    pub(crate) chunk_index: usize,
    pub(crate) node_index: usize,
    pub(crate) transformation_index: usize,
}

/// Observed mid-pipeline provider transform receipts for one execution.
/// Sorted deterministically by `(chunk_index, node_index, transformation_index)`.
#[derive(Debug, Default)]
pub(crate) struct ProviderReceiptLog(
    std::sync::Mutex<Vec<(ReceiptStep, seaglass_registry_model::ExecutionReceipt)>>,
);

impl ProviderReceiptLog {
    pub(crate) fn for_pipeline(pipeline: &crate::schema::Pipeline) -> Option<std::sync::Arc<Self>> {
        pipeline
            .pipeline
            .iter()
            .any(|node| {
                node.transformations.iter().any(|transformation| {
                    transformation.enabled
                        && transformation.type_name.as_str()
                            == seaglass_kernel::pipeline::PROVIDER_TRANSFORM_TYPE_NAME
                })
            })
            .then(|| std::sync::Arc::new(Self::default()))
    }

    pub(crate) fn record(
        &self,
        step: ReceiptStep,
        receipt: seaglass_registry_model::ExecutionReceipt,
    ) {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push((step, receipt));
    }

    pub(crate) fn observed(
        log: &Option<std::sync::Arc<Self>>,
    ) -> Vec<seaglass_registry_model::ExecutionReceipt> {
        let Some(log) = log.as_ref() else {
            return Vec::new();
        };
        let mut entries = log
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        entries.sort_by_key(|(step, _)| *step);
        entries.into_iter().map(|(_, receipt)| receipt).collect()
    }
}

pub use super::ninth::{ProviderSinkError, ProviderSourceError, ProviderTransformError};
