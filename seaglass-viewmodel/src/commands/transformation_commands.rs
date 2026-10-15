//! Commands for transformation operations
//!
//! Imperative shell: transformation add, remove, and reorder commands.

use super::{utils, CommandError, CommandResult};

use crate::numeric_casts::usize_to_u64;
use crate::state_access::StateAccess;
use crate::{impl_command, with_node_mut};
use chrono::{DateTime, Utc};

use seaglass_types::pipeline::{Node, Transformation};

fn checked_index(index: u64, item_type: &str) -> Result<usize, CommandError> {
    usize::try_from(index).map_err(|_| {
        CommandError::InvalidState(format!(
            "{item_type} index {index} does not fit platform usize"
        ))
    })
}

fn checked_u32_index(index: u64, item_type: &str) -> Result<u32, CommandError> {
    u32::try_from(index).map_err(|_| {
        CommandError::InvalidState(format!("{item_type} index {index} does not fit u32"))
    })
}

// Use web_time for WASM compatibility
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;
#[cfg(target_arch = "wasm32")]
use web_time::Instant;

/// Command to add a transformation to a node
pub struct AddTransformationCommand {
    node_id: String,
    transformation: Transformation,
    created_at: DateTime<Utc>,
}

impl AddTransformationCommand {
    pub fn new_at(
        node_id: String,
        transformation: Transformation,
        created_at: DateTime<Utc>,
    ) -> Self {
        Self {
            node_id,
            transformation,
            created_at,
        }
    }

    fn execute_impl(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        let pipeline = state.write();

        with_node_mut!(pipeline, &self.node_id, |node: &mut Node| {
            self.transformation.index = node.transformations.len() as u32;
            node.transformations.push(self.transformation.clone());
            Ok(())
        })?;

        Ok(())
    }
}

impl std::fmt::Debug for AddTransformationCommand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AddTransformationCommand").finish()
    }
}

impl super::Command for AddTransformationCommand {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn description(&self) -> String {
        "Add Transformation".to_string()
    }

    fn execute(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        self.execute_impl(state)
    }

    fn timestamp(&self) -> DateTime<Utc> {
        self.created_at
    }

    fn action_type(&self) -> seaglass_ui_model::history::HistoryActionType {
        seaglass_ui_model::history::HistoryActionType::TransformationAdded
    }

    fn affected_node_id(&self) -> Option<String> {
        Some(self.node_id.clone())
    }
}

/// Command to delete a transformation
pub struct DeleteTransformationCommand {
    node_id: String,
    transformation_index: u64,
    created_at: DateTime<Utc>,
}

impl DeleteTransformationCommand {
    pub fn new_at(node_id: String, transformation_index: u64, created_at: DateTime<Utc>) -> Self {
        Self {
            node_id,
            transformation_index,
            created_at,
        }
    }

    fn execute_impl(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        let pipeline = state.write();

        with_node_mut!(pipeline, &self.node_id, |node: &mut Node| {
            utils::validate_index(utils::IndexBounds {
                index: self.transformation_index,
                len: usize_to_u64(node.transformations.len(), "transformation count"),
                item_type: "Transformation",
            })?;
            let transformation_index = checked_index(self.transformation_index, "Transformation")?;

            node.transformations.remove(transformation_index);

            for (i, t) in node.transformations.iter_mut().enumerate() {
                t.index = i as u32;
            }
            Ok(())
        })?;

        Ok(())
    }
}

impl_command!(DeleteTransformationCommand, "Delete Transformation");

/// Command to update a transformation
pub struct UpdateTransformationCommand {
    node_id: String,
    transformation_index: u64,
    new_transformation: Transformation,
    /// Timestamp for merge window (merges within 500ms)
    timestamp: Instant,
    created_at: DateTime<Utc>,
}

impl UpdateTransformationCommand {
    pub fn new_at(
        node_id: String,
        transformation_index: u64,
        new_transformation: Transformation,
        now: Instant,
        created_at: DateTime<Utc>,
    ) -> Self {
        Self {
            node_id,
            transformation_index,
            new_transformation,
            timestamp: now,
            created_at,
        }
    }

    fn execute_impl(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        let pipeline = state.write();

        with_node_mut!(pipeline, &self.node_id, |node: &mut Node| {
            utils::validate_index(utils::IndexBounds {
                index: self.transformation_index,
                len: usize_to_u64(node.transformations.len(), "transformation count"),
                item_type: "Transformation",
            })?;
            let transformation_index = checked_index(self.transformation_index, "Transformation")?;

            self.new_transformation.index =
                checked_u32_index(self.transformation_index, "Transformation")?;
            node.transformations[transformation_index] = self.new_transformation.clone();
            Ok(())
        })?;

        Ok(())
    }

    fn can_merge_impl(&self, other: &dyn super::Command) -> bool {
        if let Some(other_cmd) = other.as_any().downcast_ref::<UpdateTransformationCommand>() {
            self.node_id == other_cmd.node_id
                && self.transformation_index == other_cmd.transformation_index
                && self.timestamp.elapsed().as_millis() < 500
                && self.new_transformation.type_name == other_cmd.new_transformation.type_name
        } else {
            false
        }
    }

    fn merge_impl(
        &mut self,
        mut other: Box<dyn super::Command>,
    ) -> Result<(), Box<dyn super::Command>> {
        if let Some(other_cmd) = other
            .as_any_mut()
            .downcast_mut::<UpdateTransformationCommand>()
        {
            self.new_transformation = other_cmd.new_transformation.clone();
            self.timestamp = other_cmd.timestamp;
            Ok(())
        } else {
            Err(other)
        }
    }
}

impl_command!(UpdateTransformationCommand, "Update Transformation", merge);

/// Command to reorder transformations
pub struct ReorderTransformationsCommand {
    node_id: String,
    new_order: Vec<u64>,
    created_at: DateTime<Utc>,
}

impl ReorderTransformationsCommand {
    pub fn new_at(node_id: String, new_order: Vec<u64>, created_at: DateTime<Utc>) -> Self {
        Self {
            node_id,
            new_order,
            created_at,
        }
    }

    fn execute_impl(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        let pipeline = state.write();

        with_node_mut!(pipeline, &self.node_id, |node: &mut Node| {
            if self.new_order.len() != node.transformations.len() {
                return Err(CommandError::InvalidState(
                    "Invalid reorder indices".to_string(),
                ));
            }

            let mut new_transformations = Vec::with_capacity(node.transformations.len());
            for &index in &self.new_order {
                utils::validate_index(utils::IndexBounds {
                    index,
                    len: usize_to_u64(node.transformations.len(), "transformation count"),
                    item_type: "Reorder",
                })?;
                let index = checked_index(index, "Reorder")?;
                let mut t = node.transformations[index].clone();
                t.index = new_transformations.len() as u32;
                new_transformations.push(t);
            }

            node.transformations = new_transformations;
            Ok(())
        })?;

        Ok(())
    }
}

impl_command!(ReorderTransformationsCommand, "Reorder Transformations");

/// Command to toggle transformation enabled state
pub struct ToggleTransformationCommand {
    node_id: String,
    transformation_index: u64,
    created_at: DateTime<Utc>,
}

impl ToggleTransformationCommand {
    pub fn new_at(node_id: String, transformation_index: u64, created_at: DateTime<Utc>) -> Self {
        Self {
            node_id,
            transformation_index,
            created_at,
        }
    }

    fn execute_impl(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        let pipeline = state.write();

        with_node_mut!(pipeline, &self.node_id, |node: &mut Node| {
            utils::validate_index(utils::IndexBounds {
                index: self.transformation_index,
                len: usize_to_u64(node.transformations.len(), "transformation count"),
                item_type: "Transformation",
            })?;
            let transformation_index = checked_index(self.transformation_index, "Transformation")?;

            let transformation = &mut node.transformations[transformation_index];
            transformation.enabled = !transformation.enabled;
            Ok(())
        })?;

        Ok(())
    }
}

impl_command!(ToggleTransformationCommand, "Toggle Transformation");
