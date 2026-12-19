//! Host-authorized process-port auto-discovery and zero-downtime atomic hot-reload services.

const fn default_none<T>() -> Option<T> {
    None
}

const fn default_empty_vec<T>() -> Vec<T> {
    Vec::new()
}

/// Live binary attestation status for a discovered host-authorized process-port descriptor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiscoveredAttestationStatus {
    PinnedMatch,
    PinnedDrift,
    Unpinned,
    MissingBinary,
}

impl From<seaglass_runtime::process_ports::ProcessPortAttestationStatus>
    for DiscoveredAttestationStatus
{
    fn from(status: seaglass_runtime::process_ports::ProcessPortAttestationStatus) -> Self {
        match status {
            seaglass_runtime::process_ports::ProcessPortAttestationStatus::PinnedMatch => {
                Self::PinnedMatch
            }
            seaglass_runtime::process_ports::ProcessPortAttestationStatus::PinnedDrift => {
                Self::PinnedDrift
            }
            seaglass_runtime::process_ports::ProcessPortAttestationStatus::Unpinned => {
                Self::Unpinned
            }
            seaglass_runtime::process_ports::ProcessPortAttestationStatus::MissingBinary => {
                Self::MissingBinary
            }
        }
    }
}

/// Discovered host-authorized process-port descriptor returned by `GET /process-ports/discover`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DiscoveredProcessPortEntry {
    pub config_path: String,
    #[serde(default = "default_empty_vec")]
    pub provider_names: Vec<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub executable_blake3_pinned: Option<String>,
    #[serde(default = "default_none", skip_serializing_if = "Option::is_none")]
    pub executable_blake3_live: Option<String>,
    pub attestation_status: DiscoveredAttestationStatus,
}

/// Response returned by `GET /process-ports/discover`, Agent RPC `process_ports_discover`,
/// and MCP tool `seaglass_process_ports_discover`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DiscoverProcessPortsResponse {
    pub discovered_count: u32,
    pub pinned_match_count: u32,
    pub pinned_drift_count: u32,
    pub unpinned_count: u32,
    pub missing_binary_count: u32,
    #[serde(default = "default_empty_vec")]
    pub entries: Vec<DiscoveredProcessPortEntry>,
}

/// Response returned by `POST /process-ports/reload`, Agent RPC `process_ports_reload`,
/// and MCP tool `seaglass_process_ports_reload`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ReloadProcessPortsResponse {
    pub reloaded_count: u32,
    #[serde(default = "default_empty_vec")]
    pub providers: Vec<super::first::ProviderManifestEntry>,
    pub pinned_count: u32,
    pub drifted_count: u32,
}

/// Discover `*.process-port.json` and `*.process-port.ncl` descriptors inside the daemon's
/// host-authorized roots and return their live BLAKE3 attestation statuses.
pub async fn discover_session_service(
    state: &std::sync::Arc<crate::state::AppState>,
) -> Result<DiscoverProcessPortsResponse, seaglass_agent_session::model_owner::AgentError> {
    let authorized_roots = state.process_port_authority.authorized_roots().to_vec();
    if authorized_roots.is_empty() {
        return Ok(DiscoverProcessPortsResponse {
            discovered_count: 0,
            pinned_match_count: 0,
            pinned_drift_count: 0,
            unpinned_count: 0,
            missing_binary_count: 0,
            entries: Vec::new(),
        });
    }
    let discovered = tokio::task::spawn_blocking(move || {
        seaglass_runtime::process_ports::discover_authorized_process_ports(&authorized_roots)
    })
    .await
    .map_err(|error| seaglass_agent_session::model_owner::AgentError {
        kind: seaglass_agent_session::model_owner::AgentErrorKind::Execution,
        message: format!("process-port discovery task failed: {error}"),
        path: None,
        entity: None,
        retryable: false,
    })?
    .map_err(super::fourth::provider_host_error_to_agent)?;

    Ok(project_discovery_response(discovered))
}

/// Atomically hot-reload the currently attached host-authorized process-port configs into a
/// fresh `AttachedProcessSession`, re-verifying `executable_blake3` pins.
///
/// On attestation drift, missing binary, or handshake failure, fails closed while keeping the
/// prior live session intact.
pub async fn reload_session_service(
    state: &std::sync::Arc<crate::state::AppState>,
) -> Result<ReloadProcessPortsResponse, seaglass_agent_session::model_owner::AgentError> {
    if !state
        .process_port_authority
        .is_dynamic_management_authorized()
    {
        return Err(
            seaglass_agent_session::model_owner::AgentError::permission_denied(
                "host has not authorized dynamic process-port reload",
            ),
        );
    }
    let config_paths = {
        let guard = state.process_ports.read().await;
        guard
            .as_ref()
            .map(|attached| attached.config_paths().to_vec())
            .unwrap_or_default()
    };
    if config_paths.is_empty() {
        return Err(seaglass_agent_session::model_owner::AgentError::validation(
            "no host-authorized process-port config paths are currently attached",
            Some("config_paths"),
        ));
    }

    let authority = state.process_port_authority.clone();
    let (fresh_session, pinned_count, drifted_count) =
        tokio::task::spawn_blocking(move || reload_attached_paths(&authority, &config_paths))
            .await
            .map_err(|error| seaglass_agent_session::model_owner::AgentError {
                kind: seaglass_agent_session::model_owner::AgentErrorKind::Execution,
                message: format!("process-port reload task failed: {error}"),
                path: None,
                entity: None,
                retryable: false,
            })?
            .map_err(super::fourth::provider_host_error_to_agent)?;

    let catalog = fresh_session.catalog();
    let reloaded_count = catalog.provider_count;
    debug_assert!(catalog.attached);
    debug_assert_eq!(drifted_count, 0);
    *state.process_ports.write().await = Some(fresh_session);
    Ok(ReloadProcessPortsResponse {
        reloaded_count,
        providers: catalog.providers,
        pinned_count,
        drifted_count,
    })
}

fn reload_attached_paths(
    authority: &super::ProcessPortHostAuthority,
    config_paths: &[std::path::PathBuf],
) -> Result<
    (super::AttachedProcessSession, u32, u32),
    seaglass_runtime::process_ports::ProviderHostError,
> {
    let mut pinned_count = 0_u32;
    let mut drifted_count = 0_u32;
    for path in config_paths {
        let entry =
            seaglass_runtime::process_ports::inspect_process_port_config_file(path.as_path())?;
        match entry.attestation_status {
            seaglass_runtime::process_ports::ProcessPortAttestationStatus::PinnedMatch => {
                pinned_count = pinned_count.saturating_add(1);
            }
            seaglass_runtime::process_ports::ProcessPortAttestationStatus::PinnedDrift => {
                drifted_count = drifted_count.saturating_add(1);
            }
            seaglass_runtime::process_ports::ProcessPortAttestationStatus::MissingBinary => {
                return Err(
                    seaglass_runtime::process_ports::ProviderHostError::Configuration(
                        "process-port executable is missing during reload".to_string(),
                    ),
                );
            }
            seaglass_runtime::process_ports::ProcessPortAttestationStatus::Unpinned => {}
        }
    }
    if drifted_count > 0 {
        return Err(
            seaglass_runtime::process_ports::ProviderHostError::BoundaryViolation(format!(
                "process-port executable BLAKE3 attestation drift detected ({drifted_count} drifted)"
            )),
        );
    }
    let fresh_session = authority.attach_from_paths(config_paths)?;
    Ok((fresh_session, pinned_count, drifted_count))
}

fn project_discovery_response(
    discovered: Vec<seaglass_runtime::process_ports::ProcessPortDiscoveryEntry>,
) -> DiscoverProcessPortsResponse {
    let mut pinned_match_count = 0_u32;
    let mut pinned_drift_count = 0_u32;
    let mut unpinned_count = 0_u32;
    let mut missing_binary_count = 0_u32;
    let mut entries = Vec::with_capacity(discovered.len());

    for item in discovered {
        let status = DiscoveredAttestationStatus::from(item.attestation_status);
        match status {
            DiscoveredAttestationStatus::PinnedMatch => {
                pinned_match_count = pinned_match_count.saturating_add(1);
            }
            DiscoveredAttestationStatus::PinnedDrift => {
                pinned_drift_count = pinned_drift_count.saturating_add(1);
            }
            DiscoveredAttestationStatus::Unpinned => {
                unpinned_count = unpinned_count.saturating_add(1);
            }
            DiscoveredAttestationStatus::MissingBinary => {
                missing_binary_count = missing_binary_count.saturating_add(1);
            }
        }
        entries.push(DiscoveredProcessPortEntry {
            config_path: item.config_path.to_string_lossy().to_string(),
            provider_names: item.provider_names,
            executable_blake3_pinned: item.executable_blake3_pinned,
            executable_blake3_live: item.executable_blake3_live,
            attestation_status: status,
        });
    }

    DiscoverProcessPortsResponse {
        discovered_count: super::first::count_u32(entries.len()),
        pinned_match_count,
        pinned_drift_count,
        unpinned_count,
        missing_binary_count,
        entries,
    }
}
