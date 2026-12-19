//! Imperative shell: file load/save commands that orchestrate I/O and pipeline state mutations.

use crate::commands::{Command, CommandResult};
use crate::state_access::StateAccess;

use chrono::{DateTime, Utc};

use seaglass_dataframe_model::shared_df::{empty_shared_dataframe, SharedDataFrame};
use seaglass_kernel::pipeline::InputSource;
use seaglass_ui_model::history::HistoryActionType;
use serde::{Deserialize, Serialize};
use std::any::Any;

/// Command to load a file into the pipeline
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LoadFileCommand {
    pub file_name: String,
    pub dataframe: SharedDataFrame,
    timestamp: DateTime<Utc>,
}

impl LoadFileCommand {
    pub fn new_at(file_name: String, dataframe: SharedDataFrame, timestamp: DateTime<Utc>) -> Self {
        Self {
            file_name,
            dataframe,
            timestamp,
        }
    }
}

impl Command for LoadFileCommand {
    fn execute(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        let pipeline = state.write();

        pipeline.original_df = self.dataframe.clone();
        pipeline.file_loaded = true;

        for node in &mut pipeline.pipeline {
            if matches!(node.input_source, InputSource::File) {
                node.dirty = true;
                node.input_df = None;
            }
        }

        Ok(())
    }

    fn description(&self) -> String {
        format!("Load file: {}", self.file_name)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn timestamp(&self) -> DateTime<Utc> {
        self.timestamp
    }

    fn action_type(&self) -> HistoryActionType {
        HistoryActionType::DataImported
    }
}

/// Command to import data from a specific format
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ImportDataCommand {
    pub source_type: String,
    pub data: SharedDataFrame,
    pub import_options: ImportOptions,
    timestamp: DateTime<Utc>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ImportOptions {
    pub delimiter: Option<char>,
    pub has_header: bool,
    pub quote_char: Option<char>,
    pub skip_rows: usize,
}

impl ImportDataCommand {
    pub fn new_at(
        source_type: String,
        data: SharedDataFrame,
        import_options: ImportOptions,
        timestamp: DateTime<Utc>,
    ) -> Self {
        Self {
            source_type,
            data,
            import_options,
            timestamp,
        }
    }
}

impl Command for ImportDataCommand {
    fn execute(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        let pipeline = state.write();

        pipeline.original_df = self.data.clone();
        pipeline.file_loaded = true;

        for node in &mut pipeline.pipeline {
            if matches!(node.input_source, InputSource::File) {
                node.dirty = true;
                node.input_df = None;
            }
        }

        Ok(())
    }

    fn description(&self) -> String {
        format!("Import {} data", self.source_type)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn timestamp(&self) -> DateTime<Utc> {
        self.timestamp
    }

    fn action_type(&self) -> HistoryActionType {
        HistoryActionType::DataImported
    }
}

/// Command to clear loaded file data
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ClearFileCommand {
    timestamp: DateTime<Utc>,
}

impl ClearFileCommand {
    pub fn new_at(timestamp: DateTime<Utc>) -> Self {
        Self { timestamp }
    }
}

impl Command for ClearFileCommand {
    fn execute(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        let pipeline = state.write();

        pipeline.original_df = empty_shared_dataframe();
        pipeline.file_loaded = false;

        for node in &mut pipeline.pipeline {
            if matches!(node.input_source, InputSource::File) {
                node.dirty = true;
                node.input_df = None;
                node.output_df = None;
            }
        }

        Ok(())
    }

    fn description(&self) -> String {
        "Clear file data".to_string()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn timestamp(&self) -> DateTime<Utc> {
        self.timestamp
    }

    fn action_type(&self) -> HistoryActionType {
        HistoryActionType::DataImported
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state_access::{DirectStateAccess, StateAccess};
    use seaglass_types::pipeline::{Node, Pipeline};

    const CREATED_AT: &str = "2026-08-14T00:00:00Z";
    const FILE_NODE_ID: &str = "file-node";
    const OTHER_NODE_ID: &str = "other-node";

    fn fixed_timestamp() -> DateTime<Utc> {
        CREATED_AT
            .parse()
            .expect("fixed command timestamp should be valid")
    }

    #[test]
    fn clear_file_uses_owner_empty_table_and_clears_file_nodes() {
        let mut file_node = Node::new(
            (FILE_NODE_ID).try_into().expect("valid fixture ID"),
            "File node",
        );
        file_node.input_source = InputSource::File;
        file_node.input_df = Some(empty_shared_dataframe());
        file_node.output_df = Some(empty_shared_dataframe());
        let mut other_node = Node::new(
            (OTHER_NODE_ID).try_into().expect("valid fixture ID"),
            "Other node",
        );
        other_node.input_source = InputSource::Node(
            (FILE_NODE_ID.to_string())
                .try_into()
                .expect("valid fixture ID"),
        );
        other_node.output_df = Some(empty_shared_dataframe());
        let mut pipeline = Pipeline::with_nodes(vec![file_node, other_node]);
        pipeline.file_loaded = true;
        let mut state = DirectStateAccess::new(pipeline);
        let mut command = ClearFileCommand::new_at(fixed_timestamp());

        command
            .execute(&mut state)
            .expect("clear file command should succeed");
        let cleared = state.read();

        assert!(!cleared.file_loaded);
        assert_eq!(cleared.original_df.height(), 0);
        let cleared_file_node = cleared
            .pipeline
            .iter()
            .find(|node| node.id == FILE_NODE_ID)
            .expect("file node should remain present");
        assert!(cleared_file_node.dirty);
        assert!(cleared_file_node.input_df.is_none());
        assert!(cleared_file_node.output_df.is_none());
        let preserved_other_node = cleared
            .pipeline
            .iter()
            .find(|node| node.id == OTHER_NODE_ID)
            .expect("non-file node should remain present");
        assert!(preserved_other_node.output_df.is_some());
    }
}
