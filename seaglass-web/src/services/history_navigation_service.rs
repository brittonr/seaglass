//! Imperative shell: history navigation operations.
//! Extracts undo/redo/jump logic from command/history/panel.rs event handlers.

use crate::commands::{redo_command, undo_command, CommandHistory};
use crate::models::DataChannel;
use dioxus_radio::prelude::Radio;
use seaglass_types::pipeline::Pipeline;

/// Undo all commands until no more can be undone.
pub fn undo_all(
    command_history_radio: &mut Radio<CommandHistory, DataChannel>,
    global_radio: &mut Radio<Pipeline, DataChannel>,
) {
    while command_history_radio.read().state().can_undo {
        if undo_command(global_radio, command_history_radio).is_err() {
            break;
        }
    }
}

/// Redo all commands until no more can be redone.
pub fn redo_all(
    command_history_radio: &mut Radio<CommandHistory, DataChannel>,
    global_radio: &mut Radio<Pipeline, DataChannel>,
) {
    while command_history_radio.read().state().can_redo {
        if redo_command(global_radio, command_history_radio).is_err() {
            break;
        }
    }
}

/// Jump to a specific position in command history.
pub fn jump_to_position(
    index: u64,
    command_history_radio: &mut Radio<CommandHistory, DataChannel>,
    global_radio: &mut Radio<Pipeline, DataChannel>,
) {
    let mut history_guard = command_history_radio.write_silently();
    let mut pipeline_guard = global_radio.write();
    let mut adapter = crate::adapters::RadioStateAccess::new(&mut pipeline_guard);
    if let Err(e) = history_guard.jump_to_position(index, &mut adapter) {
        tracing::error!("Failed to jump to position {}: {}", index, e);
    }
}
