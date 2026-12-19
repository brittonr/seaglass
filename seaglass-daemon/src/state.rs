//! Shared daemon state accessible to all axum handlers.

use std::sync::atomic::{AtomicU64, Ordering};

use seaglass_types::pipeline::Pipeline;
use tokio::sync::RwLock;
use web_time::Instant;

use crate::ports::{AttachedProcessSession, ProcessPortHostAuthority};

/// Pipeline loaded into the daemon with its metadata.
pub struct LoadedPipeline {
    /// The evaluated pipeline definition.
    pub pipeline: Pipeline,
    /// Raw Nickel source text (for debugging / re-evaluation).
    pub source: String,
    /// Metadata extracted at load time.
    pub metadata: PipelineMetadata,
}

/// Summary information about a loaded pipeline.
#[derive(Debug, Clone, serde::Serialize)]
pub struct PipelineMetadata {
    pub node_count: u32,
    pub input_columns: Vec<String>,
    pub output_columns: Vec<String>,
}

/// Shared application state for the daemon.
///
/// Held in `Arc<AppState>` and injected into axum handlers via `State`.
pub struct AppState {
    /// Currently loaded pipeline, if any.
    pub pipeline: RwLock<Option<LoadedPipeline>>,
    /// Host-authorized persistent process-port session, if attached.
    pub process_ports: RwLock<Option<AttachedProcessSession>>,
    /// Collaboration hub for share tickets, P2P sync, and ephemeral presence.
    pub collab: RwLock<crate::collab::MultiplayerHub>,
    /// Explicit host authorization policy for dynamic process-port attach/detach.
    pub process_port_authority: ProcessPortHostAuthority,
    /// Daemon start time for uptime reporting.
    pub started_at: Instant,
    /// Total requests processed (relaxed ordering — informational only).
    pub requests_processed: AtomicU64,
    /// This daemon's iroh node ID as a string.
    pub node_id: String,
}

impl AppState {
    /// Create initial state with no pipeline loaded and deny-all dynamic process-port authority.
    pub fn new_at(node_id: String, started_at: Instant) -> Self {
        Self::new_with_authority(node_id, started_at, ProcessPortHostAuthority::deny_all())
    }

    /// Create initial state with an explicit host authorization policy for process ports.
    pub fn new_with_authority(
        node_id: String,
        started_at: Instant,
        process_port_authority: ProcessPortHostAuthority,
    ) -> Self {
        let collab_hub = crate::collab::MultiplayerHub::for_node(&node_id);
        Self {
            pipeline: RwLock::new(None),
            process_ports: RwLock::new(None),
            collab: RwLock::new(collab_hub),
            process_port_authority,
            started_at,
            requests_processed: AtomicU64::new(0),
            node_id,
        }
    }

    /// Increment the processed request counter.
    pub fn increment_requests(&self) {
        self.requests_processed.fetch_add(1, Ordering::Relaxed);
    }

    /// Get the current request count.
    pub fn request_count(&self) -> u64 {
        self.requests_processed.load(Ordering::Relaxed)
    }

    /// Get uptime in seconds.
    pub fn uptime_secs(&self) -> u64 {
        self.started_at.elapsed().as_secs()
    }
}
