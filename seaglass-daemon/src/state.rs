//! Shared daemon state accessible to all axum handlers.

use std::sync::atomic::{AtomicU64, Ordering};

use seaglass_types::pipeline::Pipeline;
use tokio::sync::RwLock;
use web_time::Instant;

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
    /// Daemon start time for uptime reporting.
    pub started_at: Instant,
    /// Total requests processed (relaxed ordering — informational only).
    pub requests_processed: AtomicU64,
    /// This daemon's iroh node ID as a string.
    pub node_id: String,
}

impl AppState {
    /// Create initial state with no pipeline loaded.
    pub fn new_at(node_id: String, started_at: Instant) -> Self {
        Self {
            pipeline: RwLock::new(None),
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
