//! Pipeline indexing and O(1) lookup functionality

use super::input_source::InputSource;
use super::node::Node;
use std::collections::HashMap;

/// Convert a private collection slot into a public, platform-stable index.
pub(crate) fn storage_index_to_public(index: usize) -> u64 {
    match u64::try_from(index) {
        Ok(public_index) => public_index,
        Err(_) => u64::MAX,
    }
}

/// Convert a public index into a private collection slot.
pub(crate) fn public_index_to_storage(index: u64) -> Option<usize> {
    usize::try_from(index).ok()
}

/// Manages efficient O(1) lookups for pipeline nodes
#[derive(Debug, PartialEq)]
pub struct PipelineIndex {
    /// HashMap index for O(1) node lookups by ID
    node_index: HashMap<String, usize>,

    /// Reverse index mapping node IDs to their dependent nodes for O(1) dependency lookups
    dependency_index: HashMap<String, Vec<usize>>,

    /// Flag to track if the index needs rebuilding
    index_dirty: bool,
}

impl Default for PipelineIndex {
    fn default() -> Self {
        Self {
            node_index: HashMap::new(),
            dependency_index: HashMap::new(),
            index_dirty: true,
        }
    }
}

impl PipelineIndex {
    /// Create a new pipeline index
    pub fn new() -> Self {
        Self::default()
    }

    /// Rebuild the node index for O(1) lookups
    pub fn rebuild(&mut self, nodes: &[Node]) {
        self.node_index.clear();
        self.dependency_index.clear();

        // Build forward index (ID -> index)
        for (node_index, node) in nodes.iter().enumerate() {
            self.node_index.insert(node.id.to_string(), node_index);
        }

        // Build reverse dependency index (ID -> list of dependent node indices)
        for (node_index, node) in nodes.iter().enumerate() {
            if let InputSource::Node(ref input_id) = node.input_source {
                self.dependency_index
                    .entry(input_id.to_string())
                    .or_default()
                    .push(node_index);
            }
        }

        self.index_dirty = false;
    }

    /// Mark the index as dirty (needs rebuilding)
    pub fn mark_dirty(&mut self) {
        self.index_dirty = true;
    }

    /// Check if the index is dirty
    pub fn is_dirty(&self) -> bool {
        self.index_dirty
    }

    /// Get a public node index by ID (returns None if index is dirty).
    pub fn get_node_index(&self, id: &str) -> Option<u64> {
        self.get_node_storage_index(id).map(storage_index_to_public)
    }

    /// Get public dependent node indices for a given node ID.
    pub fn get_dependent_indices(&self, id: &str) -> Option<Vec<u64>> {
        self.get_dependent_storage_indices(id).map(|indices| {
            indices
                .iter()
                .copied()
                .map(storage_index_to_public)
                .collect()
        })
    }

    /// Add a new node to the index from a public index value.
    pub fn add_node(&mut self, id: String, index: u64) -> bool {
        let Some(storage_index) = public_index_to_storage(index) else {
            self.mark_dirty();
            return false;
        };
        self.add_node_storage_index(id, storage_index);
        true
    }

    pub(crate) fn get_node_storage_index(&self, id: &str) -> Option<usize> {
        if self.index_dirty {
            None
        } else {
            self.node_index.get(id).copied()
        }
    }

    pub(crate) fn get_dependent_storage_indices(&self, id: &str) -> Option<&[usize]> {
        if self.index_dirty {
            None
        } else {
            self.dependency_index.get(id).map(Vec::as_slice)
        }
    }

    pub(crate) fn add_node_storage_index(&mut self, id: String, index: usize) {
        self.node_index.insert(id, index);
    }

    /// Clear all indices
    pub fn clear(&mut self) {
        self.node_index.clear();
        self.dependency_index.clear();
        self.index_dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST_INDEX: usize = 1;
    const FIRST_INDEX_U64: u64 = 1;
    const OVERSIZED_PUBLIC_INDEX: u64 = u64::MAX;
    const NODE_ID: &str = "node_1";
    const MISSING_NODE_ID: &str = "missing";

    #[test]
    fn public_index_round_trip_accepts_valid_values() {
        let public_index = storage_index_to_public(FIRST_INDEX);
        let storage_index = public_index_to_storage(public_index);

        assert_eq!(public_index, FIRST_INDEX_U64);
        assert_eq!(storage_index, Some(FIRST_INDEX));
    }

    #[test]
    fn node_lookup_returns_public_index() {
        let mut index = PipelineIndex::new();
        index.index_dirty = false;
        index.add_node_storage_index(NODE_ID.to_string(), FIRST_INDEX);

        assert_eq!(index.get_node_index(NODE_ID), Some(FIRST_INDEX_U64));
    }

    #[test]
    fn node_lookup_fails_closed_when_dirty_or_missing() {
        let mut index = PipelineIndex::new();
        index.add_node_storage_index(NODE_ID.to_string(), FIRST_INDEX);

        assert_eq!(index.get_node_index(NODE_ID), None);
        index.index_dirty = false;
        assert_eq!(index.get_node_index(MISSING_NODE_ID), None);
    }

    #[test]
    fn public_add_node_rejects_unrepresentable_storage_index() {
        let mut index = PipelineIndex::new();
        let accepted = index.add_node(NODE_ID.to_string(), OVERSIZED_PUBLIC_INDEX);

        if public_index_to_storage(OVERSIZED_PUBLIC_INDEX).is_some() {
            assert!(accepted, "u64::MAX is representable on this target");
        } else {
            assert!(!accepted, "unrepresentable public index should fail closed");
            assert!(
                index.is_dirty(),
                "failed public insert marks the cache dirty"
            );
        }
    }
}
