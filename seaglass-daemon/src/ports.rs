//! Host-authorized process-port lifecycle, catalog projection, live preview, and RPC support.
//!
//! Process-port host configurations are strictly host-authorized (startup flags or explicit
//! host-authorized root directories/files) and are never loaded or deserialized from pipeline
//! `.ncl` definitions.

pub mod discover;
pub mod fifth;
pub mod first;
pub mod fourth;
pub mod second;
pub mod third;

#[cfg(test)]
mod seventh;
#[cfg(test)]
mod sixth;

pub use discover::{
    discover_session_service, reload_session_service, DiscoverProcessPortsResponse,
    DiscoveredAttestationStatus, DiscoveredProcessPortEntry, ReloadProcessPortsResponse,
};
pub use fifth::{
    handle_process_port_rpc, try_decode_process_port_rpc_request, AttachSessionRequest,
    DaemonSessionRpcCall, DaemonSessionRpcOutcome, DaemonSessionRpcReply, DaemonSessionRpcRequest,
    DaemonSessionRpcSuccess, TOOL_EVALUATE_LIVE_PREVIEW, TOOL_PROCESS_PORTS_ATTACH,
    TOOL_PROCESS_PORTS_DETACH, TOOL_PROCESS_PORTS_DISCOVER, TOOL_PROCESS_PORTS_LIST,
    TOOL_PROCESS_PORTS_RELOAD,
};
pub use first::{
    format_abi_data_type, project_manifest_entry, project_session_catalog,
    project_session_catalog_with_attestation, DetachSessionResponse, ProviderCatalogResponse,
    ProviderEndpointEntry, ProviderManifestEntry, ProviderSchemaColumn,
};
pub use fourth::{
    attach_session_service, detach_session_service, evaluate_live_preview_service,
    list_session_service,
};
pub use second::{
    extract_failure_diagnostics, extract_receipt_diagnostics, extract_receipt_provenance,
    LivePreviewDiagnostic, LivePreviewProvenanceEdge,
};
pub use third::{
    evaluate_live_preview_sync, parse_preview_input, project_live_preview_response,
    LivePreviewColumn, LivePreviewError, LivePreviewEvalInput, LivePreviewRequest,
    LivePreviewResponse, DEFAULT_LIVE_PREVIEW_MAX_ROWS, HARD_LIVE_PREVIEW_MAX_ROWS,
};

/// Explicit host authorization policy governing dynamic process-port attachment and detachment.
///
/// Defaults to empty (deny-all): remote/API attach and detach requests fail closed unless the
/// daemon host explicitly grants root directories or exact config file paths.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProcessPortHostAuthority {
    authorized_roots: Vec<std::path::PathBuf>,
    authorized_files: Vec<std::path::PathBuf>,
}

impl ProcessPortHostAuthority {
    /// Create a deny-all authority policy that forbids dynamic API attachment/detachment.
    pub fn deny_all() -> Self {
        Self::default()
    }

    /// Create an explicit host authority from operator-configured directories and/or config files.
    pub fn new(
        authorized_roots: Vec<std::path::PathBuf>,
        authorized_files: Vec<std::path::PathBuf>,
    ) -> Self {
        Self {
            authorized_roots,
            authorized_files,
        }
    }

    /// Return whether dynamic API management (attach/detach) is explicitly authorized by the host.
    pub fn is_dynamic_management_authorized(&self) -> bool {
        !self.authorized_roots.is_empty() || !self.authorized_files.is_empty()
    }

    /// Borrow host-authorized root directories.
    pub fn authorized_roots(&self) -> &[std::path::PathBuf] {
        self.authorized_roots.as_slice()
    }

    /// Borrow host-authorized exact config file paths.
    pub fn authorized_files(&self) -> &[std::path::PathBuf] {
        self.authorized_files.as_slice()
    }

    /// Canonicalize and validate requested config paths against this host authority, then
    /// handshake them into a live persistent `ProcessPortSession`.
    pub fn attach_from_paths(
        &self,
        requested_paths: &[std::path::PathBuf],
    ) -> Result<AttachedProcessSession, seaglass_runtime::process_ports::ProviderHostError> {
        let canonical = seaglass_runtime::process_ports::canonicalize_authorized_config_paths(
            requested_paths,
            self.authorized_roots.as_slice(),
            self.authorized_files.as_slice(),
        )?;
        AttachedProcessSession::from_startup_files(&canonical)
    }
}

/// Live process-port session attached to daemon state.
#[derive(Debug, Clone)]
pub struct AttachedProcessSession {
    session: seaglass_runtime::process_ports::ProcessPortSession,
    pinned_digests: std::collections::BTreeMap<String, String>,
    config_paths: Vec<std::path::PathBuf>,
}

impl AttachedProcessSession {
    /// Wrap a handshaked `ProcessPortSession` without per-provider digest pins.
    pub fn new(session: seaglass_runtime::process_ports::ProcessPortSession) -> Self {
        Self {
            session,
            pinned_digests: std::collections::BTreeMap::new(),
            config_paths: Vec::new(),
        }
    }

    /// Wrap a handshaked `ProcessPortSession` with resolved `executable_blake3` pins.
    pub fn with_pinned_digests(
        session: seaglass_runtime::process_ports::ProcessPortSession,
        pinned_digests: std::collections::BTreeMap<String, String>,
    ) -> Self {
        Self {
            session,
            pinned_digests,
            config_paths: Vec::new(),
        }
    }

    /// Handshake operator-supplied startup config files directly under host authority.
    pub fn from_startup_files(
        paths: &[std::path::PathBuf],
    ) -> Result<Self, seaglass_runtime::process_ports::ProviderHostError> {
        let session = seaglass_runtime::process_ports::attach_process_ports_from_files(paths)?;
        let pinned_digests = resolve_pinned_digests_from_files(paths, &session)?;
        Ok(Self {
            session,
            pinned_digests,
            config_paths: paths.to_vec(),
        })
    }

    /// Borrow the host-authorized config paths backing this attached session.
    pub fn config_paths(&self) -> &[std::path::PathBuf] {
        self.config_paths.as_slice()
    }

    /// Borrow the underlying persistent process-port session.
    pub fn session(&self) -> &seaglass_runtime::process_ports::ProcessPortSession {
        &self.session
    }

    /// Borrow resolved per-provider `executable_blake3` digest pins.
    pub fn pinned_digests(&self) -> &std::collections::BTreeMap<String, String> {
        &self.pinned_digests
    }

    /// Return the provider host capability for `ExecutionOptions::provider_host`.
    pub fn capability(&self) -> seaglass_runtime::process_ports::ProviderHostCapability {
        self.session.capability()
    }

    /// Return deterministic attached provider names.
    pub fn provider_names(&self) -> Vec<String> {
        self.session.provider_names()
    }

    /// Build a redacted, path-free provider catalog for Studio autocomplete and validation.
    pub fn catalog(&self) -> first::ProviderCatalogResponse {
        first::project_session_catalog_with_attestation(Some(&self.session), &self.pinned_digests)
    }
}

fn resolve_pinned_digests_from_files(
    paths: &[std::path::PathBuf],
    session: &seaglass_runtime::process_ports::ProcessPortSession,
) -> Result<
    std::collections::BTreeMap<String, String>,
    seaglass_runtime::process_ports::ProviderHostError,
> {
    let mut digests = Vec::with_capacity(paths.len());
    for path in paths {
        let config =
            seaglass_runtime::process_ports::decode_process_port_config_file(path.as_path())?;
        digests.push((path.clone(), config.executable_blake3));
    }
    let mut mapped = std::collections::BTreeMap::new();
    if digests.len() == 1 {
        if let (Some(digest), Some(manifest)) = (digests[0].1.clone(), session.manifests().first())
        {
            mapped.insert(manifest.provider.name.clone(), digest);
        }
        return Ok(mapped);
    }
    for (path, maybe_digest) in digests {
        let Some(digest) = maybe_digest else {
            continue;
        };
        let probe = seaglass_runtime::process_ports::attach_process_ports_from_files(&[path])?;
        if let Some(manifest) = probe.manifests().first() {
            mapped.insert(manifest.provider.name.clone(), digest);
        }
    }
    Ok(mapped)
}
