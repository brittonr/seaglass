//! Streaming configuration plus source and sink helpers used by the unified executor.
//!
//! r[impl pipeline-execution.streaming-io-port-boundary.inventory]
//! r[impl polars-compat.engine-policy.own-streaming]

pub mod data_source;
pub mod io;
pub mod sink_plan;
pub mod transformations;
pub mod writer;

/// Configuration for streaming operations
#[derive(Debug, Clone)]
pub struct StreamingConfig {
    /// Enable streaming mode
    pub enabled: bool,
    /// Number of rows to process per chunk
    pub chunk_size: u32,
    /// Automatically enable streaming for files larger than this (in MB)
    pub auto_streaming_threshold_mb: u64,
    /// Show progress during streaming operations
    pub show_progress: bool,
    /// Maximum memory per chunk (in MB)
    pub max_chunk_memory_mb: u64,
}

impl Default for StreamingConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            chunk_size: 10_000,
            auto_streaming_threshold_mb: 100, // 100MB
            show_progress: true,
            max_chunk_memory_mb: 50, // 50MB per chunk
        }
    }
}

/// Progress callback for streaming operations
pub trait StreamingProgress: Send + Sync {
    fn on_chunk_processed(&self, chunk_number: usize, total_rows: usize);
    fn on_streaming_start(&self, estimated_chunks: Option<usize>);
    fn on_streaming_complete(&self, total_rows: usize, duration_ms: u64);
    fn on_streaming_error(&self, error: &str);
}

/// Imperative shell: default progress reporter that logs to console via tracing.
pub struct ConsoleProgressReporter;

impl StreamingProgress for ConsoleProgressReporter {
    fn on_chunk_processed(&self, chunk_number: usize, total_rows: usize) {
        tracing::info!(
            "Processed chunk {}, total rows: {}",
            chunk_number,
            total_rows
        );
    }

    fn on_streaming_start(&self, estimated_chunks: Option<usize>) {
        match estimated_chunks {
            Some(chunks) => tracing::info!(
                "Starting streaming processing, estimated chunks: {}",
                chunks
            ),
            None => tracing::info!("Starting streaming processing"),
        }
    }

    fn on_streaming_complete(&self, total_rows: usize, duration_ms: u64) {
        tracing::info!(
            "Streaming complete: {} rows in {}ms",
            total_rows,
            duration_ms
        );
    }

    fn on_streaming_error(&self, error: &str) {
        tracing::error!("Streaming error: {}", error);
    }
}

/// Check if a file should be processed in streaming mode based on its size.
/// Pure function: accepts file size instead of reading filesystem.
pub fn should_use_streaming(file_size_bytes: u64, config: &StreamingConfig) -> bool {
    if config.enabled {
        return true;
    }

    let threshold_bytes = config
        .auto_streaming_threshold_mb
        .saturating_mul(1024 * 1024);
    file_size_bytes >= threshold_bytes
}
