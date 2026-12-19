//! Pure state construction helpers.
//!
//! Functional core: builds Pipeline/Node data structures from parameters
//! without any framework dependency or I/O.

use seaglass_dataframe_model::shared_df::SharedDataFrame;
use seaglass_kernel::editor::Position;
use seaglass_kernel::pipeline::InputSource;
use seaglass_types::pipeline::{Node, NodeExecutionState, Pipeline};

pub struct NewNodePosition {
    pub x: f32,
    pub y: f32,
}

pub struct NewNodeInput {
    pub node_id: seaglass_kernel::pipeline::NodeId,
    pub file_loaded: bool,
    pub position: NewNodePosition,
}

/// Build a new default node with the given parameters.
/// Pure function: constructs a Node struct with sensible defaults.
pub fn build_new_node(input: NewNodeInput) -> Node {
    Node {
        id: input.node_id,
        name: "New Node".to_string(),
        input_source: if input.file_loaded {
            InputSource::File
        } else {
            InputSource::Original
        },
        join_source: None,
        position: Some(Position::new(input.position.x, input.position.y)),
        validations: vec![],
        transformations: vec![],
        input_df: None,
        output_df: None,
        split_unmatched_df: None,
        dirty: false,
        validation_report: None,
        last_input_hash: None,
        last_output_hash: None,
        execution_state: NodeExecutionState::Idle,
        last_run: None,
        role: None,
    }
}

/// Merge an imported pipeline with existing runtime state.
/// Pure function: preserves original_df and file_loaded from the current session.
pub fn merge_imported_pipeline(
    mut imported: Pipeline,
    original_df: SharedDataFrame,
    file_loaded: bool,
) -> Pipeline {
    imported.original_df = original_df;
    imported.file_loaded = file_loaded;
    imported
}
