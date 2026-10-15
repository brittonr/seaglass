//! Command history management for undo/redo.
//!
//! Framework-agnostic undo/redo stack. Accepts `&mut dyn StateAccess`
//! instead of `Radio<Pipeline, DataChannel>`.
//!
//! Undo uses **state snapshots**: before each command executes, the
//! current state is captured through `StateAccess` and stored alongside
//! command-owned history facts. Undo restores the snapshot; redo re-executes
//! the command from the restored state. Individual commands don't need
//! `undo()` methods.

mod document;
mod types;

use super::{Command, CommandExecution, CommandMerge, CommandMetadata, CommandStateModification};
use crate::state_access::{DocumentUndoSupport, StateAccess};

pub use types::{CommandActionKind, CommandEntry, CommandEntryFacts, HistoryState};

/// Maximum number of commands to keep in history.
const MAX_HISTORY_SIZE: usize = seaglass_constants::config_constants::MAX_HISTORY_SIZE;

/// Command history manager.
///
/// Stores executed commands with pre-execution state snapshots.
/// Supports two undo paths:
/// 1. **Snapshot undo** (primary): restores the state token captured before
///    the command executed. Works for all commands automatically.
/// 2. **Document undo** (Automerge): caller passes `&mut dyn DocumentUndoSupport`,
///    which uses Automerge fork_at to restore previous state.
#[derive(Debug)]
pub struct CommandHistory {
    /// Stack of executed commands with snapshots.
    undo_stack: std::collections::VecDeque<types::HistoryEntry>,
    /// Stack of undone commands with snapshots.
    redo_stack: std::collections::VecDeque<types::HistoryEntry>,
    /// Whether we're currently executing a command (to prevent recursion).
    is_executing: bool,
}

impl Default for CommandHistory {
    fn default() -> Self {
        Self::new()
    }
}

impl CommandHistory {
    /// Create a new command history.
    pub fn new() -> Self {
        Self {
            undo_stack: std::collections::VecDeque::with_capacity(MAX_HISTORY_SIZE),
            redo_stack: std::collections::VecDeque::new(),
            is_executing: false,
        }
    }

    /// Get the current state of the history.
    pub fn state(&self) -> HistoryState {
        HistoryState {
            can_undo: !self.undo_stack.is_empty(),
            can_redo: !self.redo_stack.is_empty(),
            undo_description: self.undo_stack.back().map(|h| h.facts.description.clone()),
            redo_description: self.redo_stack.back().map(|h| h.facts.description.clone()),
            history_size: self.undo_stack.len(),
            current_index: self.undo_stack.len(),
        }
    }

    /// Execute a command and add it to history.
    ///
    /// If `doc_undo` is provided, saves an Automerge checkpoint before
    /// executing. This enables document-level undo via `undo_doc()`.
    pub fn execute_command_with_doc(
        &mut self,
        command: Box<dyn Command>,
        state: &mut dyn StateAccess,
        doc_undo: &mut dyn DocumentUndoSupport,
    ) -> super::CommandResult {
        doc_undo
            .checkpoint(&CommandMetadata::command_description(command.as_ref()))
            .map_err(|error| super::CommandError::UndoFailed(error.to_string()))?;
        self.execute_command(command, state)
    }

    /// Execute a command and add it to history.
    ///
    /// Captures current state before executing so that `undo()` can restore it
    /// without requiring per-command undo logic.
    pub fn execute_command(
        &mut self,
        mut command: Box<dyn Command>,
        state: &mut dyn StateAccess,
    ) -> super::CommandResult {
        if self.is_executing {
            return Err(super::CommandError::InvalidState(
                "Cannot execute command while another is executing".to_string(),
            ));
        }

        // Snapshot BEFORE executing so undo can restore it.
        let snapshot = state.capture_snapshot();

        self.is_executing = true;
        let result = CommandExecution::execute_command(command.as_mut(), state);
        self.is_executing = false;

        if result.is_err() {
            state.restore_snapshot(&snapshot);
            return result;
        }

        if CommandStateModification::command_modifies_state(command.as_ref()) {
            // Try to merge with the last command.
            // On merge the *original* snapshot from the first command is kept
            // (it represents the state before the entire merged sequence).
            if let Some(last) = self.undo_stack.back_mut() {
                if CommandMerge::can_merge_command(last.command.as_ref(), command.as_ref()) {
                    match CommandMerge::merge_command(last.command.as_mut(), command) {
                        Ok(()) => {
                            last.facts = CommandEntryFacts::new(last.command.as_ref());
                            // snapshot stays from the first command — correct
                            return Ok(());
                        }
                        Err(cmd) => command = cmd,
                    }
                }
            }

            let facts = CommandEntryFacts::new(command.as_ref());

            self.undo_stack.push_back(types::HistoryEntry {
                command,
                facts,
                snapshot,
            });

            // New command invalidates the redo future
            self.redo_stack.clear();

            if self.undo_stack.len() > MAX_HISTORY_SIZE {
                self.undo_stack.pop_front();
            }
        }

        result
    }

    /// Undo the last command by restoring its pre-execution snapshot.
    pub fn undo(&mut self, state: &mut dyn StateAccess) -> super::CommandResult {
        if self.is_executing {
            return Err(super::CommandError::InvalidState(
                "Cannot undo while command is executing".to_string(),
            ));
        }

        let hist = self
            .undo_stack
            .pop_back()
            .ok_or(super::CommandError::InvalidState(
                "Nothing to undo".to_string(),
            ))?;

        // Restore state to the snapshot from before this command ran.
        state.restore_snapshot(&hist.snapshot);
        self.redo_stack.push_back(hist);
        Ok(())
    }

    /// Redo the last undone command by re-executing it.
    pub fn redo(&mut self, state: &mut dyn StateAccess) -> super::CommandResult {
        if self.is_executing {
            return Err(super::CommandError::InvalidState(
                "Cannot redo while command is executing".to_string(),
            ));
        }

        let mut hist = self
            .redo_stack
            .pop_back()
            .ok_or(super::CommandError::InvalidState(
                "Nothing to redo".to_string(),
            ))?;

        // Snapshot current state so this redo itself becomes undoable.
        hist.snapshot = state.capture_snapshot();

        self.is_executing = true;
        let result = CommandExecution::execute_command(hist.command.as_mut(), state);
        self.is_executing = false;

        if result.is_ok() {
            self.undo_stack.push_back(hist);
        } else {
            // Restore state — the redo command failed
            state.restore_snapshot(&hist.snapshot);
            self.redo_stack.push_back(hist);
        }

        result
    }

    /// Clear all history.
    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }

    /// Get descriptions of recent commands for UI display.
    pub fn recent_commands(&self, count: u64) -> Vec<String> {
        let count = crate::numeric_casts::bounded_u64_to_usize(count, self.undo_stack.len());
        self.undo_stack
            .iter()
            .rev()
            .take(count)
            .map(|h| h.facts.description.clone())
            .collect()
    }

    /// Get timeline view of all commands.
    pub fn get_timeline(&self) -> Vec<CommandEntry> {
        self.undo_stack
            .iter()
            .map(|h| h.facts.to_compat_entry())
            .collect()
    }

    /// Jump to specific position in history.
    pub fn jump_to_position(
        &mut self,
        target_position: u64,
        state: &mut dyn StateAccess,
    ) -> super::CommandResult {
        let current_pos =
            crate::numeric_casts::usize_to_u64(self.undo_stack.len(), "undo stack length");

        if target_position == current_pos {
            return Ok(());
        }

        let total_history_len = self
            .undo_stack
            .len()
            .checked_add(self.redo_stack.len())
            .ok_or_else(|| {
                super::CommandError::InvalidState("History length overflow".to_string())
            })?;
        let total_positions =
            crate::numeric_casts::usize_to_u64(total_history_len, "history position count");
        if target_position > total_positions {
            return Err(super::CommandError::InvalidState(
                "Target position out of range".to_string(),
            ));
        }

        while crate::numeric_casts::usize_to_u64(self.undo_stack.len(), "undo stack length")
            > target_position
        {
            self.undo(state)?;
        }

        while crate::numeric_casts::usize_to_u64(self.undo_stack.len(), "undo stack length")
            < target_position
        {
            self.redo(state)?;
        }

        Ok(())
    }
}
