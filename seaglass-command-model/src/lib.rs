#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

//! Framework-agnostic command model for Seaglass frontends.
//!
//! This crate owns command traits, state access abstractions, command history,
//! and pure shortcut resolution. Runtime/file/document-backed commands remain in
//! shell crates or compatibility facades.

#[path = "cli/decision.rs"]
mod cli_decision;
#[path = "model/gateway.rs"]
mod gateway;
pub mod execution;
#[path = "keys/logic.rs"]
pub mod keys;
#[path = "numeric/casts.rs"]
mod numeric_casts;
#[path = "timeline/store.rs"]
mod timeline;

pub mod cli_plan {
    pub use super::cli_decision::*;
}

pub mod history {
    pub use super::timeline::*;
}

pub mod shortcut_logic {
    pub use super::keys::*;
}

pub mod state_access {
    pub use super::gateway::*;
}

pub use gateway::{
    DirectStateAccess, DocumentUndoError, DocumentUndoSupport, PipelineSnapshot, StateAccess,
};

/// Result type for command execution.
pub type CommandResult = Result<(), CommandError>;

/// Error type for command operations.
#[derive(Debug, thiserror::Error)]
pub enum CommandError {
    #[error("Command execution failed: {0}")]
    ExecutionFailed(String),

    #[error("Command undo failed: {0}")]
    UndoFailed(String),

    #[error("Invalid state for command: {0}")]
    InvalidState(String),

    #[error("Command not undoable")]
    NotUndoable,

    #[error("Command merge failed: {0}")]
    MergeFailed(String),
}

/// Native command objects retain thread-safety bounds for desktop shells.
#[cfg(not(target_arch = "wasm32"))]
pub trait CommandObjectBounds: std::fmt::Debug + Send + Sync + std::any::Any {}

#[cfg(not(target_arch = "wasm32"))]
impl<T> CommandObjectBounds for T where T: std::fmt::Debug + Send + Sync + std::any::Any {}

/// WASM command objects avoid unnecessary thread-safety bounds on the browser thread.
#[cfg(target_arch = "wasm32")]
pub trait CommandObjectBounds: std::fmt::Debug + std::any::Any {}

#[cfg(target_arch = "wasm32")]
impl<T> CommandObjectBounds for T where T: std::fmt::Debug + std::any::Any {}

/// Focused downcast capability for compatibility adapters.
pub trait CommandDowncast {
    /// Get the type as Any for downcasting.
    fn command_any(&self) -> &dyn std::any::Any;

    /// Get the type as mutable Any for downcasting.
    fn command_any_mut(&mut self) -> &mut dyn std::any::Any;
}

impl<T> CommandDowncast for T
where
    T: Command + ?Sized,
{
    fn command_any(&self) -> &dyn std::any::Any {
        Command::as_any(self)
    }

    fn command_any_mut(&mut self) -> &mut dyn std::any::Any {
        Command::as_any_mut(self)
    }
}

/// Focused command execution capability.
pub trait CommandExecution {
    /// Execute the command, mutating state through `StateAccess`.
    fn execute_command(&mut self, state: &mut dyn StateAccess) -> CommandResult;
}

impl<T> CommandExecution for T
where
    T: Command + ?Sized,
{
    fn execute_command(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        Command::execute(self, state)
    }
}

/// Focused command undo capability.
pub trait CommandUndo {
    /// Undo this command when command-level undo is supported.
    fn undo_command(&mut self, state: &mut dyn StateAccess) -> CommandResult;
}

impl<T> CommandUndo for T
where
    T: Command + ?Sized,
{
    fn undo_command(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        Command::undo(self, state)
    }
}

/// Focused command metadata capability for history and UI display.
pub trait CommandMetadata {
    /// Description for UI display.
    fn command_description(&self) -> String;

    /// Timestamp captured by the command shell.
    fn command_timestamp(&self) -> chrono::DateTime<chrono::Utc>;

    /// Command-model-owned history action fact.
    fn command_action_kind(&self) -> history::CommandActionKind;

    /// History action type for UI display compatibility.
    fn command_action_type(&self) -> seaglass_ui_model::history::HistoryActionType;
}

impl<T> CommandMetadata for T
where
    T: Command + ?Sized,
{
    fn command_description(&self) -> String {
        Command::description(self)
    }

    fn command_timestamp(&self) -> chrono::DateTime<chrono::Utc> {
        Command::timestamp(self)
    }

    fn command_action_kind(&self) -> history::CommandActionKind {
        history::CommandActionKind::from_ui_action_type(Command::action_type(self))
    }

    fn command_action_type(&self) -> seaglass_ui_model::history::HistoryActionType {
        self.command_action_kind().to_ui_action_type()
    }
}

/// Focused command merge capability.
pub trait CommandMerge {
    /// Whether this command can be merged with the previous command.
    fn can_merge_command(&self, other: &dyn Command) -> bool;

    /// Merge this command with another command.
    fn merge_command(&mut self, other: Box<dyn Command>) -> Result<(), Box<dyn Command>>;
}

impl<T> CommandMerge for T
where
    T: Command + ?Sized,
{
    fn can_merge_command(&self, other: &dyn Command) -> bool {
        Command::can_merge(self, other)
    }

    fn merge_command(&mut self, other: Box<dyn Command>) -> Result<(), Box<dyn Command>> {
        Command::merge(self, other)
    }
}

/// Focused state-modification classification capability.
pub trait CommandStateModification {
    /// Whether this command modifies durable document state.
    fn command_modifies_state(&self) -> bool;
}

impl<T> CommandStateModification for T
where
    T: Command + ?Sized,
{
    fn command_modifies_state(&self) -> bool {
        Command::modifies_state(self)
    }
}

/// Focused affected-entity reporting capability.
pub trait CommandAffectedEntity {
    /// ID of the node affected by this command, if any.
    fn command_affected_node_id(&self) -> Option<String>;
}

impl<T> CommandAffectedEntity for T
where
    T: Command + ?Sized,
{
    fn command_affected_node_id(&self) -> Option<String> {
        Command::affected_node_id(self)
    }
}

/// Object-safe compatibility adapter for command history storage.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fat_trait,
        reason = "published compatibility trait keeps the established object-safe command contract while focused capability traits provide narrow owner interfaces"
    )
)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::defaulting_trait_method,
        reason = "published compatibility defaults preserve legacy undo, merge, metadata, and affected-entity behavior for existing command implementors"
    )
)]
pub trait Command: CommandObjectBounds {
    /// Get the type as Any for downcasting.
    fn as_any(&self) -> &dyn std::any::Any;

    /// Get the type as mutable Any for downcasting.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any;

    /// Execute the command, mutating state through `StateAccess`.
    fn execute(&mut self, state: &mut dyn StateAccess) -> CommandResult;

    /// Legacy undo — default returns NotUndoable.
    fn undo(&mut self, _state: &mut dyn StateAccess) -> CommandResult {
        Err(CommandError::NotUndoable)
    }

    /// Get a description of the command for UI display.
    fn description(&self) -> String;

    /// Whether this command can be merged with the previous command.
    fn can_merge(&self, _other: &dyn Command) -> bool {
        false
    }

    /// Merge this command with another command.
    fn merge(&mut self, other: Box<dyn Command>) -> Result<(), Box<dyn Command>> {
        Err(other)
    }

    /// Whether this command modifies the document state.
    fn modifies_state(&self) -> bool {
        true
    }

    /// Get the timestamp when this command was created.
    fn timestamp(&self) -> chrono::DateTime<chrono::Utc>;

    /// Get the type of action this command represents.
    fn action_type(&self) -> seaglass_ui_model::history::HistoryActionType {
        seaglass_ui_model::history::HistoryActionType::Initial
    }

    /// Get the ID of the node affected by this command, if any.
    fn affected_node_id(&self) -> Option<String> {
        None
    }
}

/// Helper to create a command and add it to history.
pub fn execute_command(
    command: Box<dyn Command>,
    state: &mut dyn StateAccess,
    history: &mut history::CommandHistory,
) -> CommandResult {
    history.execute_command(command, state)
}

#[cfg(test)]
mod tests;
