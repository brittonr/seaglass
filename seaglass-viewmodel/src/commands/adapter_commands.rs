//! Adapter commands — closure-based and batch commands.
//!
//! Imperative shell: wraps closures and batched operations as commands.

use super::{Command, CommandError, CommandResult};
use crate::state_access::StateAccess;

use chrono::{DateTime, Utc};

use seaglass_types::pipeline::Pipeline;
use seaglass_ui_model::history::HistoryActionType;
use std::fmt::Debug;

/// Execute-only command wrapping a closure (native, Send+Sync).
#[cfg(not(target_arch = "wasm32"))]
pub struct StateChangeCommand {
    description: String,
    action_type: HistoryActionType,
    affected_node_id: Option<String>,
    timestamp: DateTime<Utc>,
    apply_fn: Option<Box<dyn FnOnce(&mut Pipeline) + Send + Sync>>,
}

#[cfg(not(target_arch = "wasm32"))]
impl StateChangeCommand {
    pub fn new_at<F>(
        description: String,
        action_type: HistoryActionType,
        affected_node_id: Option<String>,
        timestamp: DateTime<Utc>,
        apply_fn: F,
    ) -> Self
    where
        F: FnOnce(&mut Pipeline) + Send + Sync + 'static,
    {
        Self {
            description,
            action_type,
            affected_node_id,
            timestamp,
            apply_fn: Some(Box::new(apply_fn)),
        }
    }

    /// Create from a before/after snapshot pair.
    pub fn from_snapshots_at(
        description: String,
        action_type: HistoryActionType,
        affected_node_id: Option<String>,
        timestamp: DateTime<Utc>,
        after: Pipeline,
    ) -> Self {
        Self {
            description,
            action_type,
            affected_node_id,
            timestamp,
            apply_fn: Some(Box::new(move |pipeline: &mut Pipeline| {
                *pipeline = after;
            })),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Debug for StateChangeCommand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StateChangeCommand")
            .field("description", &self.description)
            .field("action_type", &self.action_type)
            .field("affected_node_id", &self.affected_node_id)
            .finish_non_exhaustive()
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Command for StateChangeCommand {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn execute(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        if let Some(apply_fn) = self.apply_fn.take() {
            let pipeline = state.write();
            apply_fn(pipeline);
            Ok(())
        } else {
            Err(CommandError::ExecutionFailed(
                "Command already executed (closure consumed)".to_string(),
            ))
        }
    }

    fn description(&self) -> String {
        self.description.clone()
    }

    fn timestamp(&self) -> DateTime<Utc> {
        self.timestamp
    }

    fn action_type(&self) -> HistoryActionType {
        self.action_type.clone()
    }

    fn affected_node_id(&self) -> Option<String> {
        self.affected_node_id.clone()
    }
}

/// Groups multiple commands as one (for batch operations)
#[derive(Debug)]
pub struct BatchCommand {
    commands: Vec<Box<dyn Command>>,
    description: String,
    timestamp: DateTime<Utc>,
}

impl BatchCommand {
    pub fn new_at(
        description: String,
        commands: Vec<Box<dyn Command>>,
        timestamp: DateTime<Utc>,
    ) -> Self {
        Self {
            commands,
            description,
            timestamp,
        }
    }

    /// Add a command to the batch
    pub fn add_command(&mut self, command: Box<dyn Command>) {
        self.commands.push(command);
    }
}

impl Command for BatchCommand {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn execute(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        for (i, command) in self.commands.iter_mut().enumerate() {
            command.execute(state).map_err(|e| {
                CommandError::ExecutionFailed(format!(
                    "Batch command failed at step {}: {}",
                    i.saturating_add(1),
                    e
                ))
            })?;
        }
        Ok(())
    }

    fn description(&self) -> String {
        self.description.clone()
    }

    fn timestamp(&self) -> DateTime<Utc> {
        self.timestamp
    }

    fn action_type(&self) -> HistoryActionType {
        self.commands
            .first()
            .map(|cmd| cmd.action_type())
            .unwrap_or(HistoryActionType::Initial)
    }

    fn affected_node_id(&self) -> Option<String> {
        self.commands.iter().find_map(|cmd| cmd.affected_node_id())
    }
}

// WASM version of StateChangeCommand without Send+Sync
#[cfg(target_arch = "wasm32")]
pub struct StateChangeCommand {
    description: String,
    action_type: HistoryActionType,
    affected_node_id: Option<String>,
    timestamp: DateTime<Utc>,
    apply_fn: Option<Box<dyn FnOnce(&mut Pipeline)>>,
}

#[cfg(target_arch = "wasm32")]
impl StateChangeCommand {
    pub fn new_at<F>(
        description: String,
        action_type: HistoryActionType,
        affected_node_id: Option<String>,
        timestamp: DateTime<Utc>,
        apply_fn: F,
    ) -> Self
    where
        F: FnOnce(&mut Pipeline) + 'static,
    {
        Self {
            description,
            action_type,
            affected_node_id,
            timestamp,
            apply_fn: Some(Box::new(apply_fn)),
        }
    }
}

#[cfg(target_arch = "wasm32")]
impl Command for StateChangeCommand {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn execute(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        if let Some(apply_fn) = self.apply_fn.take() {
            let pipeline = state.write();
            apply_fn(pipeline);
            Ok(())
        } else {
            Err(CommandError::ExecutionFailed(
                "Command already executed (closure consumed)".to_string(),
            ))
        }
    }

    fn description(&self) -> String {
        self.description.clone()
    }

    fn timestamp(&self) -> DateTime<Utc> {
        self.timestamp
    }

    fn action_type(&self) -> HistoryActionType {
        self.action_type.clone()
    }

    fn affected_node_id(&self) -> Option<String> {
        self.affected_node_id.clone()
    }
}

#[cfg(target_arch = "wasm32")]
impl Debug for StateChangeCommand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StateChangeCommand")
            .field("description", &self.description)
            .field("action_type", &self.action_type)
            .field("affected_node_id", &self.affected_node_id)
            .finish_non_exhaustive()
    }
}
