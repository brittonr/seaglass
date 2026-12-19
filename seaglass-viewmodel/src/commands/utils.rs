//! Utilities for command pattern implementation
//!
//! Functional core: pure helper functions for node lookup and command validation.

use super::{CommandError, CommandResult};
use crate::numeric_casts::usize_to_u64;
use seaglass_types::pipeline::Node;
use seaglass_types::pipeline::Pipeline;

/// Find a node by ID (mutable reference)
pub fn find_node_mut<'a>(
    pipeline: &'a mut Pipeline,
    node_id: &str,
) -> Result<&'a mut Node, CommandError> {
    pipeline
        .pipeline
        .iter_mut()
        .find(|n| n.id == node_id)
        .ok_or_else(|| CommandError::InvalidState(format!("Node {node_id} not found")))
}

/// Find a node by ID (immutable reference)
pub fn find_node<'a>(pipeline: &'a Pipeline, node_id: &str) -> Result<&'a Node, CommandError> {
    pipeline
        .pipeline
        .iter()
        .find(|n| n.id == node_id)
        .ok_or_else(|| CommandError::InvalidState(format!("Node {node_id} not found")))
}

/// Find a node index by ID
pub fn find_node_index(pipeline: &Pipeline, node_id: &str) -> Result<u64, CommandError> {
    pipeline
        .pipeline
        .iter()
        .position(|n| n.id == node_id)
        .map(|index| usize_to_u64(index, "node index"))
        .ok_or_else(|| CommandError::InvalidState(format!("Node {node_id} not found")))
}

/// Check if a command has been executed
pub fn check_executed(executed: bool) -> CommandResult {
    if !executed {
        return Err(CommandError::InvalidState(
            "Command not executed".to_string(),
        ));
    }
    Ok(())
}

/// Check if a command has NOT been executed
pub fn check_not_executed(executed: bool) -> CommandResult {
    if executed {
        return Err(CommandError::InvalidState(
            "Command already executed".to_string(),
        ));
    }
    Ok(())
}

/// Mark a node as dirty (needs reprocessing)
#[inline]
pub fn mark_node_dirty(node: &mut Node) {
    node.dirty = true;
}

/// Named bounds for validating an index.
pub struct IndexBounds<'a> {
    pub index: u64,
    pub len: u64,
    pub item_type: &'a str,
}

/// Validate an index is within bounds
pub fn validate_index(bounds: IndexBounds<'_>) -> CommandResult {
    if bounds.index >= bounds.len {
        return Err(CommandError::InvalidState(format!(
            "{} index {} out of bounds (len: {})",
            bounds.item_type, bounds.index, bounds.len
        )));
    }
    Ok(())
}

/// Validate multiple node IDs exist in the pipeline
pub fn validate_node_ids(pipeline: &Pipeline, node_ids: &[String]) -> CommandResult {
    for node_id in node_ids {
        find_node(pipeline, node_id)?;
    }
    Ok(())
}

/// Check if an optional value exists or return error
pub fn require_some<'a, T>(value: &'a Option<T>, error_msg: &str) -> Result<&'a T, CommandError> {
    value
        .as_ref()
        .ok_or_else(|| CommandError::InvalidState(error_msg.to_string()))
}

/// Check if an optional value exists (mutable) or return error
pub fn require_some_mut<'a, T>(
    value: &'a mut Option<T>,
    error_msg: &str,
) -> Result<&'a mut T, CommandError> {
    value
        .as_mut()
        .ok_or_else(|| CommandError::InvalidState(error_msg.to_string()))
}

/// Macro for executing code on a node with automatic dirty marking
#[macro_export]
macro_rules! with_node_mut {
    ($pipeline:expr, $node_id:expr, $body:expr) => {{
        let node = $crate::commands::utils::find_node_mut($pipeline, $node_id)?;
        let result = $body(node);
        $crate::commands::utils::mark_node_dirty(node);
        result
    }};
}

/// Macro for common execute pattern
#[macro_export]
macro_rules! execute_on_node {
    ($self:expr, $state:expr, $body:expr) => {{
        $crate::commands::utils::check_not_executed($self.executed)?;
        let pipeline = $state.write();
        let result = with_node_mut!(pipeline, &$self.node_id, $body)?;
        $self.executed = true;
        Ok(result)
    }};
}

/// Macro for common undo pattern
#[macro_export]
macro_rules! undo_on_node {
    ($self:expr, $state:expr, $body:expr) => {{
        $crate::commands::utils::check_executed($self.executed)?;
        let pipeline = $state.write();
        let result = with_node_mut!(pipeline, &$self.node_id, $body)?;
        $self.executed = false;
        Ok(result)
    }};
}

#[cfg(test)]
mod tests {
    use super::*;
    use seaglass_types::pipeline::{Node, Pipeline};

    fn make_pipeline(ids: &[&str]) -> Pipeline {
        let mut p = Pipeline::default();
        for id in ids {
            let node = Node::new((*id).try_into().expect("valid fixture ID"), *id);
            p.pipeline.push(node);
        }
        p
    }

    #[test]
    fn find_node_exists() {
        let p = make_pipeline(&["a", "b", "c"]);
        let node = find_node(&p, "b").unwrap();
        assert_eq!(node.id, "b");
    }

    #[test]
    fn find_node_missing() {
        let p = make_pipeline(&["a"]);
        assert!(find_node(&p, "z").is_err());
    }

    #[test]
    fn find_node_index_exists() {
        let p = make_pipeline(&["x", "y", "z"]);
        assert_eq!(find_node_index(&p, "y").unwrap(), 1);
    }

    #[test]
    fn find_node_index_missing() {
        let p = make_pipeline(&["x"]);
        assert!(find_node_index(&p, "nope").is_err());
    }

    #[test]
    fn find_node_mut_exists() {
        let mut p = make_pipeline(&["a", "b"]);
        let node = find_node_mut(&mut p, "a").unwrap();
        node.name = "changed".to_string();
        assert_eq!(p.pipeline[0].name, "changed");
    }

    #[test]
    fn check_executed_true() {
        assert!(check_executed(true).is_ok());
    }

    #[test]
    fn check_executed_false() {
        assert!(check_executed(false).is_err());
    }

    #[test]
    fn check_not_executed_true() {
        assert!(check_not_executed(true).is_err());
    }

    #[test]
    fn check_not_executed_false() {
        assert!(check_not_executed(false).is_ok());
    }

    #[test]
    fn validate_index_in_bounds() {
        assert!(validate_index(IndexBounds {
            index: 2,
            len: 5,
            item_type: "item",
        })
        .is_ok());
    }

    #[test]
    fn validate_index_out_of_bounds() {
        assert!(validate_index(IndexBounds {
            index: 5,
            len: 5,
            item_type: "item",
        })
        .is_err());
    }

    #[test]
    fn validate_node_ids_all_exist() {
        let p = make_pipeline(&["a", "b", "c"]);
        let ids = vec!["a".to_string(), "c".to_string()];
        assert!(validate_node_ids(&p, &ids).is_ok());
    }

    #[test]
    fn validate_node_ids_one_missing() {
        let p = make_pipeline(&["a", "b"]);
        let ids = vec!["a".to_string(), "z".to_string()];
        assert!(validate_node_ids(&p, &ids).is_err());
    }

    #[test]
    fn require_some_present() {
        let val = Some(42);
        assert_eq!(*require_some(&val, "missing").unwrap(), 42);
    }

    #[test]
    fn require_some_absent() {
        let val: Option<i32> = None;
        assert!(require_some(&val, "missing").is_err());
    }

    #[test]
    fn require_some_mut_present() {
        let mut val = Some(42);
        *require_some_mut(&mut val, "missing").unwrap() = 99;
        assert_eq!(val, Some(99));
    }

    #[test]
    fn mark_node_dirty_sets_flag() {
        let mut node = Node::new("node_1".try_into().expect("valid fixture ID"), "Node 1");
        node.dirty = false;
        mark_node_dirty(&mut node);
        assert!(node.dirty);
    }
}
