#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

//! Minimal external plugin host shell.
//!
//! This crate owns call sequencing around lockfile admission, runtime budgets,
//! and runtime construction. It intentionally has no default Extism dependency;
//! concrete adapters live behind explicit feature/crate boundaries.

pub use seaglass_registry_model::{
    admit_locked_plugin, runtime_budget_policy_identity, validate_runtime_budgets, AbiError,
    PluginInstallAdmission, PluginManifest, PluginRuntimeBudgets,
};

#[cfg(not(target_arch = "wasm32"))]
mod bridge;

#[cfg(not(target_arch = "wasm32"))]
pub mod multi_process_port {
    pub use crate::bridge::composite::MultiProcessPortHost;
}

#[cfg(not(target_arch = "wasm32"))]
pub mod process_port {
    pub use crate::bridge::composite::MultiProcessPortHost;
    pub use crate::bridge::readpool::{ProcessPortReadPool, MAX_READ_POOL_SIZE};
    pub use crate::bridge::recovery::{ProcessPortResilienceMetrics, ProcessPortResiliencePolicy};
    pub use crate::bridge::single::ProcessPortHost;
}

#[cfg(not(target_arch = "wasm32"))]
pub mod process_port_sandbox {
    pub use crate::bridge::confinement::build_macos_seatbelt_profile;
    #[cfg(all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ))]
    pub use crate::bridge::kernel::linux_landlock_abi_version;
}

#[cfg(not(target_arch = "wasm32"))]
pub mod process_port_session {
    pub use crate::bridge::channel::PersistentProcessPort;
    pub use crate::bridge::readpool::{ProcessPortReadPool, MAX_READ_POOL_SIZE};
    pub use crate::bridge::recovery::{ProcessPortResilienceMetrics, ProcessPortResiliencePolicy};
}

/// Default-deny host function policy for runtime-backed plugins.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HostFunctionPolicy {
    pub filesystem: bool,
    pub network: bool,
    pub credentials: bool,
    pub clock: bool,
    pub cache: bool,
    pub sink_writes: bool,
}

impl HostFunctionPolicy {
    pub const fn none() -> Self {
        Self {
            filesystem: false,
            network: false,
            credentials: false,
            clock: false,
            cache: false,
            sink_writes: false,
        }
    }

    pub const fn has_ambient_host_functions(self) -> bool {
        !matches!(
            (
                self.filesystem,
                self.network,
                self.credentials,
                self.clock,
                self.cache,
                self.sink_writes,
            ),
            (false, false, false, false, false, false)
        )
    }
}

/// Facts required before any runtime is instantiated or called.
#[derive(Debug, Clone, Copy)]
pub struct PluginHostAdmission<'a> {
    pub install: PluginInstallAdmission<'a>,
    pub runtime_budgets: PluginRuntimeBudgets,
    pub host_functions: HostFunctionPolicy,
}

/// Runtime adapter seam implemented by fake tests and concrete feature adapters.
pub trait PluginRuntimeAdapter {
    type Instance;

    fn instantiate(
        &mut self,
        manifest: &PluginManifest,
        budgets: PluginRuntimeBudgets,
        budget_policy_identity: &str,
    ) -> Result<Self::Instance, PluginHostError>;

    fn call_entrypoint(
        &mut self,
        instance: &mut Self::Instance,
        function: &str,
        payload: &[u8],
    ) -> Result<Vec<u8>, PluginHostError>;
}

/// Host-shell failure before or during runtime dispatch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginHostError {
    Admission(String),
    Runtime(String),
}

impl std::fmt::Display for PluginHostError {
    #[cfg_attr(
        dylint,
        allow(
            tigerstyle::missing_const_fn,
            reason = "stable Rust does not support const trait implementation methods"
        )
    )]
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Admission(message) => {
                write!(formatter, "plugin host admission failed: {message}")
            }
            Self::Runtime(message) => write!(formatter, "plugin runtime failed: {message}"),
        }
    }
}

impl std::error::Error for PluginHostError {}

/// Construct a runtime only after lockfile, policy, host-function, and budget checks pass.
pub fn construct_plugin_runtime<Runtime>(
    admission: PluginHostAdmission<'_>,
    runtime: &mut Runtime,
) -> Result<Runtime::Instance, PluginHostError>
where
    Runtime: PluginRuntimeAdapter,
{
    admit_locked_plugin(admission.install).map_err(admission_error)?;
    validate_no_ambient_host_functions(admission.host_functions)?;
    validate_runtime_budgets(admission.runtime_budgets).map_err(admission_error)?;
    let budget_identity =
        runtime_budget_policy_identity(admission.runtime_budgets).map_err(admission_error)?;
    runtime.instantiate(
        admission.install.manifest,
        admission.runtime_budgets,
        &budget_identity,
    )
}

/// Invoke an entry point only after runtime construction has completed successfully.
pub fn invoke_plugin_entrypoint<Runtime>(
    admission: PluginHostAdmission<'_>,
    runtime: &mut Runtime,
    function: &str,
    payload: &[u8],
) -> Result<Vec<u8>, PluginHostError>
where
    Runtime: PluginRuntimeAdapter,
{
    let mut instance = construct_plugin_runtime(admission, runtime)?;
    runtime.call_entrypoint(&mut instance, function, payload)
}

fn validate_no_ambient_host_functions(policy: HostFunctionPolicy) -> Result<(), PluginHostError> {
    if policy.has_ambient_host_functions() {
        return Err(PluginHostError::Admission(
            "ambient host functions are disabled by default".to_string(),
        ));
    }
    Ok(())
}

fn admission_error(error: AbiError) -> PluginHostError {
    PluginHostError::Admission(error.message)
}

#[cfg(test)]
mod tests {
    include!("parts/tests.rs");
}
