//! Commands for validation-related operations
//!
//! Imperative shell: validation rule add, remove, and update commands.

use super::{CommandError, CommandResult};

use crate::numeric_casts::usize_to_u64;
use crate::state_access::StateAccess;
use crate::{impl_command, with_node_mut};
use chrono::{DateTime, Utc};

use seaglass_types::pipeline::Node;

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

/// Command to add a validation to a node
pub struct AddValidationCommand {
    node_id: String,
    validation: seaglass_types::pipeline::Validation,
    created_at: DateTime<Utc>,
}

impl AddValidationCommand {
    pub fn new_at(
        node_id: String,
        validation: seaglass_types::pipeline::Validation,
        created_at: DateTime<Utc>,
    ) -> Self {
        Self {
            node_id,
            validation,
            created_at,
        }
    }

    fn execute_impl(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        let pipeline = state.write();

        with_node_mut!(pipeline, &self.node_id, |node: &mut Node| {
            self.validation.index = node.validations.len() as u32;
            node.validations.push(self.validation.clone());
            Ok(())
        })?;

        Ok(())
    }
}

impl_command!(AddValidationCommand, "Add Validation");

/// Command to delete a validation from a node
pub struct DeleteValidationCommand {
    node_id: String,
    index: u64,
    created_at: DateTime<Utc>,
}

impl DeleteValidationCommand {
    pub fn new_at(node_id: String, index: u64, created_at: DateTime<Utc>) -> Self {
        Self {
            node_id,
            index,
            created_at,
        }
    }

    fn execute_impl(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        let node_id = self.node_id.clone();

        {
            let pipeline = state.write();

            with_node_mut!(pipeline, &self.node_id, |node: &mut Node| {
                let validation_count = usize_to_u64(node.validations.len(), "validation count");
                if self.index >= validation_count {
                    return Err(CommandError::InvalidState(format!(
                        "Invalid validation index: {} (total validations: {})",
                        self.index,
                        node.validations.len()
                    )));
                }
                let validation_index = checked_index(self.index, "Validation")?;

                node.validations.remove(validation_index);

                for (i, validation) in node.validations.iter_mut().enumerate() {
                    validation.index = i as u32;
                }

                node.dirty = true;
                Ok(())
            })?;
        }

        // Force top-level state change for dioxus-radio detection
        {
            let pipeline = state.write();
            if let Some(node_idx) = pipeline.pipeline.iter().position(|n| n.id == node_id) {
                let mut node = pipeline.pipeline[node_idx].clone();
                node.dirty = true;
                pipeline.pipeline.remove(node_idx);
                pipeline.pipeline.insert(node_idx, node);
            }
        }

        Ok(())
    }
}

impl_command!(DeleteValidationCommand, "Delete Validation");

/// Command to toggle validation enabled state
pub struct ToggleValidationCommand {
    node_id: String,
    index: u64,
    created_at: DateTime<Utc>,
}

impl ToggleValidationCommand {
    pub fn new_at(node_id: String, index: u64, created_at: DateTime<Utc>) -> Self {
        Self {
            node_id,
            index,
            created_at,
        }
    }

    fn execute_impl(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        let pipeline = state.write();

        with_node_mut!(pipeline, &self.node_id, |node: &mut Node| {
            let validation_count = usize_to_u64(node.validations.len(), "validation count");
            if self.index >= validation_count {
                return Err(CommandError::InvalidState(
                    "Invalid validation index".to_string(),
                ));
            }
            let validation_index = checked_index(self.index, "Validation")?;

            node.validations[validation_index].enabled =
                !node.validations[validation_index].enabled;
            Ok(())
        })?;

        Ok(())
    }
}

impl_command!(ToggleValidationCommand, "Toggle Validation");

/// Command to reorder validations
pub struct ReorderValidationsCommand {
    node_id: String,
    new_order: Vec<u64>,
    created_at: DateTime<Utc>,
}

impl ReorderValidationsCommand {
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
            if self.new_order.len() != node.validations.len() {
                return Err(CommandError::InvalidState(
                    "Invalid order length".to_string(),
                ));
            }

            let validation_count = usize_to_u64(node.validations.len(), "validation count");
            let mut new_validations = Vec::with_capacity(node.validations.len());
            for &index in &self.new_order {
                if index >= validation_count {
                    return Err(CommandError::InvalidState(
                        "Invalid validation index".to_string(),
                    ));
                }
                let index = checked_index(index, "Validation")?;
                new_validations.push(node.validations[index].clone());
            }

            for (i, validation) in new_validations.iter_mut().enumerate() {
                validation.index = i as u32;
            }

            node.validations = new_validations;
            Ok(())
        })?;

        Ok(())
    }
}

impl_command!(ReorderValidationsCommand, "Reorder Validations");

/// Command to update a validation
pub struct UpdateValidationCommand {
    node_id: String,
    index: u64,
    new_validation: seaglass_types::pipeline::Validation,
    created_at: DateTime<Utc>,
}

impl UpdateValidationCommand {
    pub fn new_at(
        node_id: String,
        index: u64,
        new_validation: seaglass_types::pipeline::Validation,
        created_at: DateTime<Utc>,
    ) -> Self {
        Self {
            node_id,
            index,
            new_validation,
            created_at,
        }
    }

    fn execute_impl(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        let pipeline = state.write();

        with_node_mut!(pipeline, &self.node_id, |node: &mut Node| {
            let validation_count = usize_to_u64(node.validations.len(), "validation count");
            if self.index >= validation_count {
                return Err(CommandError::InvalidState(
                    "Invalid validation index".to_string(),
                ));
            }
            let validation_index = checked_index(self.index, "Validation")?;

            self.new_validation.index = checked_u32_index(self.index, "Validation")?;
            node.validations[validation_index] = self.new_validation.clone();
            Ok(())
        })?;

        Ok(())
    }
}

impl_command!(UpdateValidationCommand, "Update Validation");
