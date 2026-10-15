use crate::limits::{
    MAX_BATCH_VALUES_PER_PLUGIN_CALL, MAX_COMMAND_CHAIN_LENGTH, MAX_COMMAND_NESTING_DEPTH,
};

/// Host-owned command/value bounds for plugin outputs accepted by the host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginCommandLimits {
    pub max_chain_length: u32,
    pub max_nesting_depth: u32,
    pub max_batch_values: u32,
}

impl PluginCommandLimits {
    pub fn shared() -> Self {
        Self {
            max_chain_length: MAX_COMMAND_CHAIN_LENGTH,
            max_nesting_depth: MAX_COMMAND_NESTING_DEPTH,
            max_batch_values: MAX_BATCH_VALUES_PER_PLUGIN_CALL,
        }
    }
}

/// Explicit shell/runtime budgets supplied by host policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PluginRuntimeBudgets {
    pub timeout_ms: Option<u32>,
    pub fuel_units: Option<u64>,
    pub memory_bytes: Option<u64>,
    pub output_bytes: Option<u64>,
}

impl PluginRuntimeBudgets {
    pub fn unconfigured() -> Self {
        Self {
            timeout_ms: None,
            fuel_units: None,
            memory_bytes: None,
            output_bytes: None,
        }
    }
}

/// Deny-by-default host policy for plugin/provider admission.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct HostPluginPolicy {
    pub allowed_capabilities: Vec<ProviderCapability>,
    pub abi_limits: AbiLimits,
    pub command_limits: PluginCommandLimits,
    pub runtime_budgets: PluginRuntimeBudgets,
}

impl HostPluginPolicy {
    pub fn declarative_only(abi_limits: AbiLimits) -> Self {
        Self {
            allowed_capabilities: vec![ProviderCapability::PureTransformPlan],
            abi_limits,
            command_limits: PluginCommandLimits::shared(),
            runtime_budgets: PluginRuntimeBudgets::unconfigured(),
        }
    }

    pub fn with_runtime_budgets(mut self, budgets: PluginRuntimeBudgets) -> Result<Self, AbiError> {
        validate_runtime_budgets(budgets)?;
        self.runtime_budgets = budgets;
        Ok(self)
    }
}

/// Explicit facts that must agree before a provider/plugin call may happen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostCapabilityAdmission<'a> {
    pub manifest_capabilities: &'a [ProviderCapability],
    pub surface_capabilities: &'a [ProviderCapability],
    pub request_capabilities: &'a [ProviderCapability],
    pub host_policy: &'a HostPluginPolicy,
}

/// Intersect manifest, operation/endpoint, request, and host capabilities.
pub fn admit_host_capabilities(admission: HostCapabilityAdmission<'_>) -> Result<(), AbiError> {
    for capability in unique_capabilities(admission.surface_capabilities) {
        require_capability(
            capability,
            admission.manifest_capabilities,
            "provider manifest",
        )?;
        require_capability(capability, admission.request_capabilities, "request policy")?;
        require_capability(
            capability,
            &admission.host_policy.allowed_capabilities,
            "host policy",
        )?;
    }

    for capability in unique_capabilities(admission.request_capabilities) {
        require_capability(
            capability,
            admission.manifest_capabilities,
            "provider manifest",
        )?;
        require_capability(
            capability,
            &admission.host_policy.allowed_capabilities,
            "host policy",
        )?;
    }

    Ok(())
}

/// Validate a plugin manifest with host policy limits.
pub fn validate_host_manifest_bounds(
    manifest: &PluginManifest,
    policy: &HostPluginPolicy,
) -> Result<(), AbiError> {
    validate_plugin_manifest(manifest, policy.abi_limits)
}

/// Validate plugin parameter schema with host policy limits.
pub fn validate_host_parameter_bounds(
    schema: &ParameterSchema,
    policy: &HostPluginPolicy,
) -> Result<(), AbiError> {
    validate_parameter_schema(schema, policy.abi_limits)
}

/// Validate a plugin transform plan with host policy limits.
pub fn validate_host_plan_bounds(
    plan: &TransformPlan,
    policy: &HostPluginPolicy,
) -> Result<(), AbiError> {
    validate_transform_plan(plan, policy.abi_limits)
}

/// Validate a data-plane payload with host policy limits.
pub fn validate_host_payload_bounds(
    payload: &DataPlanePayload,
    policy: &HostPluginPolicy,
) -> Result<(), AbiError> {
    validate_data_plane_payload(payload, policy.abi_limits)
}

/// Validate decoded plugin command/value output against host-owned recursive limits.
pub fn validate_plugin_value_bounds(
    value: &AbiValue,
    limits: PluginCommandLimits,
) -> Result<(), AbiError> {
    let mut stack = vec![(value, 1u32)];
    while let Some((current, depth)) = stack.pop() {
        if depth > limits.max_nesting_depth {
            return Err(policy_error(
                AbiErrorCode::LimitExceeded,
                "plugin value nesting depth exceeds host policy",
            ));
        }
        match current {
            AbiValue::Array(values) => {
                validate_array_limit(values.len(), limits.max_batch_values, "batch values")?;
                push_children(values.iter(), depth, &mut stack);
            }
            AbiValue::Object(fields) => {
                if let Some(AbiValue::Array(chain)) = fields.get("chain") {
                    validate_array_limit(chain.len(), limits.max_chain_length, "command chain")?;
                }
                push_children(fields.values(), depth, &mut stack);
            }
            AbiValue::Null
            | AbiValue::Bool(_)
            | AbiValue::I64(_)
            | AbiValue::F64(_)
            | AbiValue::String(_) => {}
        }
    }
    Ok(())
}

pub fn validate_runtime_budgets(budgets: PluginRuntimeBudgets) -> Result<(), AbiError> {
    require_budget_present(budgets.timeout_ms.map(u64::from), "timeout")?;
    require_budget_present(budgets.fuel_units, "fuel")?;
    require_budget_present(budgets.memory_bytes, "memory")?;
    require_budget_present(budgets.output_bytes, "output")
}

pub fn runtime_budget_policy_identity(budgets: PluginRuntimeBudgets) -> Result<String, AbiError> {
    validate_runtime_budgets(budgets)?;
    let timeout_ms = required_budget(budgets.timeout_ms.map(u64::from), "timeout")?;
    let fuel_units = required_budget(budgets.fuel_units, "fuel")?;
    let memory_bytes = required_budget(budgets.memory_bytes, "memory")?;
    let output_bytes = required_budget(budgets.output_bytes, "output")?;
    let material = format!(
        "timeout_ms={timeout_ms};fuel_units={fuel_units};memory_bytes={memory_bytes};output_bytes={output_bytes}"
    );
    let hash = blake3::hash(material.as_bytes()).to_hex().to_string();
    Ok(format!("plugin-runtime-budget-policy:blake3:{hash}"))
}

fn unique_capabilities(capabilities: &[ProviderCapability]) -> Vec<ProviderCapability> {
    let mut seen = std::collections::BTreeSet::new();
    let mut unique = Vec::with_capacity(capabilities.len());
    for capability in capabilities {
        if seen.insert(*capability) {
            unique.push(*capability);
        }
    }
    unique
}

fn require_capability(
    capability: ProviderCapability,
    allowed: &[ProviderCapability],
    policy_class: &str,
) -> Result<(), AbiError> {
    if allowed.contains(&capability) {
        Ok(())
    } else {
        Err(policy_error(
            AbiErrorCode::CapabilityDenied,
            &format!("capability {capability:?} denied by {policy_class}"),
        ))
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "checked platform-width conversion and owned policy diagnostics use non-const APIs"
    )
)]
fn validate_array_limit(count: usize, max: u32, label: &str) -> Result<(), AbiError> {
    match u32::try_from(count) {
        Ok(count) if count <= max => Ok(()),
        Ok(_) | Err(_) => Err(policy_error(
            AbiErrorCode::LimitExceeded,
            &format!("plugin {label} exceeds host policy"),
        )),
    }
}

fn push_children<'a>(
    children: impl Iterator<Item = &'a AbiValue>,
    parent_depth: u32,
    stack: &mut Vec<(&'a AbiValue, u32)>,
) {
    let child_depth = parent_depth.saturating_add(1);
    for child in children {
        stack.push((child, child_depth));
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "missing runtime budget diagnostics allocate field-specific owned text"
    )
)]
fn require_budget_present(value: Option<u64>, label: &str) -> Result<(), AbiError> {
    match value {
        Some(0) => Err(policy_error(
            AbiErrorCode::LimitExceeded,
            &format!("plugin runtime {label} budget must be non-zero"),
        )),
        Some(_) => Ok(()),
        None => Err(policy_error(
            AbiErrorCode::LimitExceeded,
            &format!("plugin runtime {label} budget must be explicit"),
        )),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "missing runtime budget diagnostics allocate field-specific owned text"
    )
)]
fn required_budget(value: Option<u64>, label: &str) -> Result<u64, AbiError> {
    match value {
        Some(value) => Ok(value),
        None => Err(policy_error(
            AbiErrorCode::LimitExceeded,
            &format!("plugin runtime {label} budget must be explicit"),
        )),
    }
}

fn policy_error(code: AbiErrorCode, message: &str) -> AbiError {
    AbiError {
        code,
        message: message.to_string(),
        provider: None,
        operation: None,
    }
}
