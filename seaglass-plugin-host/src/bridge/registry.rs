//! `ProviderEndpointRegistry` and `ProviderEndpointHost` implementations for `ProcessPortHost`.

use seaglass_registry_model::{ProviderEndpointHost, ProviderEndpointRegistry};

impl ProviderEndpointRegistry for super::single::ProcessPortHost {
    fn resolve_source_endpoint(
        &self,
        provider: &str,
        endpoint: &str,
    ) -> Option<(
        seaglass_registry_model::PluginManifest,
        seaglass_registry_model::EndpointMetadata,
    )> {
        if self.manifest.provider.name != provider {
            return None;
        }
        let metadata = self
            .manifest
            .source_endpoints
            .iter()
            .find(|item| item.name == endpoint)?
            .clone();
        Some((self.manifest.clone(), metadata))
    }

    fn resolve_sink_endpoint(
        &self,
        provider: &str,
        endpoint: &str,
    ) -> Option<(
        seaglass_registry_model::PluginManifest,
        seaglass_registry_model::EndpointMetadata,
    )> {
        if self.manifest.provider.name != provider {
            return None;
        }
        let metadata = self
            .manifest
            .sink_endpoints
            .iter()
            .find(|item| item.name == endpoint)?
            .clone();
        Some((self.manifest.clone(), metadata))
    }

    fn resolve_transform_endpoint(
        &self,
        provider: &str,
        endpoint: &str,
    ) -> Option<(
        seaglass_registry_model::PluginManifest,
        seaglass_registry_model::EndpointMetadata,
    )> {
        if self.manifest.provider.name != provider {
            return None;
        }
        let metadata = self
            .manifest
            .transform_endpoints
            .iter()
            .find(|item| item.name == endpoint)?
            .clone();
        Some((self.manifest.clone(), metadata))
    }
}

impl ProviderEndpointHost for super::single::ProcessPortHost {
    fn endpoint_policy(&self) -> seaglass_registry_model::ProviderEndpointPolicy {
        self.policy.clone()
    }

    fn endpoint_policy_for_provider(
        &self,
        _provider: &str,
    ) -> seaglass_registry_model::ProviderEndpointPolicy {
        self.endpoint_policy()
    }

    fn validate_source_invocation(
        &self,
        endpoint: &seaglass_registry_model::ProviderEndpointSpec,
        _params: &std::collections::BTreeMap<String, seaglass_registry_model::AbiValue>,
    ) -> Result<(), seaglass_registry_model::ProviderHostError> {
        let (_, metadata) = self
            .resolve_source_endpoint(endpoint.provider(), endpoint.endpoint())
            .ok_or_else(|| {
                seaglass_registry_model::ProviderHostError::Configuration(
                    "unregistered process-port source endpoint".to_string(),
                )
            })?;
        super::policy::ensure_source_endpoint_capabilities(&metadata)?;
        self.admit_endpoint(&metadata, &self.policy.allowed_capabilities)
    }

    fn validate_transform_invocation(
        &self,
        endpoint: &seaglass_registry_model::ProviderEndpointSpec,
        _params: &std::collections::BTreeMap<String, seaglass_registry_model::AbiValue>,
    ) -> Result<(), seaglass_registry_model::ProviderHostError> {
        let (_, metadata) = self
            .resolve_transform_endpoint(endpoint.provider(), endpoint.endpoint())
            .ok_or_else(|| {
                seaglass_registry_model::ProviderHostError::Configuration(
                    "unregistered process-port transform endpoint".to_string(),
                )
            })?;
        super::policy::ensure_transform_endpoint_capabilities(&metadata)?;
        self.admit_endpoint(&metadata, &self.policy.allowed_capabilities)
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "stable Rust does not support const trait implementation methods"
        )
    )]
    fn preferred_data_plane_format(
        &self,
        provider: &str,
    ) -> seaglass_registry_model::DataPlaneFormat {
        if self.manifest.provider.name == provider {
            self.preferred_format
        } else {
            seaglass_registry_model::DataPlaneFormat::Parquet
        }
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "stable Rust does not support const trait implementation methods"
        )
    )]
    fn stream_host(&self) -> Option<&dyn seaglass_registry_model::ProviderEndpointStreamHost> {
        Some(self)
    }

    fn sink_facts(
        &self,
        endpoint: &seaglass_registry_model::ProviderEndpointSpec,
        max_rows: u64,
        max_bytes: u64,
    ) -> Result<
        seaglass_registry_model::SharedSinkPolicyFacts,
        seaglass_registry_model::ProviderHostError,
    > {
        debug_assert!(!endpoint.endpoint().is_empty());
        let (_, metadata) = self
            .resolve_sink_endpoint(endpoint.provider(), endpoint.endpoint())
            .ok_or_else(|| {
                seaglass_registry_model::ProviderHostError::Configuration(
                    "unregistered process-port sink endpoint".to_string(),
                )
            })?;
        self.admit_endpoint(&metadata, &self.policy.allowed_capabilities)?;
        let declaration = metadata.sink_declaration.as_ref().ok_or_else(|| {
            seaglass_registry_model::ProviderHostError::BoundaryViolation(
                "process-port sink endpoint must declare sink_declaration".to_string(),
            )
        })?;
        let params = super::policy::typed_endpoint_params(
            endpoint,
            &metadata,
            self.policy.limits.max_parameters,
        )?;
        let bounded_rows = max_rows.min(self.policy.limits.max_rows);
        let bounded_bytes = max_bytes.min(self.policy.limits.max_payload_bytes);
        let wire_request = seaglass_registry_model::ProcessPortRequest::PlanSink {
            protocol_version: seaglass_registry_model::PROCESS_PORT_PROTOCOL_VERSION.to_string(),
            provider: endpoint.provider().to_string(),
            endpoint: endpoint.endpoint().to_string(),
            params,
            max_rows: bounded_rows,
            max_bytes: bounded_bytes,
        };
        let facts = match self
            .call(&wire_request)
            .map_err(seaglass_registry_model::ProviderHostError::BoundaryViolation)?
        {
            seaglass_registry_model::ProcessPortResponse::PlanSink { facts, .. } => facts,
            seaglass_registry_model::ProcessPortResponse::Error { message, .. } => {
                return Err(seaglass_registry_model::ProviderHostError::Configuration(
                    format!("process-port plan_sink rejected: {message}"),
                ));
            }
            seaglass_registry_model::ProcessPortResponse::Manifest { .. }
            | seaglass_registry_model::ProcessPortResponse::InvokeSink { .. }
            | seaglass_registry_model::ProcessPortResponse::InvokeSinkBatch { .. }
            | seaglass_registry_model::ProcessPortResponse::InvokeSource { .. }
            | seaglass_registry_model::ProcessPortResponse::InvokeSourceNext { .. }
            | seaglass_registry_model::ProcessPortResponse::InvokeTransform { .. }
            | seaglass_registry_model::ProcessPortResponse::InvokeTransformBatch { .. } => {
                return Err(
                    seaglass_registry_model::ProviderHostError::BoundaryViolation(
                        "process-port returned unexpected response to plan_sink".to_string(),
                    ),
                );
            }
        };
        debug_assert!(bounded_rows <= self.policy.limits.max_rows);
        let bounds = SinkClampBounds {
            max_rows: bounded_rows,
            max_bytes: bounded_bytes,
        };
        clamp_and_admit_sink_facts(self, facts, declaration, bounds)
    }
}

struct SinkClampBounds {
    max_rows: u64,
    max_bytes: u64,
}

fn clamp_and_admit_sink_facts(
    host: &super::single::ProcessPortHost,
    mut facts: seaglass_registry_model::SharedSinkPolicyFacts,
    declaration: &seaglass_registry_model::PluginSinkDeclaration,
    bounds: SinkClampBounds,
) -> Result<
    seaglass_registry_model::SharedSinkPolicyFacts,
    seaglass_registry_model::ProviderHostError,
> {
    debug_assert!(!host.authority_handle.is_empty());
    if facts.target.kind != seaglass_registry_model::SharedSinkTargetKind::ExternalProcess {
        return Err(
            seaglass_registry_model::ProviderHostError::BoundaryViolation(
                "process-port sink facts must use target kind external_process".to_string(),
            ),
        );
    }
    seaglass_registry_model::validate_sink_mode_against_declaration(facts.write_mode, declaration)
        .map_err(seaglass_registry_model::ProviderHostError::BoundaryViolation)?;
    super::policy::validate_sink_facts_idempotency(&facts, declaration)?;
    // Host owns authority_ref, timeout ceiling, and row/byte bounds.
    facts.target.authority_ref = Some(host.authority_handle.clone());
    facts.timeout_millis = Some(
        facts
            .timeout_millis
            .map_or(host.timeout_millis(), |ms| ms.min(host.timeout_millis())),
    );
    facts.bounds.max_rows = Some(
        facts
            .bounds
            .max_rows
            .map_or(bounds.max_rows, |rows| rows.min(bounds.max_rows)),
    );
    facts.bounds.max_bytes = Some(
        facts
            .bounds
            .max_bytes
            .map_or(bounds.max_bytes, |bytes| bytes.min(bounds.max_bytes)),
    );
    let decision = seaglass_registry_model::evaluate_shared_sink_policy(&facts);
    if !decision.admitted {
        return Err(
            seaglass_registry_model::ProviderHostError::BoundaryViolation(format!(
                "process-port sink facts denied: {}",
                decision
                    .diagnostic
                    .unwrap_or_else(|| "policy violation".to_string())
            )),
        );
    }
    debug_assert_eq!(
        facts.target.authority_ref.as_deref(),
        Some(host.authority_handle.as_str())
    );
    Ok(facts)
}
