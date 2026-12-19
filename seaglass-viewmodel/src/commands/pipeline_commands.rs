//! Commands for pipeline-level operations
//!
//! Imperative shell: pipeline-level state mutations and configuration changes.

use super::{Command, CommandResult};
use crate::impl_command;
use crate::state_access::StateAccess;

use chrono::{DateTime, Utc};

use seaglass_dataframe_model::shared_df::SharedDataFrame;
use seaglass_types::pipeline::Pipeline;

/// Command to clear the entire pipeline
pub struct ClearPipelineCommand {
    created_at: DateTime<Utc>,
}

impl ClearPipelineCommand {
    pub fn new_at(created_at: DateTime<Utc>) -> Self {
        Self { created_at }
    }

    fn execute_impl(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        let pipeline = state.write();
        pipeline.pipeline.clear();
        Ok(())
    }
}

impl_command!(ClearPipelineCommand, "Clear Pipeline");

/// Command to load a pipeline from data
pub struct LoadPipelineCommand {
    new_pipeline: Pipeline,
    created_at: DateTime<Utc>,
}

impl LoadPipelineCommand {
    pub fn new_at(new_pipeline: Pipeline, created_at: DateTime<Utc>) -> Self {
        Self {
            new_pipeline,
            created_at,
        }
    }

    fn execute_impl(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        let pipeline = state.write();
        *pipeline = self.new_pipeline.clone();
        Ok(())
    }
}

impl_command!(LoadPipelineCommand, "Load Pipeline");

/// Command for batch operations (groups multiple commands)
pub struct BatchCommand {
    commands: Vec<Box<dyn Command>>,
    description: String,
    created_at: DateTime<Utc>,
}

impl BatchCommand {
    pub fn new_at(
        commands: Vec<Box<dyn Command>>,
        description: String,
        created_at: DateTime<Utc>,
    ) -> Self {
        Self {
            commands,
            description,
            created_at,
        }
    }

    fn execute_impl(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        for command in &mut self.commands {
            command.execute(state)?;
        }
        Ok(())
    }
}

impl std::fmt::Debug for BatchCommand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BatchCommand")
            .field("description", &self.description)
            .field("commands_count", &self.commands.len())
            .finish_non_exhaustive()
    }
}

impl Command for BatchCommand {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn description(&self) -> String {
        self.description.clone()
    }

    fn execute(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        self.execute_impl(state)
    }

    fn timestamp(&self) -> DateTime<Utc> {
        self.created_at
    }
}

/// Command to load sample data into the pipeline
pub struct LoadSampleDataCommand {
    sample_df: SharedDataFrame,
    created_at: DateTime<Utc>,
}

impl LoadSampleDataCommand {
    pub fn new_at(sample_df: SharedDataFrame, created_at: DateTime<Utc>) -> Self {
        Self {
            sample_df,
            created_at,
        }
    }

    fn execute_impl(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        let pipeline = state.write();
        pipeline.original_df = self.sample_df.clone();
        pipeline.file_loaded = true;
        for node in &mut pipeline.pipeline {
            node.dirty = true;
        }
        Ok(())
    }
}

impl_command!(LoadSampleDataCommand, "Load Sample Data");

/// Command to import a file into the pipeline
pub struct ImportFileCommand {
    imported_df: SharedDataFrame,
    filename: String,
    created_at: DateTime<Utc>,
}

impl ImportFileCommand {
    pub fn new_at(
        imported_df: SharedDataFrame,
        filename: String,
        created_at: DateTime<Utc>,
    ) -> Self {
        Self {
            imported_df,
            filename,
            created_at,
        }
    }

    fn execute_impl(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        let pipeline = state.write();
        pipeline.original_df = self.imported_df.clone();
        pipeline.file_loaded = true;
        for node in &mut pipeline.pipeline {
            node.dirty = true;
        }
        Ok(())
    }

    fn description(&self) -> String {
        format!("Import File: {}", self.filename)
    }
}

impl std::fmt::Debug for ImportFileCommand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ImportFileCommand")
            .field("filename", &self.filename)
            .finish_non_exhaustive()
    }
}

impl Command for ImportFileCommand {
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
