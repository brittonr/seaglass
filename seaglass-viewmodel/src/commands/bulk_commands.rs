//! Commands for bulk operations on multiple nodes
//!
//! Imperative shell: bulk state mutations for multi-node operations.

use super::{Command, CommandError, CommandResult};
use crate::state_access::StateAccess;

use chrono::{DateTime, Utc};

use seaglass_types::pipeline::Transformation;

/// Command to delete multiple nodes at once
#[derive(Debug)]
pub struct DeleteMultipleNodesCommand {
    node_ids: Vec<String>,
    created_at: DateTime<Utc>,
}

impl DeleteMultipleNodesCommand {
    pub fn new_at(node_ids: Vec<String>, created_at: DateTime<Utc>) -> Self {
        Self {
            node_ids,
            created_at,
        }
    }

    fn execute_impl(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        if self.node_ids.is_empty() {
            return Err(CommandError::InvalidState("No nodes to delete".to_string()));
        }

        let pipeline = state.write();

        let mut has_matching_node = false;
        // Delete from end to beginning to preserve indices
        let mut indices: Vec<usize> = self
            .node_ids
            .iter()
            .filter_map(|id| pipeline.pipeline.iter().position(|n| n.id == *id))
            .collect();
        indices.sort_unstable_by(|a, b| b.cmp(a));

        for index in indices {
            pipeline.pipeline.remove(index);
            has_matching_node = true;
        }

        if !has_matching_node {
            return Err(CommandError::InvalidState(
                "No matching nodes found".to_string(),
            ));
        }

        // Clear selection if selected node was deleted
        if let Some(selected_id) = &pipeline.selected_node_id {
            if self.node_ids.contains(selected_id) {
                pipeline.selected_node_id = None;
            }
        }

        Ok(())
    }

    fn description(&self) -> String {
        format!("Delete {} nodes", self.node_ids.len())
    }
}

impl Command for DeleteMultipleNodesCommand {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn description(&self) -> String {
        self.description()
    }

    fn execute(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        self.execute_impl(state)
    }

    fn timestamp(&self) -> DateTime<Utc> {
        self.created_at
    }
}

/// Command to add the same transformation to multiple nodes
#[derive(Debug)]
pub struct AddTransformationToMultipleNodesCommand {
    node_ids: Vec<String>,
    transformation: Transformation,
    created_at: DateTime<Utc>,
}

impl AddTransformationToMultipleNodesCommand {
    pub fn new_at(
        node_ids: Vec<String>,
        transformation: Transformation,
        created_at: DateTime<Utc>,
    ) -> Self {
        Self {
            node_ids,
            transformation,
            created_at,
        }
    }

    fn execute_impl(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        if self.node_ids.is_empty() {
            return Err(CommandError::InvalidState("No nodes specified".to_string()));
        }

        let pipeline = state.write();
        let mut has_updated_node = false;

        for id in &self.node_ids {
            if let Some(node) = pipeline.pipeline.iter_mut().find(|n| n.id == *id) {
                let mut new_transform = self.transformation.clone();
                new_transform.index = node.transformations.len() as u32;
                node.transformations.push(new_transform);
                node.dirty = true;
                has_updated_node = true;
            }
        }

        if !has_updated_node {
            return Err(CommandError::InvalidState(
                "No matching nodes found".to_string(),
            ));
        }

        Ok(())
    }

    fn description(&self) -> String {
        format!(
            "Add {} to {} nodes",
            self.transformation.type_name,
            self.node_ids.len()
        )
    }
}

impl Command for AddTransformationToMultipleNodesCommand {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn description(&self) -> String {
        self.description()
    }

    fn execute(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        self.execute_impl(state)
    }

    fn timestamp(&self) -> DateTime<Utc> {
        self.created_at
    }
}

/// Command to clear all transformations from multiple nodes
#[derive(Debug)]
pub struct ClearTransformationsFromNodesCommand {
    node_ids: Vec<String>,
    created_at: DateTime<Utc>,
}

impl ClearTransformationsFromNodesCommand {
    pub fn new_at(node_ids: Vec<String>, created_at: DateTime<Utc>) -> Self {
        Self {
            node_ids,
            created_at,
        }
    }

    fn execute_impl(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        if self.node_ids.is_empty() {
            return Err(CommandError::InvalidState("No nodes specified".to_string()));
        }

        let pipeline = state.write();
        let mut has_cleared_transformations = false;

        for id in &self.node_ids {
            if let Some(node) = pipeline.pipeline.iter_mut().find(|n| n.id == *id) {
                if !node.transformations.is_empty() {
                    node.transformations.clear();
                    node.dirty = true;
                    has_cleared_transformations = true;
                }
            }
        }

        if !has_cleared_transformations {
            return Err(CommandError::InvalidState(
                "No transformations to clear".to_string(),
            ));
        }

        Ok(())
    }

    fn description(&self) -> String {
        format!("Clear transformations from {} nodes", self.node_ids.len())
    }
}

impl Command for ClearTransformationsFromNodesCommand {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn description(&self) -> String {
        self.description()
    }

    fn execute(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        self.execute_impl(state)
    }

    fn timestamp(&self) -> DateTime<Utc> {
        self.created_at
    }
}
