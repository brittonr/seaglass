//! Functional core: node comparison and diffing logic
// Node comparison implementations for Seaglass
use super::Node;
use std::collections::BTreeSet;
use web_time::SystemTime;

// Re-export DataFrame digest helpers for backward compatibility.
pub use super::node::{
    DataFrameDigestError, DataFrameDigestLimits, dataframe_content_digest,
    dataframe_content_digest_with_limits, hash_dataframe, stable_dataframe_dtype_label,
    try_hash_dataframe,
};

/// Different levels of node comparison
#[derive(Debug, Clone, Copy)]
pub enum ComparisonLevel {
    /// Only compare IDs
    Identity,
    /// Compare configuration (transformations, validation rules)
    Configuration,
    /// Compare input/output data
    Data,
    /// Compare everything including cached state
    Full,
}

/// Result of node comparison with detailed differences
#[derive(Debug, Clone)]
pub struct NodeComparisonResult {
    pub are_equal: bool,
    pub differences: Vec<String>,
}

impl NodeComparisonResult {
    fn new() -> Self {
        Self {
            are_equal: true,
            differences: Vec::new(),
        }
    }

    fn add_difference(&mut self, diff: String) {
        self.are_equal = false;
        self.differences.push(diff);
    }
}

/// Compare two nodes at various levels
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "comparison levels are exhaustive so new levels require explicit comparison semantics"
    )
)]
pub fn compare_nodes(node1: &Node, node2: &Node, level: ComparisonLevel) -> NodeComparisonResult {
    debug_assert!(!node1.id.is_empty(), "first node ID must not be empty");
    debug_assert!(!node2.id.is_empty(), "second node ID must not be empty");

    let mut result = NodeComparisonResult::new();

    match level {
        ComparisonLevel::Identity => {
            if node1.id != node2.id {
                result.add_difference(format!("ID mismatch: '{}' vs '{}'", node1.id, node2.id));
            }
        }

        ComparisonLevel::Configuration => {
            compare_configuration(node1, node2, &mut result);
        }

        ComparisonLevel::Data => {
            compare_configuration(node1, node2, &mut result);
            compare_data(node1, node2, &mut result);
        }

        ComparisonLevel::Full => {
            compare_configuration(node1, node2, &mut result);
            compare_data(node1, node2, &mut result);
            compare_state(node1, node2, &mut result);
        }
    }

    result
}

/// Compare node configurations
fn compare_configuration(node1: &Node, node2: &Node, result: &mut NodeComparisonResult) {
    debug_assert!(!node1.id.is_empty(), "first node ID must not be empty");
    debug_assert!(!node2.id.is_empty(), "second node ID must not be empty");

    // Basic properties
    if node1.id != node2.id {
        result.add_difference(format!("ID: '{}' vs '{}'", node1.id, node2.id));
    }

    if node1.name != node2.name {
        result.add_difference(format!("Name: '{}' vs '{}'", node1.name, node2.name));
    }

    if node1.input_source != node2.input_source {
        result.add_difference(format!(
            "Input source: '{}' vs '{}'",
            node1.input_source, node2.input_source
        ));
    }

    // Transformations
    if node1.transformations.len() != node2.transformations.len() {
        result.add_difference(format!(
            "Transformation count: {} vs {}",
            node1.transformations.len(),
            node2.transformations.len()
        ));
    } else {
        for (i, (t1, t2)) in node1
            .transformations
            .iter()
            .zip(node2.transformations.iter())
            .enumerate()
        {
            if t1 != t2 {
                result.add_difference(format!("Transformation[{i}] differs"));
            }
        }
    }

    // Validation rules
    if node1.validations.len() != node2.validations.len() {
        result.add_difference(format!(
            "Validations count: {} vs {}",
            node1.validations.len(),
            node2.validations.len()
        ));
    } else {
        for (i, (v1, v2)) in node1
            .validations
            .iter()
            .zip(node2.validations.iter())
            .enumerate()
        {
            if v1 != v2 {
                result.add_difference(format!("Validation[{i}] differs"));
            }
        }
    }
}

/// Compare node data (input/output DataFrames)
fn compare_data(node1: &Node, node2: &Node, result: &mut NodeComparisonResult) {
    debug_assert!(!node1.id.is_empty(), "first node ID must not be empty");
    debug_assert!(!node2.id.is_empty(), "second node ID must not be empty");

    // Compare input DataFrames using hashes
    match (&node1.input_df, &node2.input_df) {
        (None, None) => {}
        (Some(_), None) | (None, Some(_)) => {
            result.add_difference("Input data presence mismatch".to_string());
        }
        (Some(df1), Some(df2)) => {
            let hash1 = hash_dataframe(df1);
            let hash2 = hash_dataframe(df2);

            if hash1 != hash2 {
                result.add_difference(format!(
                    "Input data hash mismatch: {} vs {} (shape: {:?} vs {:?})",
                    hash1,
                    hash2,
                    df1.shape(),
                    df2.shape()
                ));
            }
        }
    }

    // Compare output DataFrames using hashes
    match (&node1.output_df, &node2.output_df) {
        (None, None) => {}
        (Some(_), None) | (None, Some(_)) => {
            result.add_difference("Output data presence mismatch".to_string());
        }
        (Some(df1), Some(df2)) => {
            let hash1 = hash_dataframe(df1);
            let hash2 = hash_dataframe(df2);

            if hash1 != hash2 {
                result.add_difference(format!(
                    "Output data hash mismatch: {} vs {} (shape: {:?} vs {:?})",
                    hash1,
                    hash2,
                    df1.shape(),
                    df2.shape()
                ));
            }
        }
    }
}

/// Compare node state (dirty flag, validation reports, etc.)
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "state comparison formats owned diagnostics through non-const stable APIs"
    )
)]
fn compare_state(node1: &Node, node2: &Node, result: &mut NodeComparisonResult) {
    debug_assert!(!node1.id.is_empty(), "first node ID must not be empty");
    debug_assert!(!node2.id.is_empty(), "second node ID must not be empty");

    if node1.dirty != node2.dirty {
        result.add_difference(format!("Dirty flag: {} vs {}", node1.dirty, node2.dirty));
    }

    // Compare validation reports
    match (&node1.validation_report, &node2.validation_report) {
        (None, None) => {}
        (Some(_), None) | (None, Some(_)) => {
            result.add_difference("Validation report presence mismatch".to_string());
        }
        (Some(r1), Some(r2)) => {
            if r1.errors.len() != r2.errors.len() {
                result.add_difference(format!(
                    "Validation error count: {} vs {}",
                    r1.errors.len(),
                    r2.errors.len()
                ));
            }

            if r1.warnings.len() != r2.warnings.len() {
                result.add_difference(format!(
                    "Validation warning count: {} vs {}",
                    r1.warnings.len(),
                    r2.warnings.len()
                ));
            }
        }
    }
}

/// Track data changes across multiple versions of a node
#[derive(Debug, Clone)]
pub struct NodeDataHistory {
    pub node_id: String,
    pub versions: Vec<DataSnapshot>,
}

#[derive(Debug, Clone)]
pub struct DataSnapshot {
    pub timestamp: SystemTime,
    pub data_hash: u64,
    pub row_count: u64,
    pub column_count: u32,
    pub columns: Vec<String>,
}

impl NodeDataHistory {
    pub fn new(node_id: String) -> Self {
        Self {
            node_id,
            versions: Vec::new(),
        }
    }

    /// Pure snapshot capture with a pre-captured timestamp (functional core)
    pub fn capture_snapshot_at(&mut self, node: &Node, now: SystemTime) {
        if let Some(df) = &node.input_df {
            debug_assert!(
                u32::try_from(df.width()).is_ok(),
                "DataFrame width exceeds u32::MAX"
            );
            let snapshot = DataSnapshot {
                timestamp: now,
                data_hash: hash_dataframe(df),
                row_count: df.height() as u64,
                column_count: df.width() as u32,
                columns: df
                    .get_column_names()
                    .iter()
                    .map(|s| s.to_string())
                    .collect(),
            };
            self.versions.push(snapshot);
        }
    }

    /// Capture a snapshot of the node's current data state with an explicit timestamp.
    pub fn capture_snapshot(&mut self, node: &Node, now: SystemTime) {
        self.capture_snapshot_at(node, now);
    }

    /// Check if the current data matches any previous version
    pub fn find_matching_version(&self, current_hash: u64) -> Option<&DataSnapshot> {
        self.versions.iter().find(|v| v.data_hash == current_hash)
    }

    /// Get all unique data hashes in chronological order
    pub fn unique_versions(&self) -> Vec<&DataSnapshot> {
        let mut seen_hashes = BTreeSet::new();
        self.versions
            .iter()
            .filter(|v| seen_hashes.insert(v.data_hash))
            .collect()
    }
}

// Node comparison methods (same_config, config_hash, etc.) moved to pipeline::core::node
