use polars::prelude::*;
use std::collections::HashMap;
use std::time::Duration;
use web_time::Instant;

const BYTES_PER_MEBIBYTE: f64 = 1_048_576.0;
const SERIES_METADATA_OVERHEAD_BYTES: u64 = 64;
const BITS_PER_BYTE_COUNT: usize = 8;
const STRING_VALUE_OVERHEAD_BYTES: usize = 24;
const NULL_VALUE_ESTIMATE_BYTES: u64 = 8;
const DEFAULT_STRING_VALUE_BYTES: u64 = 32;
const DEFAULT_COMPLEX_VALUE_BYTES: u64 = 16;

// AIDEV-NOTE: NodeMemoryStats tracks performance metrics for optimization decisions
/// Memory usage statistics for a node
/// Tiger Style: Use u64 for byte counts (portable across architectures),
/// u32 for bounded counts like rows/columns.
#[derive(Debug, Clone, Default)]
pub struct NodeMemoryStats {
    /// Peak memory usage in bytes.
    /// Tiger Style: Use u64 for byte counts - portable and handles large files.
    pub peak_memory_bytes: u64,
    /// Current memory usage in bytes.
    /// Tiger Style: Use u64 for byte counts - portable and handles large files.
    pub current_memory_bytes: u64,
    /// Processing time
    pub processing_time: Duration,
    /// Number of rows processed.
    /// Tiger Style: Use u32 for row counts - 4B rows is sufficient for any dataset.
    pub rows_processed: u32,
    /// Number of columns.
    /// Tiger Style: Use u32 for column counts - bounded by practical limits.
    pub columns: u32,
}

impl NodeMemoryStats {
    /// Calculate memory usage for a DataFrame
    pub fn from_dataframe(df: &DataFrame, processing_time: Duration) -> Self {
        let memory_bytes = estimate_dataframe_memory(df);
        let rows = saturating_u32_count(df.height());
        let cols = saturating_u32_count(df.width());

        Self {
            peak_memory_bytes: memory_bytes,
            current_memory_bytes: memory_bytes,
            processing_time,
            rows_processed: rows,
            columns: cols,
        }
    }

    /// Get memory usage in MB
    pub fn memory_mb(&self) -> f64 {
        self.current_memory_bytes as f64 / BYTES_PER_MEBIBYTE
    }

    /// Get peak memory usage in MB
    pub fn peak_memory_mb(&self) -> f64 {
        self.peak_memory_bytes as f64 / BYTES_PER_MEBIBYTE
    }

    /// Get processing speed (rows per second)
    pub fn rows_per_second(&self) -> f64 {
        if self.processing_time.as_secs_f64() > 0.0 {
            f64::from(self.rows_processed) / self.processing_time.as_secs_f64()
        } else {
            0.0
        }
    }
}

fn saturating_u32_count(count: usize) -> u32 {
    match u32::try_from(count) {
        Ok(count_u32) => count_u32,
        Err(_) => u32::MAX,
    }
}

fn saturating_u64_count(count: usize) -> u64 {
    match u64::try_from(count) {
        Ok(count_u64) => count_u64,
        Err(_) => u64::MAX,
    }
}

fn packed_bitmap_size_bytes(value_count: usize) -> u64 {
    let whole_byte_count = value_count / BITS_PER_BYTE_COUNT;
    saturating_u64_count(whole_byte_count.saturating_add(1))
}

/// Pipeline memory tracker
#[derive(Debug, Clone, Default)]
pub struct PipelineMemoryTracker {
    /// Memory stats per node
    pub node_stats: HashMap<String, NodeMemoryStats>,
    /// Total pipeline processing time
    pub total_time: Duration,
    /// Pipeline start time
    start_time: Option<Instant>,
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(tigerstyle::ambient_clock, reason = "memory tracker timing read")
)]
fn tracker_start_time() -> Instant {
    Instant::now()
}

impl PipelineMemoryTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Start tracking pipeline execution
    pub fn start(&mut self) {
        // FCIS: timing at shell/I/O boundary — acceptable
        self.start_time = Some(tracker_start_time());
        self.node_stats.clear();
    }

    /// Record node processing started
    pub fn start_node(&mut self, node_id: &str) -> NodeTimer {
        // FCIS: timing at shell/I/O boundary — acceptable
        NodeTimer {
            node_id: node_id.to_string(),
            start_time: tracker_start_time(),
        }
    }

    /// Record node processing completed
    pub fn finish_node(&mut self, timer: NodeTimer, output_df: Option<&DataFrame>) {
        let processing_time = timer.start_time.elapsed();

        let stats = if let Some(df) = output_df {
            NodeMemoryStats::from_dataframe(df, processing_time)
        } else {
            NodeMemoryStats {
                processing_time,
                ..Default::default()
            }
        };

        self.node_stats.insert(timer.node_id, stats);
    }

    /// Finish tracking pipeline execution
    pub fn finish(&mut self) {
        if let Some(start) = self.start_time {
            self.total_time = start.elapsed();
        }
    }

    /// Get total memory usage across all nodes
    pub fn total_memory_mb(&self) -> f64 {
        self.node_stats.values().map(|s| s.memory_mb()).sum()
    }

    /// Get peak memory usage
    pub fn peak_memory_mb(&self) -> f64 {
        // Tiger Style: Use total_cmp for proper f64 ordering (handles NaN deterministically)
        // NaN values sort to the end, so max will return a valid number if any exist
        self.node_stats
            .values()
            .map(|s| s.peak_memory_mb())
            .max_by(|a, b| a.total_cmp(b))
            .unwrap_or(0.0)
    }

    // AIDEV-NOTE: Memory report provides actionable insights for pipeline optimization
    /// Generate a memory report
    pub fn report(&self) -> String {
        let mut summary_text = String::new();

        summary_text.push_str("=== Pipeline Memory Report ===\n");
        summary_text.push_str(&format!("Total execution time: {:?}\n", self.total_time));
        summary_text.push_str(&format!(
            "Total memory usage: {:.2} MB\n",
            self.total_memory_mb()
        ));
        summary_text.push_str(&format!(
            "Peak memory usage: {:.2} MB\n\n",
            self.peak_memory_mb()
        ));

        summary_text.push_str("Node Statistics:\n");
        for (node_id, stats) in &self.node_stats {
            summary_text.push_str(&format!("\n{node_id}: \n"));
            summary_text.push_str(&format!("  Memory: {:.2} MB\n", stats.memory_mb()));
            summary_text.push_str(&format!("  Processing time: {:?}\n", stats.processing_time));
            summary_text.push_str(&format!("  Rows processed: {}\n", stats.rows_processed));
            summary_text.push_str(&format!(
                "  Processing speed: {:.0} rows/sec\n",
                stats.rows_per_second()
            ));
        }

        summary_text
    }
}

/// Timer for tracking node execution
pub struct NodeTimer {
    node_id: String,
    start_time: Instant,
}

// AIDEV-NOTE: Memory estimation helps identify memory-intensive transformations
/// Estimate memory usage of a DataFrame
/// Tiger Style: Returns u64 for byte counts - portable and handles large datasets.
pub fn estimate_dataframe_memory(df: &DataFrame) -> u64 {
    let mut total_bytes: u64 = 0;

    for column in df.columns() {
        total_bytes =
            total_bytes.saturating_add(estimate_series_memory(column.as_materialized_series()));
    }

    total_bytes
}

/// Estimate memory usage of a Series
/// Tiger Style: Returns u64 for byte counts.
fn estimate_series_memory(series: &Series) -> u64 {
    let value_count = series.len();
    let data_size_bytes = estimate_data_type_memory(series.dtype(), value_count, series);

    // AIDEV-NOTE: Null bitmap uses 1 bit per value, packed into bytes.
    let null_bitmap_size_bytes = if series.null_count() > 0 {
        packed_bitmap_size_bytes(value_count)
    } else {
        0
    };

    SERIES_METADATA_OVERHEAD_BYTES
        .saturating_add(data_size_bytes)
        .saturating_add(null_bitmap_size_bytes)
}

/// Estimate memory usage based on data type
/// Tiger Style: Returns u64 for byte counts.
fn estimate_data_type_memory(dtype: &DataType, value_count: usize, series: &Series) -> u64 {
    match dtype {
        DataType::Boolean => estimate_boolean_memory(value_count),
        DataType::UInt8 | DataType::Int8 => estimate_numeric_memory(value_count, 1),
        DataType::UInt16 | DataType::Int16 => estimate_numeric_memory(value_count, 2),
        DataType::UInt32 | DataType::Int32 | DataType::Float32 => {
            estimate_numeric_memory(value_count, 4)
        }
        DataType::UInt64 | DataType::Int64 | DataType::Float64 => {
            estimate_numeric_memory(value_count, 8)
        }
        DataType::String => estimate_string_memory(series, value_count),
        DataType::Date => estimate_temporal_memory(value_count, 4),
        DataType::Datetime(_, _) | DataType::Duration(_) | DataType::Time => {
            estimate_temporal_memory(value_count, 8)
        }
        _ => estimate_default_memory(value_count),
    }
}

/// Estimate memory for boolean data type
/// Tiger Style: Returns u64 for byte counts.
fn estimate_boolean_memory(value_count: usize) -> u64 {
    packed_bitmap_size_bytes(value_count)
}

/// Estimate memory for numeric data types
/// Tiger Style: Returns u64 for byte counts.
fn estimate_numeric_memory(value_count: usize, bytes_per_value: u64) -> u64 {
    saturating_u64_count(value_count).saturating_mul(bytes_per_value)
}

/// Estimate memory for string data type
/// Tiger Style: Returns u64 for byte counts.
fn estimate_string_memory(series: &Series, value_count: usize) -> u64 {
    // AIDEV-NOTE: String memory includes per-string overhead in Rust.
    if let Ok(str_series) = series.str() {
        str_series
            .iter()
            .map(|opt| {
                opt.map(|text| {
                    saturating_u64_count(text.len().saturating_add(STRING_VALUE_OVERHEAD_BYTES))
                })
                .unwrap_or(NULL_VALUE_ESTIMATE_BYTES)
            })
            .fold(0_u64, u64::saturating_add)
    } else {
        saturating_u64_count(value_count).saturating_mul(DEFAULT_STRING_VALUE_BYTES)
    }
}

/// Estimate memory for temporal data types (Date, Datetime, Duration, Time)
/// Tiger Style: Returns u64 for byte counts.
fn estimate_temporal_memory(value_count: usize, bytes_per_value: u64) -> u64 {
    estimate_numeric_memory(value_count, bytes_per_value)
}

/// Estimate memory for unknown or complex data types
/// Tiger Style: Returns u64 for byte counts.
fn estimate_default_memory(value_count: usize) -> u64 {
    saturating_u64_count(value_count).saturating_mul(DEFAULT_COMPLEX_VALUE_BYTES)
}
