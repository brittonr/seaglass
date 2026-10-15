//! Command pattern implementation for undo/redo functionality.
//!
//! Imperative shell: re-exports viewmodel commands and provides Radio-based
//! execution helpers. Web-specific commands (theme, layout) live here.

use dioxus_radio::prelude::*;
use seaglass_types::pipeline::Pipeline;

// Re-export DataChannel for external use
pub use crate::models::DataChannel;

// ── Re-export everything from seaglass-viewmodel::commands ──────────────
pub use seaglass_viewmodel::commands::adapter_commands::{BatchCommand, StateChangeCommand};
pub use seaglass_viewmodel::commands::history::{CommandEntry, CommandHistory};
pub use seaglass_viewmodel::commands::node_commands::*;
pub use seaglass_viewmodel::commands::transformation_application_command::*;
pub use seaglass_viewmodel::commands::transformation_commands::*;
pub use seaglass_viewmodel::commands::validation_commands::*;
pub use seaglass_viewmodel::commands::*;

// ── Web-specific modules (theme, layout, etc.) ─────────────────────────
pub mod ui_commands;
pub use ui_commands::UpdateNodePositionFallbackCommand;
#[allow(unused_imports)]
pub use ui_commands::UpdateTransformationOutputModeCommand;

// ── Radio-based execution helpers ───────────────────────────────────────

/// Helper to execute a viewmodel command through Radio state.
///
/// This is the primary entry point for components to run commands.
/// Wraps the Radio in a StateAccess adapter and delegates to
/// the viewmodel's CommandHistory.
pub fn execute_command(
    command: Box<dyn Command>,
    radio: &mut Radio<Pipeline, DataChannel>,
    history: &mut Radio<CommandHistory, DataChannel>,
) -> CommandResult {
    crate::adapters::state_access::execute_command_via_radio(command, radio, history)
}

/// Undo the last command through Radio state.
pub fn undo_command(
    radio: &mut Radio<Pipeline, DataChannel>,
    history: &mut Radio<CommandHistory, DataChannel>,
) -> CommandResult {
    crate::adapters::state_access::undo_via_radio(radio, history)
}

/// Redo the last undone command through Radio state.
pub fn redo_command(
    radio: &mut Radio<Pipeline, DataChannel>,
    history: &mut Radio<CommandHistory, DataChannel>,
) -> CommandResult {
    crate::adapters::state_access::redo_via_radio(radio, history)
}
