//! Pure node identity helpers for UI-event adapters.
//!
//! UI shells should carry durable node IDs. When a legacy adapter still needs a
//! positional index, resolve that index from current pipeline facts at the last
//! possible boundary and fail closed for stale captured positions.

use thiserror::Error;

/// Request facts for resolving a durable node ID to a current positional index.
#[derive(Clone, Copy, Debug)]
pub struct NodeIndexResolutionRequest<'a> {
    pub nodes: &'a [seaglass_types::pipeline::Node],
    pub node_id: &'a str,
    pub captured_index: Option<usize>,
}

/// Structured node index resolution failures.
#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum NodeIndexResolutionError {
    #[error("node ID is required for node index resolution")]
    EmptyNodeId,
    #[error("node {node_id} was not found")]
    MissingNode { node_id: String },
    #[error("node {node_id} appears at multiple indices: {first_index} and {second_index}")]
    DuplicateNodeId {
        node_id: String,
        first_index: usize,
        second_index: usize,
    },
    #[error("captured index {captured_index} for node {node_id} is out of bounds for {node_count} nodes")]
    CapturedIndexOutOfBounds {
        node_id: String,
        captured_index: usize,
        node_count: usize,
    },
    #[error("captured index {captured_index} targets node {captured_node_id}, not intended node {node_id}")]
    StaleCapturedIndex {
        node_id: String,
        captured_index: usize,
        captured_node_id: String,
    },
}

/// Resolve a current positional index from a durable node ID.
pub fn resolve_node_index(
    request: NodeIndexResolutionRequest<'_>,
) -> Result<usize, NodeIndexResolutionError> {
    let node_id = request.node_id.trim();
    if node_id.is_empty() {
        return Err(NodeIndexResolutionError::EmptyNodeId);
    }

    let resolved_index = unique_node_index(request.nodes, node_id)?;
    if let Some(captured_index) = request.captured_index {
        validate_captured_index(request.nodes, node_id, captured_index)?;
        return Ok(captured_index);
    }

    Ok(resolved_index)
}

fn unique_node_index(
    nodes: &[seaglass_types::pipeline::Node],
    node_id: &str,
) -> Result<usize, NodeIndexResolutionError> {
    let mut first_match = None;
    for (index, node) in nodes.iter().enumerate() {
        if node.id != node_id {
            continue;
        }
        if let Some(first_index) = first_match {
            return Err(NodeIndexResolutionError::DuplicateNodeId {
                node_id: node_id.to_string(),
                first_index,
                second_index: index,
            });
        }
        first_match = Some(index);
    }

    first_match.ok_or_else(|| NodeIndexResolutionError::MissingNode {
        node_id: node_id.to_string(),
    })
}

fn validate_captured_index(
    nodes: &[seaglass_types::pipeline::Node],
    node_id: &str,
    captured_index: usize,
) -> Result<(), NodeIndexResolutionError> {
    let Some(captured_node) = nodes.get(captured_index) else {
        return Err(NodeIndexResolutionError::CapturedIndexOutOfBounds {
            node_id: node_id.to_string(),
            captured_index,
            node_count: nodes.len(),
        });
    };
    if captured_node.id != node_id {
        return Err(NodeIndexResolutionError::StaleCapturedIndex {
            node_id: node_id.to_string(),
            captured_index,
            captured_node_id: captured_node.id.to_string(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const NODE_ALPHA: &str = "node_alpha";
    const NODE_BRAVO: &str = "node_bravo";
    const NODE_CHARLIE: &str = "node_charlie";
    const INDEX_ZERO: usize = 0;
    const INDEX_ONE: usize = 1;
    const INDEX_TWO: usize = 2;
    const OUT_OF_BOUNDS_INDEX: usize = 4;
    const NODE_COUNT_THREE: usize = 3;

    #[test]
    fn resolves_node_id_before_and_after_reorder() {
        let original = nodes(&[NODE_ALPHA, NODE_BRAVO, NODE_CHARLIE]);
        let reordered = nodes(&[NODE_CHARLIE, NODE_ALPHA, NODE_BRAVO]);

        assert_eq!(resolve(&original, NODE_BRAVO, None), Ok(INDEX_ONE));
        assert_eq!(resolve(&reordered, NODE_BRAVO, None), Ok(INDEX_TWO));
    }

    #[test]
    fn resolves_node_id_after_import_replacement() {
        let imported = nodes(&[NODE_BRAVO, NODE_CHARLIE, NODE_ALPHA]);

        assert_eq!(resolve(&imported, NODE_ALPHA, None), Ok(INDEX_TWO));
    }

    #[test]
    fn accepts_matching_captured_index_at_boundary() {
        let current = nodes(&[NODE_ALPHA, NODE_BRAVO, NODE_CHARLIE]);

        assert_eq!(
            resolve(&current, NODE_BRAVO, Some(INDEX_ONE)),
            Ok(INDEX_ONE)
        );
    }

    #[test]
    fn rejects_empty_node_id() {
        let current = nodes(&[NODE_ALPHA]);

        assert_eq!(
            resolve(&current, " ", None),
            Err(NodeIndexResolutionError::EmptyNodeId)
        );
    }

    #[test]
    fn rejects_missing_or_deleted_node() {
        let current = nodes(&[NODE_ALPHA, NODE_CHARLIE]);

        assert_eq!(
            resolve(&current, NODE_BRAVO, None),
            Err(NodeIndexResolutionError::MissingNode {
                node_id: NODE_BRAVO.to_string()
            })
        );
    }

    #[test]
    fn rejects_duplicate_node_ids() {
        let current = nodes(&[NODE_ALPHA, NODE_BRAVO, NODE_BRAVO]);

        assert_eq!(
            resolve(&current, NODE_BRAVO, None),
            Err(NodeIndexResolutionError::DuplicateNodeId {
                node_id: NODE_BRAVO.to_string(),
                first_index: INDEX_ONE,
                second_index: INDEX_TWO,
            })
        );
    }

    #[test]
    fn rejects_stale_captured_index_after_reorder() {
        let current = nodes(&[NODE_BRAVO, NODE_ALPHA, NODE_CHARLIE]);

        assert_eq!(
            resolve(&current, NODE_ALPHA, Some(INDEX_ZERO)),
            Err(NodeIndexResolutionError::StaleCapturedIndex {
                node_id: NODE_ALPHA.to_string(),
                captured_index: INDEX_ZERO,
                captured_node_id: NODE_BRAVO.to_string(),
            })
        );
    }

    #[test]
    fn rejects_out_of_bounds_captured_index() {
        let current = nodes(&[NODE_ALPHA, NODE_BRAVO, NODE_CHARLIE]);

        assert_eq!(
            resolve(&current, NODE_ALPHA, Some(OUT_OF_BOUNDS_INDEX)),
            Err(NodeIndexResolutionError::CapturedIndexOutOfBounds {
                node_id: NODE_ALPHA.to_string(),
                captured_index: OUT_OF_BOUNDS_INDEX,
                node_count: NODE_COUNT_THREE,
            })
        );
    }

    fn resolve(
        nodes: &[seaglass_types::pipeline::Node],
        node_id: &str,
        captured_index: Option<usize>,
    ) -> Result<usize, NodeIndexResolutionError> {
        resolve_node_index(NodeIndexResolutionRequest {
            nodes,
            node_id,
            captured_index,
        })
    }

    fn nodes(ids: &[&str]) -> Vec<seaglass_types::pipeline::Node> {
        ids.iter()
            .map(|id| {
                seaglass_types::pipeline::Node::new(
                    (*id).try_into().expect("valid fixture ID"),
                    *id,
                )
            })
            .collect()
    }
}
