//! Core pipeline implementation

use super::config::{ExecutionConfig, IoConfig, Metadata, ValidationConfig};
use super::input_source::InputSource;
use super::node::Node;
use super::pipeline_index::{public_index_to_storage, storage_index_to_public, PipelineIndex};
use super::pipeline_state::PipelineState;
use super::pipeline_validation::PipelineValidator;
use super::position::{Position, PositionCalculator};
use super::validation_report::ValidationReport;
use crate::parsed::{ParseError, SemVer};
use crate::shared_df::SharedDataFrame;
use polars::prelude::*;
use seaglass_ui_model::PipelineUiState;
use serde::{Deserialize, Serialize};
use seaglass_kernel::pipeline::{NodeId, NodeIdError};

/// Explicit serde default for Vec<Node>
fn default_nodes() -> Vec<Node> {
    Vec::new()
}

/// The complete pipeline specification
#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(rename = "pipeline")]
pub struct Pipeline {
    /// Pipeline format version
    pub version: SemVer,

    /// Pipeline metadata
    #[serde(default)]
    pub metadata: Metadata,

    /// Input/output configuration
    #[serde(default)]
    pub io: IoConfig,

    /// Execution settings
    #[serde(default)]
    pub execution: ExecutionConfig,

    /// Validation rules
    #[serde(default)]
    pub validation: ValidationConfig,

    /// The pipeline nodes and transformations
    #[serde(default = "default_nodes")]
    #[serde(rename = "pipeline")]
    pub pipeline: Vec<Node>,

    /// Currently selected node ID (UI state)
    #[serde(skip)]
    pub selected_node_id: Option<String>,

    /// Original dataframe (for initial data source)
    #[serde(skip)]
    pub original_df: SharedDataFrame,

    /// Whether a file has been loaded
    #[serde(skip)]
    pub file_loaded: bool,

    /// Selected row in data view (UI state)
    /// Note: usize used for indexing compatibility with Rust collections
    #[serde(skip)]
    pub selected_row: Option<usize>,

    /// Selected column in data view (UI state)
    /// Note: usize used for indexing compatibility with Rust collections
    #[serde(skip)]
    pub selected_col: Option<usize>,

    /// Highlighted rows for the selected node with their colors (used for aggregate validation errors)
    /// Stores (row_index, optional_color)
    /// Note: usize used for indexing compatibility with Rust collections
    #[serde(skip)]
    pub highlighted_rows: Vec<(usize, Option<String>)>,

    /// Pipeline index for O(1) lookups
    #[serde(skip)]
    index: PipelineIndex,
}

impl Pipeline {
    /// Functional core: create a new pipeline with deterministic default metadata.
    ///
    /// Core constructors do not reach for the ambient clock.
    /// Shell entry points that want wall-clock metadata should call
    /// `create_pipeline(...)` with an explicit timestamp.
    pub fn new() -> Self {
        Self::create_pipeline(String::new())
    }

    /// Functional core: create a pipeline with an explicit `created_at` timestamp.
    /// Pure — no clock access.
    pub fn create_pipeline(created_at: String) -> Self {
        Self {
            version: SemVer::with_patch(0, 1, 0),
            metadata: Metadata {
                name: String::new(),
                version: String::new(),
                created_at,
                description: "Pipeline created with Seaglass".to_string(),
                author: "Seaglass User".to_string(),
                tags: vec![],
            },
            io: IoConfig::default(),
            execution: ExecutionConfig::default(),
            validation: ValidationConfig::default(),
            pipeline: Vec::new(),
            selected_node_id: None,
            #[cfg(target_arch = "wasm32")]
            original_df: std::rc::Rc::new(DataFrame::empty()),
            #[cfg(not(target_arch = "wasm32"))]
            original_df: std::sync::Arc::new(DataFrame::empty()),
            file_loaded: false,
            selected_row: None,
            selected_col: None,
            highlighted_rows: Vec::new(),
            index: PipelineIndex::new(),
        }
    }

    /// Create a new pipeline with the given nodes (for testing)
    pub fn with_nodes(nodes: Vec<Node>) -> Self {
        let mut pipeline = Self::new();
        pipeline.pipeline = nodes;
        pipeline.force_rebuild_index();
        pipeline
    }

    /// Project this runtime wrapper into the alloc-only kernel pipeline spec.
    pub fn durable_spec(&self) -> seaglass_kernel::pipeline::PipelineSpec {
        seaglass_kernel::pipeline::PipelineSpec {
            version: self.version.to_string(),
            metadata: metadata_to_kernel(&self.metadata),
            io: self.io.clone(),
            execution: execution_to_kernel(&self.execution),
            validation: validation_to_kernel(&self.validation),
            pipeline: self.pipeline.iter().map(Node::durable_spec).collect(),
        }
    }

    /// Build a fresh runtime wrapper from a kernel durable pipeline spec.
    pub fn from_durable_spec(
        spec: &seaglass_kernel::pipeline::PipelineSpec,
    ) -> Result<Self, ParseError> {
        let mut pipeline = Self::new();
        pipeline.apply_durable_spec(spec)?;
        Ok(pipeline)
    }

    /// Project the legacy mixed model's UI selection field into explicit UI-owned state.
    pub fn ui_state(&self) -> PipelineUiState {
        PipelineUiState::new(self.selected_node_id.clone())
    }

    /// Mirror explicit UI-owned state back into the legacy compatibility field.
    pub fn apply_ui_state(&mut self, state: &PipelineUiState) {
        self.selected_node_id = state.selected_node_id().map(str::to_owned);
    }

    /// Validate the fields which require parsing to enter the mutable wrapper.
    pub fn validate_durable_spec(
        spec: &seaglass_kernel::pipeline::PipelineSpec,
    ) -> Result<(), ParseError> {
        let _: SemVer = spec.version.parse()?;
        // File formats and endpoint choices were checked at the wire boundary. The JSON and
        // Preserves loaders skip the Nickel contract, so enforce the same positive values and
        // log-level enum here; otherwise a JSON pipeline could carry settings Nickel refuses.
        for (field, value) in [
            ("execution.batch_size_rows", spec.execution.batch_size_rows),
            ("execution.memory_limit_mb", spec.execution.memory_limit_mb),
            ("execution.timeout_secs", spec.execution.timeout_secs),
        ] {
            if value == 0 {
                return Err(ParseError::invalid_format(field, "0"));
            }
        }
        let log_level = spec.execution.log_level.as_str();
        if !matches!(log_level, "trace" | "debug" | "info" | "warn" | "error") {
            return Err(ParseError::invalid_format("execution.log_level", log_level));
        }
        // Metadata from the JSON/Preserves compatibility loaders never met the Nickel
        // contract. An absent field deserializes to the empty-string default, so empty stays
        // allowed for backwards compatibility; a provided value must still be valid.
        let metadata = &spec.metadata;
        if !metadata.created_at.is_empty()
            && chrono::DateTime::parse_from_rfc3339(&metadata.created_at).is_err()
        {
            return Err(ParseError::invalid_format(
                "metadata.created_at",
                &metadata.created_at,
            ));
        }
        if !metadata.name.is_empty() && metadata.name.trim().is_empty() {
            return Err(ParseError::invalid_format("metadata.name", &metadata.name));
        }
        if let Some(tag) = metadata.tags.iter().find(|tag| tag.trim().is_empty()) {
            return Err(ParseError::invalid_format("metadata.tags", tag));
        }
        Ok(())
    }

    /// Update durable wrapper fields from a kernel pipeline spec.
    /// Parse all untrusted fields before mutating the live pipeline.
    pub fn apply_durable_spec(
        &mut self,
        spec: &seaglass_kernel::pipeline::PipelineSpec,
    ) -> Result<(), ParseError> {
        let version = spec.version.parse()?;
        let io = spec.io.clone();
        self.version = version;
        self.metadata = metadata_from_kernel(&spec.metadata);
        self.io = io;
        self.execution = execution_from_kernel(&spec.execution);
        self.validation = validation_from_kernel(&spec.validation);
        self.pipeline = spec.pipeline.iter().map(Node::from_durable_spec).collect();
        self.force_rebuild_index();
        Ok(())
    }

    /// Ensure the index is up to date
    fn ensure_index(&mut self) {
        if self.index.is_dirty() {
            self.index.rebuild(&self.pipeline);
        }
    }

    /// Force rebuild the index - useful after deserialization or bulk operations
    pub fn force_rebuild_index(&mut self) {
        self.index.rebuild(&self.pipeline);
    }

    /// Add a new node to the pipeline. Invalid legacy source selectors fail without mutation.
    pub fn add_node(&mut self, name: Option<String>, input_source: Option<String>) -> Result<&Node, NodeIdError> {
        let source = match input_source {
            Some(source) => InputSource::from_owned_string(source)?,
            None => InputSource::Original,
        };
        let next_node_number = self.pipeline.len().saturating_add(1);
        let node_id = format!("node_{next_node_number}");
        let node_name = name.unwrap_or_else(|| format!("Node {next_node_number}"));

        let mut node = Node::new(NodeId::try_from(node_id.clone())?, node_name);
        node.input_source = source;
        node.position = Some(self.calculate_next_position());

        let pipeline_index = self.pipeline.len();
        self.pipeline.push(node);

        // Update index immediately for the new node
        self.index.add_node_storage_index(node_id, pipeline_index);

        Ok(&self.pipeline[pipeline_index])
    }

    /// Remove a node by index
    ///
    /// Returns `None` if the index is out of bounds. This is expected API behavior,
    /// not an error condition, so callers should handle the `None` case appropriately.
    pub fn remove_node(&mut self, index: u32) -> Option<Node> {
        let idx = usize::try_from(index).ok()?;
        if idx < self.pipeline.len() {
            let removed = self.pipeline.remove(idx);
            // Mark index as dirty since indices have shifted
            self.index.mark_dirty();
            Some(removed)
        } else {
            None
        }
    }

    /// Get a node by public index.
    ///
    /// Returns `None` if the index is out of bounds. This is expected API behavior,
    /// not an error condition, so callers can use `.ok_or()` for proper error handling.
    pub fn get_node(&self, index: u64) -> Option<&Node> {
        let storage_index = public_index_to_storage(index)?;
        self.pipeline.get(storage_index)
    }

    /// Get a mutable reference to a node by public index.
    ///
    /// Returns `None` if the index is out of bounds. This is expected API behavior,
    /// not an error condition, so callers can use `.ok_or()` for proper error handling.
    pub fn get_node_mut(&mut self, index: u64) -> Option<&mut Node> {
        let storage_index = public_index_to_storage(index)?;
        self.pipeline.get_mut(storage_index)
    }

    /// Get a node by id - O(1) lookup using HashMap index
    pub fn get_node_by_id(&self, id: &str) -> Option<&Node> {
        if let Some(node_index) = self.index.get_node_storage_index(id) {
            debug_assert!(
                self.pipeline.get(node_index).map(|n| n.id.as_str()) == Some(id),
                "index cache returned wrong node for id '{id}' at index {node_index}"
            );
            self.pipeline.get(node_index)
        } else {
            // Fall back to linear search if index is dirty
            self.pipeline.iter().find(|n| n.id == id)
        }
    }

    /// Get a mutable reference to a node by id - O(1) lookup using HashMap index
    pub fn get_node_by_id_mut(&mut self, id: &str) -> Option<&mut Node> {
        self.ensure_index();
        let node_index = self.index.get_node_storage_index(id)?;
        debug_assert!(
            self.pipeline.get(node_index).map(|n| n.id.as_str()) == Some(id),
            "index cache returned wrong node for id '{id}' at index {node_index}"
        );
        self.pipeline.get_mut(node_index)
    }

    /// Get the number of nodes in the pipeline
    pub fn node_count(&self) -> u32 {
        self.pipeline.len() as u32
    }

    /// Check if the pipeline has any nodes
    pub fn has_nodes(&self) -> bool {
        !self.pipeline.is_empty()
    }

    /// Get all node IDs
    pub fn get_node_ids(&self) -> Vec<String> {
        self.pipeline.iter().map(|n| n.id.to_string()).collect()
    }

    /// Get node IDs as string references (more efficient when cloning isn't needed)
    pub fn get_node_id_refs(&self) -> Vec<&str> {
        self.pipeline.iter().map(|n| n.id.as_str()).collect()
    }

    /// Execute a function with each node ID without cloning
    pub fn for_each_node_id<F>(&self, mut f: F)
    where
        F: FnMut(&str),
    {
        for node in &self.pipeline {
            f(&node.id);
        }
    }

    /// Find the public index of a node by ID - O(1) lookup using HashMap index.
    pub fn find_node_index(&self, id: &str) -> Option<u64> {
        if let Some(node_index) = self.index.get_node_index(id) {
            Some(node_index)
        } else {
            // Fall back to linear search if index is dirty
            self.pipeline
                .iter()
                .position(|n| n.id == id)
                .map(storage_index_to_public)
        }
    }

    /// Select a node by ID
    pub fn select_node(&mut self, id: &str) -> bool {
        if self.get_node_by_id(id).is_some() {
            self.selected_node_id = Some(id.to_string());
            true
        } else {
            false
        }
    }

    /// Get the selected node
    pub fn get_selected_node(&self) -> Option<&Node> {
        self.selected_node_id
            .as_ref()
            .and_then(|id| self.get_node_by_id(id))
    }

    /// Get the selected node mutably
    pub fn get_selected_node_mut(&mut self) -> Option<&mut Node> {
        let id = self.selected_node_id.clone()?;
        self.get_node_by_id_mut(&id)
    }

    /// Clear the selected node
    pub fn clear_selection(&mut self) {
        self.selected_node_id = None;
    }

    /// Calculate the next position for a new node
    fn calculate_next_position(&self) -> Position {
        let mut calculator = PositionCalculator::new(150.0, Position::new(100.0, 100.0));

        // Add existing positions
        for node in &self.pipeline {
            if let Some(pos) = &node.position {
                calculator.add_existing_position(*pos);
            }
        }

        calculator.calculate_next_position()
    }

    /// Collect all validation reports from nodes into a single report
    pub fn get_merged_validation_report(&self) -> ValidationReport {
        PipelineState::get_merged_validation_report(&self.pipeline)
    }

    /// Check if any nodes are dirty
    pub fn has_dirty_nodes(&self) -> bool {
        PipelineState::has_dirty_nodes(&self.pipeline)
    }

    /// Mark all nodes as dirty
    pub fn mark_all_dirty(&mut self) {
        PipelineState::mark_all_dirty(&mut self.pipeline);
    }

    /// Get nodes that depend on a given node - O(1) lookup using dependency index
    pub fn get_dependent_nodes(&self, node_id: &str) -> Vec<&Node> {
        if let Some(indices) = self.index.get_dependent_storage_indices(node_id) {
            indices
                .iter()
                .filter_map(|&node_index| {
                    debug_assert!(
                        node_index < self.pipeline.len(),
                        "dependency index {} exceeds pipeline length {}",
                        node_index,
                        self.pipeline.len()
                    );
                    self.pipeline.get(node_index)
                })
                .collect()
        } else {
            // Fall back to linear search if index is dirty
            PipelineValidator::get_dependent_nodes(node_id, &self.pipeline)
        }
    }

    /// Get the dependency chain for a node
    pub fn get_dependency_chain(&self, node_id: &str) -> Vec<String> {
        PipelineValidator::get_dependency_chain(node_id, |id| self.get_node_by_id(id))
    }

    /// Validate the pipeline structure
    pub fn validate_structure(&self) -> Vec<String> {
        PipelineValidator::validate_structure(&self.pipeline, |id| self.get_node_by_id(id))
    }

    /// Check for circular dependencies
    pub fn has_circular_dependency(&self, node_id: &str) -> bool {
        PipelineValidator::has_circular_dependency(node_id, &self.pipeline, |id| {
            self.get_node_by_id(id)
        })
    }
}

fn metadata_to_kernel(metadata: &Metadata) -> seaglass_kernel::pipeline::Metadata {
    // One shared type: every load path applies the same metadata defaults.
    metadata.clone()
}

fn metadata_from_kernel(metadata: &seaglass_kernel::pipeline::Metadata) -> Metadata {
    metadata.clone()
}

fn execution_to_kernel(execution: &ExecutionConfig) -> seaglass_kernel::pipeline::ExecutionConfig {
    // One shared type: the durable spec and the runtime model cannot disagree.
    execution.clone()
}

fn execution_from_kernel(
    execution: &seaglass_kernel::pipeline::ExecutionConfig,
) -> ExecutionConfig {
    execution.clone()
}

fn validation_to_kernel(validation: &ValidationConfig) -> seaglass_kernel::pipeline::ValidationConfig {
    // One shared type: the durable spec and the runtime model cannot disagree.
    validation.clone()
}

fn validation_from_kernel(
    validation: &seaglass_kernel::pipeline::ValidationConfig,
) -> ValidationConfig {
    validation.clone()
}


impl Default for Pipeline {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for Pipeline {
    fn clone(&self) -> Self {
        let mut cloned = Self {
            version: self.version.clone(),
            metadata: self.metadata.clone(),
            io: self.io.clone(),
            execution: self.execution.clone(),
            validation: self.validation.clone(),
            pipeline: self.pipeline.clone(),
            selected_node_id: self.selected_node_id.clone(),
            original_df: self.original_df.clone(),
            file_loaded: self.file_loaded,
            selected_row: self.selected_row,
            selected_col: self.selected_col,
            highlighted_rows: self.highlighted_rows.clone(),
            index: PipelineIndex::new(),
        };

        // Rebuild the index for the cloned pipeline
        cloned.index.rebuild(&cloned.pipeline);

        cloned
    }
}

#[cfg(test)]
mod node_identity_tests {
    use super::*;

    #[test]
    fn add_node_rejects_invalid_source_without_mutating_pipeline() {
        let mut pipeline = Pipeline::new();
        for source in ["", "  ", ":unmatched"] {
            assert!(pipeline.add_node(None, Some(source.to_string())).is_err());
            assert!(pipeline.pipeline.is_empty());
            assert!(pipeline.get_node_by_id("node_1").is_none());
        }
        let added = pipeline.add_node(Some("Process".into()), Some("legacy:source".into()))
            .expect("nonempty legacy node ID is valid");
        assert_eq!(added.input_source.get_node_id(), Some("legacy:source"));
        assert_eq!(pipeline.get_node_by_id("node_1").map(|node| node.name.as_str()), Some("Process"));
    }
}

// impl Validate for Pipeline lives in seaglass-core (requires validate_pipeline logic)
