/// ABI provider registry that merges manifests in deterministic order.
#[derive(Debug, Clone, Default)]
pub struct AbiProviderRegistry {
    providers: std::collections::BTreeMap<String, crate::PluginManifest>,
    operations: std::collections::BTreeMap<crate::ProviderOperationId, crate::OperationMetadata>,
    source_endpoints: std::collections::BTreeMap<EndpointRegistryKey, crate::EndpointMetadata>,
    sink_endpoints: std::collections::BTreeMap<EndpointRegistryKey, crate::EndpointMetadata>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct EndpointRegistryKey {
    provider: String,
    endpoint: String,
}

struct EndpointIdentity<'a> {
    provider: &'a str,
    endpoint: &'a str,
}

impl EndpointRegistryKey {
    fn new(identity: EndpointIdentity<'_>) -> Self {
        Self {
            provider: identity.provider.to_string(),
            endpoint: identity.endpoint.to_string(),
        }
    }
}

impl AbiProviderRegistry {
    /// Create an empty provider registry.
    pub const fn new() -> Self {
        Self {
            providers: std::collections::BTreeMap::new(),
            operations: std::collections::BTreeMap::new(),
            source_endpoints: std::collections::BTreeMap::new(),
            sink_endpoints: std::collections::BTreeMap::new(),
        }
    }

    /// Register one provider manifest, rejecting duplicate provider or operation names.
    pub fn register_manifest(
        &mut self,
        manifest: crate::PluginManifest,
    ) -> crate::RegistryResult<()> {
        let provider_name = manifest.provider.name.clone();
        if self.providers.contains_key(&provider_name) {
            return Err(crate::TransformRegistryError::DuplicateProviderName {
                name: provider_name,
            });
        }

        let mut pending_operations = std::collections::HashSet::new();
        for operation in &manifest.operations {
            let key = crate::ProviderOperationId::new(&provider_name, &operation.name);
            if self.operations.contains_key(&key) || !pending_operations.insert(key.clone()) {
                return Err(
                    crate::TransformRegistryError::DuplicateProviderOperationName {
                        name: key.canonical_name(),
                    },
                );
            }
        }

        let mut pending_source_endpoints = std::collections::HashSet::new();
        for endpoint in &manifest.source_endpoints {
            ensure_endpoint_mode(endpoint, crate::EndpointMode::Source)?;
            let key = EndpointRegistryKey::new(EndpointIdentity {
                provider: &provider_name,
                endpoint: &endpoint.name,
            });
            if self.source_endpoints.contains_key(&key) || !pending_source_endpoints.insert(key) {
                return Err(
                    crate::TransformRegistryError::DuplicateProviderSourceEndpointName {
                        provider: provider_name.clone(),
                        endpoint: endpoint.name.clone(),
                    },
                );
            }
        }

        let mut pending_sink_endpoints = std::collections::HashSet::new();
        for endpoint in &manifest.sink_endpoints {
            ensure_endpoint_mode(endpoint, crate::EndpointMode::Sink)?;
            let key = EndpointRegistryKey::new(EndpointIdentity {
                provider: &provider_name,
                endpoint: &endpoint.name,
            });
            if self.sink_endpoints.contains_key(&key) || !pending_sink_endpoints.insert(key) {
                return Err(
                    crate::TransformRegistryError::DuplicateProviderSinkEndpointName {
                        provider: provider_name.clone(),
                        endpoint: endpoint.name.clone(),
                    },
                );
            }
        }

        for operation in &manifest.operations {
            let previous = self.operations.insert(
                crate::ProviderOperationId::new(&provider_name, &operation.name),
                operation.clone(),
            );
            assert!(previous.is_none());
        }
        for endpoint in &manifest.source_endpoints {
            let previous = self.source_endpoints.insert(
                EndpointRegistryKey::new(EndpointIdentity {
                    provider: &provider_name,
                    endpoint: &endpoint.name,
                }),
                endpoint.clone(),
            );
            assert!(previous.is_none());
        }
        for endpoint in &manifest.sink_endpoints {
            let previous = self.sink_endpoints.insert(
                EndpointRegistryKey::new(EndpointIdentity {
                    provider: &provider_name,
                    endpoint: &endpoint.name,
                }),
                endpoint.clone(),
            );
            assert!(previous.is_none());
        }
        let previous = self.providers.insert(provider_name, manifest);
        assert!(previous.is_none());
        Ok(())
    }

    /// Return provider manifests sorted by provider name.
    pub fn list_manifests(&self) -> Vec<crate::PluginManifest> {
        self.providers.values().cloned().collect()
    }

    /// Return merged operations sorted by provider then operation name.
    pub fn list_operations(&self) -> Vec<crate::OperationMetadata> {
        self.operations.values().cloned().collect()
    }

    /// Return canonical provider-qualified operation identities in deterministic order.
    pub fn list_operation_ids(&self) -> Vec<crate::ProviderOperationId> {
        self.operations.keys().cloned().collect()
    }

    /// Return merged source endpoints sorted by provider and endpoint name.
    pub fn list_source_endpoints(&self) -> Vec<(String, crate::EndpointMetadata)> {
        self.source_endpoints
            .iter()
            .map(|(key, endpoint)| (key.provider.clone(), endpoint.clone()))
            .collect()
    }

    /// Return merged sink endpoints sorted by provider and endpoint name.
    pub fn list_sink_endpoints(&self) -> Vec<(String, crate::EndpointMetadata)> {
        self.sink_endpoints
            .iter()
            .map(|(key, endpoint)| (key.provider.clone(), endpoint.clone()))
            .collect()
    }

    /// Resolve the provider manifest and operation metadata for an unambiguous operation alias.
    pub fn resolve_operation(
        &self,
        operation: &str,
    ) -> Option<(crate::PluginManifest, crate::OperationMetadata)> {
        let mut matches = self
            .operations
            .iter()
            .filter(|(key, _operation)| key.operation == operation);
        let (key, operation_metadata) = matches.next()?;
        if matches.next().is_some() {
            return None;
        }
        let provider_manifest = self.providers.get(&key.provider)?.clone();
        Some((provider_manifest, operation_metadata.clone()))
    }

    /// Resolve the provider manifest and operation metadata for a canonical provider/operation ID.
    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::ambiguous_params,
            reason = "the published compatibility method preserves provider and operation string parameters"
        )
    )]
    pub fn resolve_provider_operation(
        &self,
        provider: &str,
        operation: &str,
    ) -> Option<(crate::PluginManifest, crate::OperationMetadata)> {
        let key = crate::ProviderOperationId::new(provider, operation);
        let operation_metadata = self.operations.get(&key)?.clone();
        let provider_manifest = self.providers.get(provider)?.clone();
        Some((provider_manifest, operation_metadata))
    }

    /// Resolve the provider manifest and endpoint metadata for a source endpoint.
    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::ambiguous_params,
            reason = "the published compatibility method preserves provider and endpoint string parameters"
        )
    )]
    pub fn resolve_source_endpoint(
        &self,
        provider: &str,
        endpoint: &str,
    ) -> Option<(crate::PluginManifest, crate::EndpointMetadata)> {
        self.resolve_endpoint(
            EndpointIdentity { provider, endpoint },
            crate::EndpointMode::Source,
        )
    }

    /// Resolve the provider manifest and endpoint metadata for a sink endpoint.
    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::ambiguous_params,
            reason = "the published compatibility method preserves provider and endpoint string parameters"
        )
    )]
    pub fn resolve_sink_endpoint(
        &self,
        provider: &str,
        endpoint: &str,
    ) -> Option<(crate::PluginManifest, crate::EndpointMetadata)> {
        self.resolve_endpoint(
            EndpointIdentity { provider, endpoint },
            crate::EndpointMode::Sink,
        )
    }

    fn resolve_endpoint(
        &self,
        identity: EndpointIdentity<'_>,
        mode: crate::EndpointMode,
    ) -> Option<(crate::PluginManifest, crate::EndpointMetadata)> {
        let key = EndpointRegistryKey::new(EndpointIdentity {
            provider: identity.provider,
            endpoint: identity.endpoint,
        });
        let endpoint_metadata = match mode {
            crate::EndpointMode::Source => self.source_endpoints.get(&key),
            crate::EndpointMode::Sink => self.sink_endpoints.get(&key),
            crate::EndpointMode::Transform => None,
        }?
        .clone();
        let provider_manifest = self.providers.get(identity.provider)?.clone();
        Some((provider_manifest, endpoint_metadata))
    }
}

#[cfg_attr(
    dylint,
    allow(
        tigerstyle::missing_const_fn,
        reason = "stable enum equality and owned endpoint error construction are not const-compatible"
    )
)]
fn ensure_endpoint_mode(
    endpoint: &crate::EndpointMetadata,
    expected: crate::EndpointMode,
) -> crate::RegistryResult<()> {
    if endpoint.mode != expected {
        return Err(
            crate::TransformRegistryError::ProviderEndpointModeMismatch {
                endpoint: endpoint.name.clone(),
                expected,
                actual: endpoint.mode,
            },
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    include!("tests/fixtures.rs");
    include!("tests/registration.rs");
    include!("tests/endpoints.rs");
}
