//! Composite multi-provider out-of-process host (`seaglass.process-port.v1`).
//!
//! Loads multiple host-authorized `ProcessPortHostConfig` entries, discovers
//! each port's manifest, rejects duplicate provider names fail-closed, and
//! routes source/sink discovery, validation, planning, and dispatch to the
//! matching port with its own limits, timeout, and capability envelope.

use seaglass_registry_model::ProviderEndpointHost;

const MAX_PROCESS_PORTS: usize = 64;
const MAX_ALLOWED_CAPABILITIES: usize = 64;

/// Composite host routing multiple authorized `ProcessPortHost` instances by provider name.
#[derive(Debug)]
pub struct MultiProcessPortHost {
    pub(crate) ports: std::collections::BTreeMap<String, super::single::ProcessPortHost>,
    pub(crate) envelope_policy: seaglass_registry_model::ProviderEndpointPolicy,
}

impl MultiProcessPortHost {
    /// Load, validate, and handshake one or more process-port host config JSON files.
    pub fn from_config_files(
        paths: &[std::path::PathBuf],
    ) -> Result<Self, seaglass_registry_model::ProviderHostError> {
        if paths.is_empty() {
            return Err(seaglass_registry_model::ProviderHostError::Configuration(
                "at least one process-port host config file is required".to_string(),
            ));
        }
        if paths.len() > MAX_PROCESS_PORTS {
            return Err(seaglass_registry_model::ProviderHostError::Configuration(
                "process-port host config count exceeds host limit".to_string(),
            ));
        }
        let mut hosts = Vec::with_capacity(paths.len());
        for path in paths {
            hosts.push(super::single::ProcessPortHost::from_config_file(path)?);
        }
        Self::from_hosts(hosts)
    }

    /// Validate and handshake one or more process-port host configs.
    pub fn from_configs(
        configs: Vec<seaglass_registry_model::ProcessPortHostConfig>,
    ) -> Result<Self, seaglass_registry_model::ProviderHostError> {
        if configs.is_empty() {
            return Err(seaglass_registry_model::ProviderHostError::Configuration(
                "at least one process-port host config is required".to_string(),
            ));
        }
        if configs.len() > MAX_PROCESS_PORTS {
            return Err(seaglass_registry_model::ProviderHostError::Configuration(
                "process-port host config count exceeds host limit".to_string(),
            ));
        }
        let mut hosts = Vec::with_capacity(configs.len());
        for config in configs {
            hosts.push(super::single::ProcessPortHost::from_config(config)?);
        }
        Self::from_hosts(hosts)
    }

    /// Compose already-handshaked process-port hosts, rejecting duplicate provider names fail-closed.
    pub fn from_hosts(
        hosts: Vec<super::single::ProcessPortHost>,
    ) -> Result<Self, seaglass_registry_model::ProviderHostError> {
        debug_assert!(MAX_PROCESS_PORTS > 0);
        if hosts.is_empty() {
            return Err(seaglass_registry_model::ProviderHostError::Configuration(
                "at least one process-port host is required".to_string(),
            ));
        }
        if hosts.len() > MAX_PROCESS_PORTS {
            return Err(seaglass_registry_model::ProviderHostError::Configuration(
                "process-port host count exceeds host limit".to_string(),
            ));
        }
        let mut ports = std::collections::BTreeMap::new();
        for host in hosts {
            if ports.len() >= MAX_PROCESS_PORTS {
                return Err(seaglass_registry_model::ProviderHostError::Configuration(
                    "process-port host count exceeds host limit".to_string(),
                ));
            }
            let provider = host.manifest().provider.name.clone();
            if ports.contains_key(&provider) {
                return Err(seaglass_registry_model::ProviderHostError::Configuration(
                    format!("duplicate process-port provider name: {provider}"),
                ));
            }
            ports.insert(provider, host);
        }
        let envelope_policy = compose_envelope_policy(ports.values()).ok_or_else(|| {
            seaglass_registry_model::ProviderHostError::Configuration(
                "at least one process-port host is required".to_string(),
            )
        })?;
        debug_assert!(!ports.is_empty());
        Ok(Self {
            ports,
            envelope_policy,
        })
    }

    /// Return the validated manifests of all registered process ports in deterministic provider order.
    pub fn manifests(&self) -> Vec<&seaglass_registry_model::PluginManifest> {
        self.ports
            .values()
            .map(super::single::ProcessPortHost::manifest)
            .collect()
    }

    pub(crate) fn port_for(&self, provider: &str) -> Option<&super::single::ProcessPortHost> {
        self.ports.get(provider)
    }
}

fn compose_envelope_policy<'a>(
    ports: impl Iterator<Item = &'a super::single::ProcessPortHost>,
) -> Option<seaglass_registry_model::ProviderEndpointPolicy> {
    debug_assert!(MAX_ALLOWED_CAPABILITIES > 0);
    let mut allowed_capabilities = Vec::with_capacity(MAX_ALLOWED_CAPABILITIES);
    let mut limits: Option<seaglass_registry_model::AbiLimits> = None;
    for port in ports {
        let policy = port.endpoint_policy();
        for cap in policy.allowed_capabilities {
            if !allowed_capabilities.contains(&cap)
                && allowed_capabilities.len() < MAX_ALLOWED_CAPABILITIES
            {
                allowed_capabilities.push(cap);
            }
        }
        limits = Some(match limits {
            None => policy.limits,
            Some(acc) => max_abi_limits(acc, policy.limits),
        });
    }
    allowed_capabilities.sort();
    allowed_capabilities.dedup();
    debug_assert!(allowed_capabilities.len() <= MAX_ALLOWED_CAPABILITIES);
    limits.map(|merged| {
        seaglass_registry_model::ProviderEndpointPolicy::new(merged, allowed_capabilities)
    })
}

fn max_abi_limits(
    left: seaglass_registry_model::AbiLimits,
    right: seaglass_registry_model::AbiLimits,
) -> seaglass_registry_model::AbiLimits {
    seaglass_registry_model::AbiLimits {
        max_name_bytes: left.max_name_bytes.max(right.max_name_bytes),
        max_parameters: left.max_parameters.max(right.max_parameters),
        max_plan_depth: left.max_plan_depth.max(right.max_plan_depth),
        max_plan_steps: left.max_plan_steps.max(right.max_plan_steps),
        max_payload_bytes: left.max_payload_bytes.max(right.max_payload_bytes),
        max_rows: left.max_rows.max(right.max_rows),
        max_endpoint_bytes: left.max_endpoint_bytes.max(right.max_endpoint_bytes),
    }
}
