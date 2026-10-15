//! UI-related commands that operate on Pipeline state.

use super::{Command, CommandError, CommandResult};
use crate::state_access::StateAccess;
use chrono::{DateTime, Utc};
use seaglass_kernel::editor::Position;
use seaglass_types::pipeline::OutputMode;
use seaglass_ui_model::history::HistoryActionType;

/// Command to update transformation output mode.
pub struct UpdateTransformationOutputModeCommand {
    node_id: String,
    transformation_index: u64,
    new_mode: OutputMode,
    created_at: DateTime<Utc>,
}

impl UpdateTransformationOutputModeCommand {
    pub fn new_at(
        node_id: String,
        transformation_index: u64,
        new_mode: OutputMode,
        created_at: DateTime<Utc>,
    ) -> Self {
        Self {
            node_id,
            transformation_index,
            new_mode,
            created_at,
        }
    }
}

impl std::fmt::Debug for UpdateTransformationOutputModeCommand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UpdateTransformationOutputModeCommand")
            .field("node_id", &self.node_id)
            .field("transformation_index", &self.transformation_index)
            .field("new_mode", &self.new_mode)
            .finish_non_exhaustive()
    }
}

impl Command for UpdateTransformationOutputModeCommand {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn description(&self) -> String {
        match &self.new_mode {
            OutputMode::Replace => "Set output mode to Replace".to_string(),
            OutputMode::NewColumn => "Set output mode to New Column".to_string(),
            OutputMode::CustomColumn(name) => format!("Set output mode to Custom Column: {name}"),
        }
    }

    fn execute(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        let pipeline = state.write();

        let node = pipeline
            .pipeline
            .iter_mut()
            .find(|n| n.id == self.node_id)
            .ok_or_else(|| {
                CommandError::InvalidState(format!("Node {} not found", self.node_id))
            })?;

        let transformation_index = usize::try_from(self.transformation_index).map_err(|_| {
            CommandError::InvalidState(format!(
                "Transformation index {} does not fit platform usize",
                self.transformation_index
            ))
        })?;

        let transformation = node
            .transformations
            .get_mut(transformation_index)
            .ok_or_else(|| {
                CommandError::InvalidState(format!(
                    "Transformation at index {} not found",
                    self.transformation_index
                ))
            })?;

        transformation.output_mode = self.new_mode.clone();
        node.dirty = true;

        Ok(())
    }

    fn action_type(&self) -> HistoryActionType {
        HistoryActionType::TransformationModified
    }

    fn affected_node_id(&self) -> Option<String> {
        Some(self.node_id.clone())
    }

    fn timestamp(&self) -> DateTime<Utc> {
        self.created_at
    }
}

/// Command for updating node position (handles the fallback case in flow.rs).
pub struct UpdateNodePositionFallbackCommand {
    node_index: u64,
    new_position: Position,
    created_at: DateTime<Utc>,
}

impl UpdateNodePositionFallbackCommand {
    pub fn new_at(node_index: u64, new_position: Position, created_at: DateTime<Utc>) -> Self {
        Self {
            node_index,
            new_position,
            created_at,
        }
    }
}

impl std::fmt::Debug for UpdateNodePositionFallbackCommand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UpdateNodePositionFallbackCommand")
            .field("node_index", &self.node_index)
            .field("new_position", &self.new_position)
            .finish_non_exhaustive()
    }
}

impl Command for UpdateNodePositionFallbackCommand {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn description(&self) -> String {
        format!(
            "Move node to ({}, {})",
            self.new_position.x, self.new_position.y
        )
    }

    fn execute(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        let pipeline = state.write();

        let node_index = usize::try_from(self.node_index).map_err(|_| {
            CommandError::InvalidState(format!(
                "Node index {} does not fit platform usize",
                self.node_index
            ))
        })?;

        let node = pipeline.pipeline.get_mut(node_index).ok_or_else(|| {
            CommandError::InvalidState(format!("Node at index {} not found", self.node_index))
        })?;

        node.position = Some(self.new_position);

        Ok(())
    }

    fn action_type(&self) -> HistoryActionType {
        HistoryActionType::NodeMoved
    }

    fn timestamp(&self) -> DateTime<Utc> {
        self.created_at
    }
}
