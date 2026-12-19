//! Daemon HTTP client DTOs, fetch bridge, and viewmodel mapping for Studio Process-Ports.

pub mod client;
pub mod dto;
pub mod mapping;

#[cfg(test)]
mod tests;

pub use client::{
    attach_process_ports, build_endpoint_url, decode_catalog_response, decode_detach_response,
    decode_discover_response, decode_preview_response, decode_reload_response,
    detach_process_ports, discover_process_ports, evaluate_live_preview, fetch_process_ports,
    reload_process_ports, DaemonProcessPortClientError, DEFAULT_DAEMON_BASE_URL,
};
pub use dto::{
    DaemonAttachRequestDto, DaemonDetachResponseDto, DaemonDiscoverProcessPortsResponseDto,
    DaemonDiscoveredAttestationStatusDto, DaemonDiscoveredProcessPortEntryDto,
    DaemonLivePreviewColumnDto, DaemonLivePreviewDiagnosticDto, DaemonLivePreviewRequestDto,
    DaemonLivePreviewResponseDto, DaemonProvenanceEdgeDto, DaemonProviderCatalogDto,
    DaemonProviderColumnDto, DaemonProviderEndpointDto, DaemonProviderManifestDto,
    DaemonReloadProcessPortsResponseDto,
};
pub use mapping::{
    map_daemon_catalog_to_studio, map_daemon_discover_to_attestation_summary,
    map_daemon_preview_telemetry, map_daemon_preview_to_studio, map_daemon_reload_to_studio,
    map_viewmodel_catalog_to_studio, map_viewmodel_preview_to_studio,
};
