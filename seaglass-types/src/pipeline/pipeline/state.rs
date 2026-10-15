//! Pipeline runtime state management

use super::node::Node;
use super::validation_report::ValidationReport;

/// Pipeline state management utilities
pub struct PipelineState;

impl PipelineState {
    /// Collect all validation reports from nodes into a single report
    pub fn get_merged_validation_report(nodes: &[Node]) -> ValidationReport {
        let mut combined = ValidationReport::new();

        for node in nodes {
            if let Some(report) = &node.validation_report {
                combined.merge(report);
            }
        }

        combined
    }

    /// Check if any nodes are dirty
    pub fn has_dirty_nodes(nodes: &[Node]) -> bool {
        nodes.iter().any(|node| node.is_dirty())
    }

    /// Mark all nodes as dirty
    pub fn mark_all_dirty(nodes: &mut [Node]) {
        for node in nodes {
            node.mark_dirty();
        }
    }
}
