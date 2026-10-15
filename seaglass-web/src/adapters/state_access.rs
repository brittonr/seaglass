//! RadioStateAccess adapter: bridges dioxus-radio to viewmodel StateAccess.
//!
//! Imperative shell: wraps a Radio write guard to satisfy the StateAccess trait.

use crate::models::DataChannel;
use dioxus_radio::prelude::*;
use seaglass_types::pipeline::Pipeline;
use seaglass_viewmodel::state_access::StateAccess;

/// Adapter that wraps a mutable Pipeline reference obtained from a Radio write guard.
///
/// Created transiently — get a write guard from Radio, build a RadioStateAccess,
/// pass it to a command, then the guard drops and Radio broadcasts.
pub struct RadioStateAccess<'a> {
    pipeline: &'a mut Pipeline,
}

impl<'a> RadioStateAccess<'a> {
    /// Create a new adapter from a mutable Pipeline reference.
    pub fn new(pipeline: &'a mut Pipeline) -> Self {
        Self { pipeline }
    }
}

impl StateAccess for RadioStateAccess<'_> {
    fn read(&self) -> &Pipeline {
        self.pipeline
    }

    fn write(&mut self) -> &mut Pipeline {
        self.pipeline
    }
}

/// Execute a viewmodel command through a Radio-backed pipeline.
///
/// Acquires the Radio write guard, wraps it as StateAccess, and delegates
/// to the viewmodel's CommandHistory. Conditionally persists the pipeline on success when autosave is explicitly enabled by the shell policy.
pub fn execute_command_via_radio(
    command: Box<dyn seaglass_viewmodel::commands::Command>,
    radio: &mut Radio<Pipeline, DataChannel>,
    history_radio: &mut Radio<seaglass_viewmodel::commands::history::CommandHistory, DataChannel>,
) -> seaglass_viewmodel::commands::CommandResult {
    let result = {
        let mut history = history_radio.write_silently();
        let mut guard = radio.write();
        let mut adapter = RadioStateAccess::new(&mut guard);
        history.execute_command(command, &mut adapter)
    };
    if result.is_ok() {
        crate::services::document_persistence::save_pipeline_document(&radio.read());
    }
    result
}

/// Undo via Radio-backed pipeline.
pub fn undo_via_radio(
    radio: &mut Radio<Pipeline, DataChannel>,
    history_radio: &mut Radio<seaglass_viewmodel::commands::history::CommandHistory, DataChannel>,
) -> seaglass_viewmodel::commands::CommandResult {
    let result = {
        let mut history = history_radio.write_silently();
        let mut guard = radio.write();
        let mut adapter = RadioStateAccess::new(&mut guard);
        history.undo(&mut adapter)
    };
    if result.is_ok() {
        crate::services::document_persistence::save_pipeline_document(&radio.read());
    }
    result
}

/// Redo via Radio-backed pipeline.
pub fn redo_via_radio(
    radio: &mut Radio<Pipeline, DataChannel>,
    history_radio: &mut Radio<seaglass_viewmodel::commands::history::CommandHistory, DataChannel>,
) -> seaglass_viewmodel::commands::CommandResult {
    let result = {
        let mut history = history_radio.write_silently();
        let mut guard = radio.write();
        let mut adapter = RadioStateAccess::new(&mut guard);
        history.redo(&mut adapter)
    };
    if result.is_ok() {
        crate::services::document_persistence::save_pipeline_document(&radio.read());
    }
    result
}
