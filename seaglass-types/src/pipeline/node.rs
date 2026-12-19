//! Pipeline node implementation

use super::execution_state::NodeExecutionState;
use super::input_source::InputSource;
use super::node_run_stamp::NodeRunStamp;
use super::node_runtime_state::{NodeRuntimeCacheState, NodeRuntimeStateError};
use super::position::Position;
use super::transformation::{OutputMode, Transformation};
use super::validation_item::Validation;
use super::validation_report::ValidationReport;
use crate::parsed::TransformationType;
use crate::shared_df::SharedDataFrame;
use crate::validation::ValidationMode;
use polars::prelude::{AnyValue, Column, DataFrame, DataType, Field, TimeUnit};
use seaglass_content_identity::{
    DATAFRAME_TYPED_COLUMNS_CANONICALIZATION, DomainSeparatedFingerprint, FingerprintDomain,
    HashMaterialWriter, LegacyDigestError, legacy_u64_from_digest,
};
use serde::{Deserialize, Serialize};
use seaglass_kernel::pipeline::NodeId;
use std::collections::BTreeMap;

#[path = "node/column_digest.rs"]
mod column_digest;

const LEGACY_DIGEST_ERROR_SENTINEL: u64 = 0;
pub const MAX_NESTED_DIGEST_DTYPE_DEPTH: usize = 32;
pub const MAX_NESTED_DIGEST_VALUE_DEPTH: usize = 32;
pub const MAX_NESTED_DIGEST_TOTAL_VALUES: usize = 1_000_000;
pub const MAX_NESTED_DIGEST_COLLECTION_LENGTH: usize = 100_000;
pub const MAX_NESTED_DIGEST_DTYPE_NODES: usize = 100_000;

/// Default input source for nodes
fn default_input_source() -> InputSource {
    InputSource::Original
}

/// Explicit serde default for Option<InputSource>
fn default_none_input_source() -> Option<InputSource> {
    None
}

/// Explicit serde default for Vec<Validation>
fn default_validations() -> Vec<Validation> {
    Vec::new()
}

/// Explicit serde default for Vec<Transformation>
fn default_transformations() -> Vec<Transformation> {
    Vec::new()
}

/// DataFrame content digest failures for authoritative hash paths.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DataFrameDigestError {
    /// Row or column counts exceeded the portable digest encoding boundary.
    #[error("DataFrame {field} does not fit in u64: {value}")]
    LengthOverflow { field: &'static str, value: String },
    /// The selected dtype has no stable hash label in this migration slice.
    #[error("unsupported DataFrame dtype for canonical digest in column '{column}': {dtype}")]
    UnsupportedDtype { column: String, dtype: String },
    /// A selected supported column could not be read as canonical typed values.
    #[error("failed to encode DataFrame column '{column}' as canonical typed values: {reason}")]
    ColumnEncoding { column: String, reason: String },
    /// Nested dtype or value traversal exceeded a named canonicalization limit.
    #[error(
        "nested DataFrame digest limit '{limit}' exceeded in column '{column}': {actual} > {maximum}"
    )]
    NestedLimitExceeded {
        column: String,
        limit: &'static str,
        actual: usize,
        maximum: usize,
    },
    /// A nested value did not match its declared canonical dtype shape.
    #[error("failed to encode nested DataFrame value in column '{column}': {reason}")]
    NestedValueEncoding { column: String, reason: String },
    /// The full digest could not produce a legacy `u64` compatibility hint.
    #[error("failed to derive legacy DataFrame hash hint: {source}")]
    LegacyHint { source: LegacyDigestError },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DataFrameDigestLimits {
    pub max_dtype_depth: usize,
    pub max_value_depth: usize,
    pub max_total_values: usize,
    pub max_collection_length: usize,
    pub max_dtype_nodes: usize,
}

impl Default for DataFrameDigestLimits {
    fn default() -> Self {
        Self {
            max_dtype_depth: MAX_NESTED_DIGEST_DTYPE_DEPTH,
            max_value_depth: MAX_NESTED_DIGEST_VALUE_DEPTH,
            max_total_values: MAX_NESTED_DIGEST_TOTAL_VALUES,
            max_collection_length: MAX_NESTED_DIGEST_COLLECTION_LENGTH,
            max_dtype_nodes: MAX_NESTED_DIGEST_DTYPE_NODES,
        }
    }
}

enum DtypeLabelWork<'a> {
    Visit { dtype: &'a DataType, depth: usize },
    FinishList,
    FinishArray { width: usize },
    FinishStruct { fields: &'a [Field] },
}

enum NestedValueWork {
    Value {
        value: AnyValue<'static>,
        dtype: DataType,
        depth: usize,
    },
    StringField {
        name: &'static str,
        value: String,
    },
    U64Field {
        name: &'static str,
        value: u64,
    },
}

struct NestedValueBudget {
    visited_values: usize,
}

/// A single node in the pipeline
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Node {
    /// Unique identifier for the node
    pub id: NodeId,

    /// Display name for the node
    pub name: String,

    /// Declared execution role; legacy nodes infer their role at runtime.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<seaglass_kernel::pipeline::NodeRoleKind>,

    /// Primary input choice: original rows, a file, or a validated node output.
    #[serde(default = "default_input_source")]
    pub input_source: InputSource,

    /// Secondary input source for Join nodes (references another node's output)
    #[serde(
        default = "default_none_input_source",
        skip_serializing_if = "Option::is_none"
    )]
    pub join_source: Option<InputSource>,

    /// Position in the visual editor
    pub position: Option<Position>,

    /// List of validations to apply (modeled after transformations)
    #[serde(default = "default_validations")]
    pub validations: Vec<Validation>,

    /// List of transformations to apply
    #[serde(default = "default_transformations")]
    pub transformations: Vec<Transformation>,

    /// Input dataframe (runtime state)
    #[serde(skip)]
    pub input_df: Option<SharedDataFrame>,

    /// Output dataframe (runtime state)
    #[serde(skip)]
    pub output_df: Option<SharedDataFrame>,

    /// Secondary output for ConditionalSplit (rows that didn't match)
    #[serde(skip)]
    pub split_unmatched_df: Option<SharedDataFrame>,

    /// Whether this node's output is dirty and needs recalculation
    #[serde(skip)]
    pub dirty: bool,

    /// Validation report for this node
    #[serde(skip)]
    pub validation_report: Option<ValidationReport>,

    /// Hash of the input data for cache invalidation
    #[serde(skip)]
    pub last_input_hash: Option<u64>,

    /// Hash of the output data for cache invalidation
    #[serde(skip)]
    pub last_output_hash: Option<u64>,

    /// Current execution state
    #[serde(skip)]
    pub execution_state: NodeExecutionState,

    /// Facts of the last successful execution, for incremental runs
    #[serde(skip)]
    pub last_run: Option<NodeRunStamp>,
}

impl Node {
    /// Create a new node with a validated ID and display name.
    pub fn new(id: NodeId, name: impl Into<String>) -> Self {
        Self::with_steps(id, name.into(), Vec::with_capacity(4), Vec::with_capacity(4))
    }

    fn with_steps(
        id: NodeId,
        name: String,
        validations: Vec<Validation>,
        transformations: Vec<Transformation>,
    ) -> Self {
        // An empty name is a configuration error (`validate_nodes` reports it); a debug assertion
        // here panicked while the CLI converted a loaded pipeline, before validation could run.
        Self {
            id,
            name,
            role: None,
            input_source: InputSource::Original,
            join_source: None,
            position: None,
            validations,
            transformations,
            input_df: None,
            output_df: None,
            split_unmatched_df: None,
            dirty: false,
            validation_report: None,
            last_input_hash: None,
            last_output_hash: None,
            execution_state: NodeExecutionState::default(),
            last_run: None,
        }
    }

    /// Add a transformation to this node
    pub fn add_transformation(&mut self, transformation: Transformation) {
        self.transformations.push(transformation);
        self.mark_dirty();
    }

    /// Remove a transformation by index
    ///
    /// Returns `None` if index is out of bounds.
    pub fn remove_transformation(&mut self, index: u32) -> Option<Transformation> {
        let idx = usize::try_from(index).ok()?;
        debug_assert!(
            idx < self.transformations.len(),
            "transformation index {} out of bounds for {} transformations",
            index,
            self.transformations.len()
        );

        if idx < self.transformations.len() {
            self.mark_dirty();
            Some(self.transformations.remove(idx))
        } else {
            None
        }
    }

    /// Get a transformation by index
    pub fn get_transformation(&self, index: u32) -> Option<&Transformation> {
        self.transformations.get(usize::try_from(index).ok()?)
    }

    /// Get a mutable transformation by index
    ///
    /// Returns `None` if index is out of bounds. Marks the node dirty on success.
    pub fn get_transformation_mut(&mut self, index: u32) -> Option<&mut Transformation> {
        let idx = usize::try_from(index).ok()?;
        debug_assert!(
            idx < self.transformations.len(),
            "transformation index {} out of bounds for {} transformations",
            index,
            self.transformations.len()
        );

        if idx < self.transformations.len() {
            self.mark_dirty();
            self.transformations.get_mut(idx)
        } else {
            None
        }
    }

    /// Mark this node as dirty (needs recalculation).
    ///
    /// Compatibility API for callers that still model dirty state on `Node`.
    /// The dirty bit is owned by [`NodeRuntimeCacheState`] facts.
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
        self.execution_state = NodeExecutionState::Idle;
    }

    /// Mark this node as clean (up to date).
    ///
    /// Compatibility API for callers that still model dirty state on `Node`.
    /// New runtime cache/hash updates should prefer [`Self::apply_runtime_cache_state`].
    pub fn mark_clean(&mut self) {
        self.dirty = false;
    }

    /// Check if this node is dirty.
    ///
    /// Compatibility API backed by [`Self::runtime_cache_state`].
    pub fn is_dirty(&self) -> bool {
        self.runtime_cache_state().is_dirty()
    }

    /// Return runtime cache/dirty facts without exposing durable spec data.
    pub fn runtime_cache_state(&self) -> NodeRuntimeCacheState {
        NodeRuntimeCacheState::new(self.dirty, self.last_input_hash, self.last_output_hash)
    }

    /// Apply runtime cache/dirty facts to this compatibility wrapper.
    pub fn apply_runtime_cache_state(
        &mut self,
        state: NodeRuntimeCacheState,
    ) -> Result<(), NodeRuntimeStateError> {
        let state = state.validate_apply(&self.id)?;
        self.dirty = state.is_dirty();
        self.last_input_hash = state.last_input_hash();
        self.last_output_hash = state.last_output_hash();
        Ok(())
    }

    /// Validate this node's runtime cache facts for replay/cache reuse.
    pub fn validate_cache_replay_state(&self) -> Result<(), NodeRuntimeStateError> {
        self.runtime_cache_state().validate_cache_replay(&self.id)?;
        Ok(())
    }

    /// Update last_input_hash, clearing it when input is absent or undigestible.
    pub fn update_input_hash(&mut self) {
        self.last_input_hash = self.input_data_hash();
    }

    /// Update last_output_hash, clearing it when output is absent or undigestible.
    pub fn update_output_hash(&mut self) {
        self.last_output_hash = self.output_data_hash();
    }

    /// Get the number of transformations
    pub fn transformation_count(&self) -> u32 {
        self.transformations.len() as u32
    }

    /// Check if this node has any transformations
    pub fn has_transformations(&self) -> bool {
        !self.transformations.is_empty()
    }

    /// Get transformations sorted by index
    pub fn get_sorted_transformations(&self) -> Vec<&Transformation> {
        let mut transformations: Vec<&Transformation> = self.transformations.iter().collect();
        transformations.sort_by_key(|t| t.index);
        transformations
    }

    /// Reorder transformations by their index values
    pub fn reorder_transformations(&mut self) {
        self.transformations.sort_by_key(|t| t.index);
        self.mark_dirty();
    }

    /// Add a validation to this node
    pub fn add_validation(&mut self, validation: Validation) {
        self.validations.push(validation);
        self.mark_dirty();
    }

    /// Remove a validation by index
    ///
    /// Returns `None` if index is out of bounds.
    pub fn remove_validation(&mut self, index: u32) -> Option<Validation> {
        let idx = usize::try_from(index).ok()?;
        debug_assert!(
            idx < self.validations.len(),
            "validation index {} out of bounds for {} validations",
            index,
            self.validations.len()
        );

        if idx < self.validations.len() {
            self.mark_dirty();
            Some(self.validations.remove(idx))
        } else {
            None
        }
    }

    /// Get a validation by index
    pub fn get_validation(&self, index: u32) -> Option<&Validation> {
        self.validations.get(usize::try_from(index).ok()?)
    }

    /// Get a mutable validation by index
    ///
    /// Returns `None` if index is out of bounds. Marks the node dirty on success.
    pub fn get_validation_mut(&mut self, index: u32) -> Option<&mut Validation> {
        let idx = usize::try_from(index).ok()?;
        debug_assert!(
            idx < self.validations.len(),
            "validation index {} out of bounds for {} validations",
            index,
            self.validations.len()
        );

        if idx < self.validations.len() {
            self.mark_dirty();
            self.validations.get_mut(idx)
        } else {
            None
        }
    }

    /// Get the number of validations
    pub fn validation_count(&self) -> u32 {
        self.validations.len() as u32
    }

    /// Check if this node has any validations
    pub fn has_validations(&self) -> bool {
        !self.validations.is_empty()
    }

    /// Get validations sorted by index
    pub fn get_sorted_validations(&self) -> Vec<&Validation> {
        let mut validations: Vec<&Validation> = self.validations.iter().collect();
        validations.sort_by_key(|v| v.index);
        validations
    }

    /// Reorder validations by their index values
    pub fn reorder_validations(&mut self) {
        self.validations.sort_by_key(|v| v.index);
        self.mark_dirty();
    }

    /// Set the execution state
    pub fn set_execution_state(&mut self, state: NodeExecutionState) {
        self.execution_state = state;
    }

    /// Check if this node is currently executing
    pub fn is_executing(&self) -> bool {
        matches!(self.execution_state, NodeExecutionState::Running)
    }

    /// Check if this node has completed execution
    pub fn is_completed(&self) -> bool {
        matches!(self.execution_state, NodeExecutionState::Completed)
    }

    /// Check if this node has an error
    pub fn has_error(&self) -> bool {
        matches!(self.execution_state, NodeExecutionState::Error(_))
    }

    /// Get the error message if any
    pub fn get_error_message(&self) -> Option<String> {
        match &self.execution_state {
            NodeExecutionState::Error(msg) => Some(msg.clone()),
            _ => None,
        }
    }

    /// Project this runtime wrapper into the alloc-only kernel node spec.
    pub fn durable_spec(&self) -> seaglass_kernel::pipeline::NodeSpec {
        seaglass_kernel::pipeline::NodeSpec {
            id: self.id.clone(),
            name: self.name.clone(),
            role: self.role,
            input_source: self.input_source.clone(),
            join_source: self.join_source.clone(),
            position: self.position,
            validations: validations_to_kernel(&self.validations),
            transformations: transformations_to_kernel(&self.transformations),
        }
    }

    /// Build a fresh runtime wrapper from a kernel durable node spec.
    pub fn from_durable_spec(spec: &seaglass_kernel::pipeline::NodeSpec) -> Self {
        let mut node = Self::with_steps(
            spec.id.clone(),
            spec.name.clone(),
            validations_from_kernel(&spec.validations),
            transformations_from_kernel(&spec.transformations),
        );
        node.role = spec.role;
        node.input_source = spec.input_source.clone();
        node.join_source = spec.join_source.clone();
        node.position = spec.position;
        node
    }

    /// Update durable wrapper fields from a kernel node spec.
    pub fn apply_durable_spec(&mut self, spec: &seaglass_kernel::pipeline::NodeSpec) {
        self.id = spec.id.clone();
        self.name = spec.name.clone();
        self.apply_nonidentity_spec(spec);
    }

    fn apply_nonidentity_spec(&mut self, spec: &seaglass_kernel::pipeline::NodeSpec) {
        self.role = spec.role;
        self.input_source = spec.input_source.clone();
        self.join_source = spec.join_source.clone();
        self.position = spec.position;
        self.validations = validations_from_kernel(&spec.validations);
        self.transformations = transformations_from_kernel(&spec.transformations);
    }

    /// Get the position of the input port (left edge, vertically centered)
    pub fn input_port_position(&self) -> Position {
        use crate::flow::geometry;
        let base_pos = self.position.unwrap_or_default();
        Position::new(
            base_pos.x + geometry::INPUT_PORT_OFFSET_X,
            base_pos.y + geometry::INPUT_PORT_OFFSET_Y,
        )
    }

    /// Get the position of the output port (right edge, vertically centered)
    pub fn output_port_position(&self) -> Position {
        use crate::flow::geometry;
        let base_pos = self.position.unwrap_or_default();
        Position::new(
            base_pos.x + geometry::OUTPUT_PORT_OFFSET_X,
            base_pos.y + geometry::OUTPUT_PORT_OFFSET_Y,
        )
    }

    /// Get the position of the unmatched output port (below the primary output port).
    /// Only meaningful for nodes with a ConditionalSplit transform.
    pub fn unmatched_port_position(&self) -> Position {
        let primary = self.output_port_position();
        Position::new(primary.x, primary.y + 12.0)
    }

    /// Whether this node consumes its configured join source during execution.
    pub fn has_enabled_join(&self) -> bool {
        use crate::parsed::TransformationType;
        self.transformations.iter().any(|transformation| {
            transformation.enabled && transformation.type_name == TransformationType::Join
        })
    }

    /// Whether this node can emit a ConditionalSplit unmatched output during execution.
    pub fn has_enabled_conditional_split(&self) -> bool {
        use crate::parsed::TransformationType;
        self.transformations.iter().any(|transformation| {
            transformation.enabled
                && transformation.type_name == TransformationType::ConditionalSplit
        })
    }

    /// Check if nodes have the same configuration (ignoring data and state)
    pub fn same_config(&self, other: &Node) -> bool {
        self.id == other.id
            && self.name == other.name
            && self.role == other.role
            && self.input_source == other.input_source
            && self.join_source == other.join_source
            && self.transformations == other.transformations
            && self.validations == other.validations
    }

    /// Check if nodes would produce the same output given the same input
    pub fn functionally_equivalent(&self, other: &Node) -> bool {
        self.transformations == other.transformations && self.validations == other.validations
    }

    /// Generate full-width node configuration identity metadata.
    ///
    /// Hashes selected cache-key fields through framed material and stable enum labels.
    pub fn config_digest(&self) -> DomainSeparatedFingerprint {
        let mut writer = HashMaterialWriter::new(FingerprintDomain::NodeConfig);
        writer
            .field_str("node.id", &self.id)
            .field_str("node.name", &self.name)
            .field_str("node.input_source", self.input_source.as_str())
            .field_option_str(
                "node.join_source",
                self.join_source.as_ref().map(InputSource::as_str),
            )
            .field_u64(
                "node.transformation_count",
                usize_to_u64_lossless(self.transformations.len()),
            );

        for transformation in &self.transformations {
            write_transformation_config_digest(&mut writer, transformation);
        }

        writer.field_u64(
            "node.validation_count",
            usize_to_u64_lossless(self.validations.len()),
        );
        for validation in &self.validations {
            write_validation_config_digest(&mut writer, validation);
        }

        writer.finish()
    }

    /// Generate a legacy `u64` configuration hash for quick comparison.
    ///
    /// The compatibility value is derived from the full-width framed digest.
    pub fn config_hash(&self) -> u64 {
        legacy_u64_from_digest(&self.config_digest()).unwrap_or(LEGACY_DIGEST_ERROR_SENTINEL)
    }

    /// Get a legacy hash of this node's input data, if present and digestible.
    ///
    /// `None` means either no input is present or its dtype cannot be digested;
    /// use the presence of `input_df` to distinguish those cases.
    pub fn input_data_hash(&self) -> Option<u64> {
        self.input_df.as_ref().and_then(|df| try_hash_dataframe(df).ok())
    }

    /// Get a legacy hash of this node's output data, if present and digestible.
    ///
    /// `None` means either no output is present or its dtype cannot be digested.
    pub fn output_data_hash(&self) -> Option<u64> {
        self.output_df.as_ref().and_then(|df| try_hash_dataframe(df).ok())
    }

    /// Check if this node has the same input data as another node.
    ///
    /// Two absent inputs match; present inputs match only when both digest successfully.
    pub fn has_same_input_data(&self, other: &Node) -> bool {
        match (&self.input_df, &other.input_df) {
            (None, None) => true,
            (Some(first), Some(second)) => digestible_frames_match(first, second),
            _ => false,
        }
    }

    /// Check if this node has the same output data as another node.
    ///
    /// Two absent outputs match; present outputs match only when both digest successfully.
    pub fn has_same_output_data(&self, other: &Node) -> bool {
        match (&self.output_df, &other.output_df) {
            (None, None) => true,
            (Some(first), Some(second)) => digestible_frames_match(first, second),
            _ => false,
        }
    }
}

fn digestible_frames_match(first: &DataFrame, second: &DataFrame) -> bool {
    match try_hash_dataframe(first) {
        Ok(first_hash) => {
            try_hash_dataframe(second).is_ok_and(|second_hash| first_hash == second_hash)
        }
        Err(_) => false,
    }
}

fn transformations_to_kernel(
    transformations: &[Transformation],
) -> Vec<seaglass_kernel::pipeline::TransformationSpec> {
    transformations
        .iter()
        .map(
            |transformation| seaglass_kernel::pipeline::TransformationSpec {
                type_name: transformation.type_name.as_str().to_string(),
                column: transformation.column.clone(),
                description: transformation.description.clone(),
                enabled: transformation.enabled,
                params: transformation.params.as_ref().map(params_to_btree),
                where_clause: transformation.where_clause.clone(),
                validate: transformation
                    .validate
                    .as_ref()
                    .map(transformation_validation_to_kernel),
                output_mode: output_mode_to_kernel(&transformation.output_mode),
                order: transformation.index,
            },
        )
        .collect()
}

fn transformations_from_kernel(
    transformations: &[seaglass_kernel::pipeline::TransformationSpec],
) -> Vec<Transformation> {
    transformations
        .iter()
        .map(|transformation| Transformation {
            type_name: parse_transformation_type(&transformation.type_name),
            column: transformation.column.clone(),
            description: transformation.description.clone(),
            enabled: transformation.enabled,
            params: transformation.params.as_ref().map(params_from_btree),
            where_clause: transformation.where_clause.clone(),
            validate: transformation
                .validate
                .as_ref()
                .map(transformation_validation_from_kernel),
            output_mode: output_mode_from_kernel(&transformation.output_mode),
            index: transformation.order,
        })
        .collect()
}

fn validations_to_kernel(
    validations: &[Validation],
) -> Vec<seaglass_kernel::pipeline::ValidationSpec> {
    validations
        .iter()
        .map(|validation| seaglass_kernel::pipeline::ValidationSpec {
            name: validation.name.clone(),
            description: validation.description.clone(),
            expression: validation.expression.clone(),
            column: validation.column.clone(),
            severity: validation.severity.clone(),
            active: validation.active,
            where_clause: validation.where_clause.clone(),
            enabled: validation.enabled,
            error_message: validation.error_message.clone(),
            mode: validation_mode_to_kernel(&validation.mode),
            order: validation.index,
            color: validation.color.clone(),
            tags: validation.tags.clone(),
        })
        .collect()
}

fn validations_from_kernel(
    validations: &[seaglass_kernel::pipeline::ValidationSpec],
) -> Vec<Validation> {
    validations
        .iter()
        .map(|validation| Validation {
            name: validation.name.clone(),
            description: validation.description.clone(),
            expression: validation.expression.clone(),
            column: validation.column.clone(),
            severity: validation.severity.clone(),
            active: validation.active,
            where_clause: validation.where_clause.clone(),
            enabled: validation.enabled,
            error_message: validation.error_message.clone(),
            mode: validation_mode_from_kernel(&validation.mode),
            index: validation.order,
            color: validation.color.clone(),
            tags: validation.tags.clone(),
        })
        .collect()
}

fn params_to_btree(params: &std::collections::HashMap<String, String>) -> BTreeMap<String, String> {
    params
        .iter()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

fn params_from_btree(
    params: &BTreeMap<String, String>,
) -> std::collections::HashMap<String, String> {
    params
        .iter()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

fn transformation_validation_to_kernel(
    validate: &crate::validation::TransformationValidation,
) -> seaglass_kernel::pipeline::TransformationValidation {
    seaglass_kernel::pipeline::TransformationValidation {
        pattern: validate.pattern.clone(),
        message: validate.message.clone(),
        custom: validate.custom.clone(),
    }
}

fn transformation_validation_from_kernel(
    validate: &seaglass_kernel::pipeline::TransformationValidation,
) -> crate::validation::TransformationValidation {
    crate::validation::TransformationValidation {
        pattern: validate.pattern.clone(),
        message: validate.message.clone(),
        custom: validate.custom.clone(),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "custom output conversion clones String values through non-const stable APIs"
    )
)]
fn output_mode_to_kernel(output_mode: &OutputMode) -> seaglass_kernel::pipeline::OutputMode {
    match output_mode {
        OutputMode::Replace => seaglass_kernel::pipeline::OutputMode::Replace,
        OutputMode::NewColumn => seaglass_kernel::pipeline::OutputMode::NewColumn,
        OutputMode::CustomColumn(name) => {
            seaglass_kernel::pipeline::OutputMode::CustomColumn(name.clone())
        }
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "custom output conversion clones String values through non-const stable APIs"
    )
)]
fn output_mode_from_kernel(output_mode: &seaglass_kernel::pipeline::OutputMode) -> OutputMode {
    match output_mode {
        seaglass_kernel::pipeline::OutputMode::Replace => OutputMode::Replace,
        seaglass_kernel::pipeline::OutputMode::NewColumn => OutputMode::NewColumn,
        seaglass_kernel::pipeline::OutputMode::CustomColumn(name) => {
            OutputMode::CustomColumn(name.clone())
        }
    }
}

const fn validation_mode_to_kernel(
    mode: &ValidationMode,
) -> seaglass_kernel::pipeline::ValidationMode {
    match mode {
        ValidationMode::Strict => seaglass_kernel::pipeline::ValidationMode::Strict,
        ValidationMode::Warn => seaglass_kernel::pipeline::ValidationMode::Warn,
        ValidationMode::Collect => seaglass_kernel::pipeline::ValidationMode::Collect,
        ValidationMode::Skip => seaglass_kernel::pipeline::ValidationMode::Skip,
        ValidationMode::Fail => seaglass_kernel::pipeline::ValidationMode::Fail,
    }
}

const fn validation_mode_from_kernel(
    mode: &seaglass_kernel::pipeline::ValidationMode,
) -> ValidationMode {
    match mode {
        seaglass_kernel::pipeline::ValidationMode::Strict => ValidationMode::Strict,
        seaglass_kernel::pipeline::ValidationMode::Warn => ValidationMode::Warn,
        seaglass_kernel::pipeline::ValidationMode::Collect => ValidationMode::Collect,
        seaglass_kernel::pipeline::ValidationMode::Skip => ValidationMode::Skip,
        seaglass_kernel::pipeline::ValidationMode::Fail => ValidationMode::Fail,
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "FromStr trait dispatch is not const on the pinned compiler"
    )
)]
fn parse_transformation_type(type_name: &str) -> TransformationType {
    let parsed: Result<TransformationType, std::convert::Infallible> = type_name.parse();
    match parsed {
        Ok(value) => value,
        Err(never) => match never {},
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "digest writer mutation and parameter collection are not const on the pinned compiler"
    )
)]
fn write_transformation_config_digest(
    writer: &mut HashMaterialWriter,
    transformation: &Transformation,
) {
    writer
        .field_str("transformation.type", transformation.type_name.as_str())
        .field_str("transformation.column", &transformation.column)
        .field_str("transformation.description", &transformation.description)
        .field_bool("transformation.enabled", transformation.enabled)
        .field_u64("transformation.index", u64::from(transformation.index));

    match transformation.params.as_ref() {
        Some(params) => {
            let entries: Vec<(&str, &str)> = params
                .iter()
                .map(|(key, value)| (key.as_str(), value.as_str()))
                .collect();
            writer
                .field_bool("transformation.params_present", true)
                .field_map_str("transformation.params", &entries);
        }
        None => {
            writer.field_bool("transformation.params_present", false);
        }
    }
}

fn write_validation_config_digest(writer: &mut HashMaterialWriter, validation: &Validation) {
    writer
        .field_str("validation.name", &validation.name)
        .field_option_str("validation.expression", validation.expression.as_deref())
        .field_bool("validation.enabled", validation.enabled)
        .field_str("validation.mode", stable_validation_mode(&validation.mode));
}

const fn stable_validation_mode(mode: &ValidationMode) -> &'static str {
    match mode {
        ValidationMode::Strict => "strict",
        ValidationMode::Warn => "warn",
        ValidationMode::Collect => "collect",
        ValidationMode::Skip => "skip",
        ValidationMode::Fail => "fail",
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "checked TryFrom conversion is not const on the pinned compiler"
    )
)]
fn usize_to_u64_lossless(value: usize) -> u64 {
    match u64::try_from(value) {
        Ok(converted) => converted,
        Err(_) => u64::MAX,
    }
}

fn usize_to_u64(value: usize, field: &'static str) -> Result<u64, DataFrameDigestError> {
    u64::try_from(value).map_err(|_| DataFrameDigestError::LengthOverflow {
        field,
        value: value.to_string(),
    })
}

/// Compute the canonical full-width digest for a DataFrame.
///
/// Domain `seaglass.dataframe.v1`, canonicalization
/// [`DATAFRAME_TYPED_COLUMNS_CANONICALIZATION`] (`seaglass.dataframe-typed-columns.v1`).
/// The frame material is framed through [`HashMaterialWriter`] as:
///
/// 1. `dataframe.column_count` and `dataframe.row_count` (`u64` fields).
/// 2. For each column in frame order: `dataframe.column.name` (str),
///    `dataframe.column.dtype` (the [`stable_dataframe_dtype_label`] string) and
///    `dataframe.column.len` (`u64`).
/// 3. Scalar columns then write `dataframe.column.digest` (32-byte bytes field):
///    `BLAKE3("seaglass.dataframe.column.v1" ++ segment digests in row order)`.
///    Rows are split into consecutive segments of 65,536 rows (the last may be
///    shorter; an empty column has none), independent of chunk layout. Each
///    segment digest is the plain BLAKE3 hash of:
///    - the tag `seaglass.dataframe.column-segment.v1`;
///    - `u64` little-endian null count of the segment;
///    - only when that count is non-zero, one validity byte per row
///      (`1` present, `0` null);
///    - a values section covering every segment row in order, with null slots
///      written as the zero value (so bytes under nulls never matter):
///      - `bool`: one byte, `0` or `1`;
///      - `i8`..`i128`, `u8`..`u128`: little-endian at the native width;
///      - `f16`/`f32`/`f64`: IEEE-754 bits little-endian, with every NaN replaced
///        by `0x7e00` / `0x7fc0_0000` / `0x7ff8_0000_0000_0000`; `-0.0` stays
///        distinct from `0.0`;
///      - `decimal`: the physical `i128` mantissa little-endian (precision and scale
///        live in the dtype label `decimal:{precision}:{scale}`);
///      - `date`: physical `i32` days; `datetime`/`duration`: physical `i64` in
///        the dtype's unit (unit and time zone live in the dtype label); `time`:
///        physical `i64` nanoseconds; all little-endian;
///      - `string`/`binary`: `u64` little-endian byte length (`0` for nulls),
///        then the UTF-8/raw bytes;
///      - the `null` dtype has no values section.
/// 4. List, Array and Struct columns keep the per-row `dataframe.nested.*` framing.
///
/// Frames with 400,000 or more cells compute segment digests on worker threads
/// (sequentially on wasm32); the digest does not depend on that choice.
/// Dtypes without a stable label (categorical, enum, object, ...) fail
/// closed with [`DataFrameDigestError::UnsupportedDtype`].
pub fn dataframe_content_digest(
    df: &DataFrame,
) -> Result<DomainSeparatedFingerprint, DataFrameDigestError> {
    dataframe_content_digest_with_limits(df, DataFrameDigestLimits::default())
}

pub fn dataframe_content_digest_with_limits(
    df: &DataFrame,
    limits: DataFrameDigestLimits,
) -> Result<DomainSeparatedFingerprint, DataFrameDigestError> {
    let workers = column_digest::column_digest_workers(df.width(), df.height());
    dataframe_digest_with_workers(df, limits, workers)
}

fn dataframe_digest_with_workers(
    df: &DataFrame,
    limits: DataFrameDigestLimits,
    workers: usize,
) -> Result<DomainSeparatedFingerprint, DataFrameDigestError> {
    debug_assert!(workers >= 1);
    let mut writer = HashMaterialWriter::with_canonicalization(
        FingerprintDomain::DataFrame,
        DATAFRAME_TYPED_COLUMNS_CANONICALIZATION,
    );
    writer
        .field_u64(
            "dataframe.column_count",
            usize_to_u64(df.width(), "column_count")?,
        )
        .field_u64(
            "dataframe.row_count",
            usize_to_u64(df.height(), "row_count")?,
        );

    let scalar_columns: Vec<usize> = df
        .columns()
        .iter()
        .enumerate()
        .filter(|(_, column)| stable_scalar_dtype_label(column.dtype()).is_some())
        .map(|(index, _)| index)
        .collect();
    let mut scalar_digests =
        column_digest::scalar_column_digests(df.columns(), &scalar_columns, workers);
    let mut nested_budget = NestedValueBudget { visited_values: 0 };
    for (column, scalar_digest) in df.columns().iter().zip(scalar_digests.iter_mut()) {
        write_dataframe_column_digest(
            &mut writer,
            column,
            scalar_digest.take(),
            limits,
            &mut nested_budget,
        )?;
    }

    Ok(writer.finish())
}

/// Computes a legacy `u64` compatibility hash from the canonical DataFrame digest.
pub fn try_hash_dataframe(df: &DataFrame) -> Result<u64, DataFrameDigestError> {
    let digest = dataframe_content_digest(df)?;
    legacy_u64_from_digest(&digest).map_err(|source| DataFrameDigestError::LegacyHint { source })
}

/// Computes a legacy `u64` hash of a DataFrame's full content.
///
/// Authoritative comparisons and cache decisions must use [`try_hash_dataframe`]
/// or [`dataframe_content_digest`] to distinguish unsupported encodings.
/// This compatibility wrapper retains the legacy 0 sentinel on digest failure.
pub fn hash_dataframe(df: &DataFrame) -> u64 {
    try_hash_dataframe(df).unwrap_or(LEGACY_DIGEST_ERROR_SENTINEL)
}

fn write_dataframe_column_digest(
    writer: &mut HashMaterialWriter,
    column: &Column,
    scalar_digest: Option<column_digest::ColumnDigestResult>,
    limits: DataFrameDigestLimits,
    nested_budget: &mut NestedValueBudget,
) -> Result<(), DataFrameDigestError> {
    let column_name = column.name().as_str();
    let dtype_label = stable_dataframe_dtype_label_with_limits(column.dtype(), limits)
        .map_err(|error| attach_column_to_dtype_error(error, column_name))?;
    writer
        .field_str("dataframe.column.name", column_name)
        .field_str("dataframe.column.dtype", &dtype_label)
        .field_u64(
            "dataframe.column.len",
            usize_to_u64(column.len(), "column_len")?,
        );

    if is_nested_digest_dtype(column.dtype()) {
        return write_nested_dataframe_column(writer, column, column_name, limits, nested_budget);
    }
    let Some(scalar_digest) = scalar_digest else {
        return Err(column_encoding_error(
            column_name,
            "missing scalar column digest".to_string(),
        ));
    };
    writer.field_bytes("dataframe.column.digest", &scalar_digest?);
    Ok(())
}

fn column_encoding_error(column: &str, reason: String) -> DataFrameDigestError {
    DataFrameDigestError::ColumnEncoding {
        column: column.to_string(),
        reason,
    }
}

fn is_nested_digest_dtype(dtype: &DataType) -> bool {
    matches!(
        dtype,
        DataType::List(_) | DataType::Array(_, _) | DataType::Struct(_)
    )
}

fn write_nested_dataframe_column(
    writer: &mut HashMaterialWriter,
    column: &Column,
    column_name: &str,
    limits: DataFrameDigestLimits,
    budget: &mut NestedValueBudget,
) -> Result<(), DataFrameDigestError> {
    for row_index in 0..column.len() {
        writer
            .field_str("dataframe.nested.row.boundary", "begin")
            .field_u64(
                "dataframe.nested.row.index",
                usize_to_u64(row_index, "nested_row_index")?,
            );
        let value = column
            .get(row_index)
            .map_err(|error| nested_value_error(column_name, error.to_string()))?
            .into_static();
        write_nested_value_iterative(
            writer,
            value,
            column.dtype().clone(),
            column_name,
            limits,
            budget,
        )?;
        writer.field_str("dataframe.nested.row.boundary", "end");
    }
    Ok(())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "error enrichment allocates an owned String through non-const stable APIs"
    )
)]
#[allow(
    unreachable_patterns,
    reason = "private nested work queues retain a fail-closed fallback for future variants"
)]
fn write_nested_value_iterative(
    writer: &mut HashMaterialWriter,
    root_value: AnyValue<'static>,
    root_dtype: DataType,
    column_name: &str,
    limits: DataFrameDigestLimits,
    budget: &mut NestedValueBudget,
) -> Result<(), DataFrameDigestError> {
    let mut work = vec![NestedValueWork::Value {
        value: root_value,
        dtype: root_dtype,
        depth: 0,
    }];
    while let Some(item) = work.pop() {
        match item {
            NestedValueWork::StringField { name, value } => {
                writer.field_str(name, &value);
            }
            NestedValueWork::U64Field { name, value } => {
                writer.field_u64(name, value);
            }
            NestedValueWork::Value {
                value,
                dtype,
                depth,
            } => {
                record_nested_value_visit(budget, depth, column_name, limits)?;
                writer.field_str("dataframe.nested.value.boundary", "begin");
                if matches!(value, AnyValue::Null) {
                    writer
                        .field_str("dataframe.nested.value.tag", "null")
                        .field_str("dataframe.nested.value.boundary", "end");
                    continue;
                }
                match (dtype, value) {
                    (DataType::List(inner), AnyValue::List(values)) => {
                        push_list_value_work(
                            writer,
                            &mut work,
                            values,
                            *inner,
                            depth,
                            column_name,
                            limits,
                        )?;
                    }
                    (DataType::Array(inner, width), AnyValue::Array(values, value_width)) => {
                        if width != value_width || values.len() != width {
                            return Err(nested_value_error(
                                column_name,
                                format!(
                                    "array width mismatch: dtype={width}, value={value_width}, length={}",
                                    values.len()
                                ),
                            ));
                        }
                        push_array_value_work(
                            writer,
                            &mut work,
                            values,
                            *inner,
                            width,
                            depth,
                            column_name,
                            limits,
                        )?;
                    }
                    (DataType::Struct(fields), AnyValue::StructOwned(payload)) => {
                        push_struct_value_work(
                            writer,
                            &mut work,
                            *payload,
                            fields,
                            depth,
                            column_name,
                            limits,
                        )?;
                    }
                    (dtype, value) if !is_nested_digest_dtype(&dtype) => {
                        write_nested_scalar_value(writer, &dtype, value, column_name)?;
                        writer.field_str("dataframe.nested.value.boundary", "end");
                    }
                    (dtype, value) => {
                        return Err(nested_value_error(
                            column_name,
                            format!(
                                "declared dtype '{}' did not match nested value dtype '{}'",
                                dtype,
                                value.dtype()
                            ),
                        ));
                    }
                }
            }
            _ => {
                return Err(nested_value_error(
                    column_name,
                    "unknown nested value work item".to_string(),
                ));
            }
        }
    }
    Ok(())
}

fn push_list_value_work(
    writer: &mut HashMaterialWriter,
    work: &mut Vec<NestedValueWork>,
    values: polars::prelude::Series,
    inner_dtype: DataType,
    depth: usize,
    column_name: &str,
    limits: DataFrameDigestLimits,
) -> Result<(), DataFrameDigestError> {
    let collection_length = values.len();
    require_nested_collection_length(collection_length, column_name, limits)?;
    if values.dtype() != &inner_dtype {
        return Err(nested_value_error(
            column_name,
            format!(
                "list inner dtype mismatch: declared '{}', value '{}'",
                inner_dtype,
                values.dtype()
            ),
        ));
    }
    writer
        .field_str("dataframe.nested.value.tag", "list")
        .field_str(
            "dataframe.nested.collection.inner_dtype",
            &stable_dataframe_dtype_label_with_limits(&inner_dtype, limits)
                .map_err(|error| attach_column_to_dtype_error(error, column_name))?,
        )
        .field_u64(
            "dataframe.nested.collection.len",
            usize_to_u64(collection_length, "nested_collection_len")?,
        );
    if collection_length == 0 {
        writer.field_str("dataframe.nested.collection.empty", "empty");
    }
    work.push(NestedValueWork::StringField {
        name: "dataframe.nested.value.boundary",
        value: "end".to_string(),
    });
    push_series_elements_in_reverse(work, &values, inner_dtype, depth, column_name)?;
    Ok(())
}

fn push_array_value_work(
    writer: &mut HashMaterialWriter,
    work: &mut Vec<NestedValueWork>,
    values: polars::prelude::Series,
    inner_dtype: DataType,
    width: usize,
    depth: usize,
    column_name: &str,
    limits: DataFrameDigestLimits,
) -> Result<(), DataFrameDigestError> {
    require_nested_collection_length(width, column_name, limits)?;
    if values.dtype() != &inner_dtype {
        return Err(nested_value_error(
            column_name,
            format!(
                "array inner dtype mismatch: declared '{}', value '{}'",
                inner_dtype,
                values.dtype()
            ),
        ));
    }
    writer
        .field_str("dataframe.nested.value.tag", "array")
        .field_str(
            "dataframe.nested.collection.inner_dtype",
            &stable_dataframe_dtype_label_with_limits(&inner_dtype, limits)
                .map_err(|error| attach_column_to_dtype_error(error, column_name))?,
        )
        .field_u64(
            "dataframe.nested.collection.len",
            usize_to_u64(width, "nested_array_width")?,
        );
    if width == 0 {
        writer.field_str("dataframe.nested.collection.empty", "empty");
    }
    work.push(NestedValueWork::StringField {
        name: "dataframe.nested.value.boundary",
        value: "end".to_string(),
    });
    push_series_elements_in_reverse(work, &values, inner_dtype, depth, column_name)?;
    Ok(())
}

fn push_series_elements_in_reverse(
    work: &mut Vec<NestedValueWork>,
    values: &polars::prelude::Series,
    inner_dtype: DataType,
    depth: usize,
    column_name: &str,
) -> Result<(), DataFrameDigestError> {
    for element_index in (0..values.len()).rev() {
        let value = values
            .get(element_index)
            .map_err(|error| nested_value_error(column_name, error.to_string()))?
            .into_static();
        work.push(NestedValueWork::StringField {
            name: "dataframe.nested.element.boundary",
            value: "end".to_string(),
        });
        work.push(NestedValueWork::Value {
            value,
            dtype: inner_dtype.clone(),
            depth: depth.saturating_add(1),
        });
        work.push(NestedValueWork::U64Field {
            name: "dataframe.nested.element.index",
            value: usize_to_u64(element_index, "nested_element_index")?,
        });
        work.push(NestedValueWork::StringField {
            name: "dataframe.nested.element.boundary",
            value: "begin".to_string(),
        });
    }
    Ok(())
}

fn push_struct_value_work(
    writer: &mut HashMaterialWriter,
    work: &mut Vec<NestedValueWork>,
    payload: (Vec<AnyValue<'static>>, Vec<Field>),
    fields: Vec<Field>,
    depth: usize,
    column_name: &str,
    limits: DataFrameDigestLimits,
) -> Result<(), DataFrameDigestError> {
    let (mut values, value_fields) = payload;
    require_nested_collection_length(fields.len(), column_name, limits)?;
    validate_struct_value_fields(&fields, &value_fields, values.len(), column_name)?;
    writer
        .field_str("dataframe.nested.value.tag", "struct")
        .field_u64(
            "dataframe.nested.struct.field_count",
            usize_to_u64(fields.len(), "nested_struct_field_count")?,
        );
    if fields.is_empty() {
        writer.field_str("dataframe.nested.collection.empty", "empty");
    }
    work.push(NestedValueWork::StringField {
        name: "dataframe.nested.value.boundary",
        value: "end".to_string(),
    });
    let mut field_index = fields.len();
    while field_index > 0 {
        field_index = field_index.saturating_sub(1);
        let field = &fields[field_index];
        let Some(value) = values.pop() else {
            return Err(nested_value_error(
                column_name,
                "struct value count changed during canonicalization".to_string(),
            ));
        };
        work.push(NestedValueWork::StringField {
            name: "dataframe.nested.field.boundary",
            value: "end".to_string(),
        });
        work.push(NestedValueWork::Value {
            value,
            dtype: field.dtype().clone(),
            depth: depth.saturating_add(1),
        });
        work.push(NestedValueWork::StringField {
            name: "dataframe.nested.field.dtype",
            value: stable_dataframe_dtype_label_with_limits(field.dtype(), limits)
                .map_err(|error| attach_column_to_dtype_error(error, column_name))?,
        });
        work.push(NestedValueWork::StringField {
            name: "dataframe.nested.field.name",
            value: field.name().as_str().to_string(),
        });
        work.push(NestedValueWork::U64Field {
            name: "dataframe.nested.field.index",
            value: usize_to_u64(field_index, "nested_field_index")?,
        });
        work.push(NestedValueWork::StringField {
            name: "dataframe.nested.field.boundary",
            value: "begin".to_string(),
        });
    }
    Ok(())
}

fn validate_struct_value_fields(
    declared: &[Field],
    actual: &[Field],
    value_count: usize,
    column_name: &str,
) -> Result<(), DataFrameDigestError> {
    if declared.len() != actual.len() || declared.len() != value_count {
        return Err(nested_value_error(
            column_name,
            format!(
                "struct field/value count mismatch: declared={}, actual={}, values={value_count}",
                declared.len(),
                actual.len()
            ),
        ));
    }
    for (declared_field, actual_field) in declared.iter().zip(actual.iter()) {
        if declared_field.name() != actual_field.name()
            || declared_field.dtype() != actual_field.dtype()
        {
            return Err(nested_value_error(
                column_name,
                format!(
                    "struct field mismatch: declared '{}:{}', actual '{}:{}'",
                    declared_field.name(),
                    declared_field.dtype(),
                    actual_field.name(),
                    actual_field.dtype()
                ),
            ));
        }
    }
    Ok(())
}

fn write_nested_scalar_value(
    writer: &mut HashMaterialWriter,
    dtype: &DataType,
    value: AnyValue<'static>,
    column_name: &str,
) -> Result<(), DataFrameDigestError> {
    writer
        .field_str("dataframe.nested.value.tag", "scalar")
        .field_str(
            "dataframe.nested.scalar.dtype",
            &stable_dataframe_dtype_label(dtype)
                .map_err(|error| attach_column_to_dtype_error(error, column_name))?,
        );
    match (dtype, value) {
        (DataType::Boolean, AnyValue::Boolean(value)) => {
            writer.field_bool("dataframe.nested.scalar.bool", value);
        }
        (DataType::Int8, AnyValue::Int8(value)) => {
            writer.field_bytes("dataframe.nested.scalar.bytes", &value.to_le_bytes());
        }
        (DataType::Int16, AnyValue::Int16(value)) => {
            writer.field_bytes("dataframe.nested.scalar.bytes", &value.to_le_bytes());
        }
        (DataType::Int32, AnyValue::Int32(value)) | (DataType::Date, AnyValue::Date(value)) => {
            writer.field_bytes("dataframe.nested.scalar.bytes", &value.to_le_bytes());
        }
        (DataType::Int64, AnyValue::Int64(value))
        | (DataType::Time, AnyValue::Time(value))
        | (DataType::Duration(_), AnyValue::Duration(value, _))
        | (DataType::Datetime(_, _), AnyValue::Datetime(value, _, _))
        | (DataType::Datetime(_, _), AnyValue::DatetimeOwned(value, _, _)) => {
            writer.field_bytes("dataframe.nested.scalar.bytes", &value.to_le_bytes());
        }
        (DataType::Int128, AnyValue::Int128(value))
        | (DataType::Decimal(_, _), AnyValue::Decimal(value, _, _)) => {
            writer.field_bytes("dataframe.nested.scalar.bytes", &value.to_le_bytes());
        }
        (DataType::UInt8, AnyValue::UInt8(value)) => {
            writer.field_bytes("dataframe.nested.scalar.bytes", &value.to_le_bytes());
        }
        (DataType::UInt16, AnyValue::UInt16(value)) => {
            writer.field_bytes("dataframe.nested.scalar.bytes", &value.to_le_bytes());
        }
        (DataType::UInt32, AnyValue::UInt32(value)) => {
            writer.field_bytes("dataframe.nested.scalar.bytes", &value.to_le_bytes());
        }
        (DataType::UInt64, AnyValue::UInt64(value)) => {
            writer.field_bytes("dataframe.nested.scalar.bytes", &value.to_le_bytes());
        }
        (DataType::UInt128, AnyValue::UInt128(value)) => {
            writer.field_bytes("dataframe.nested.scalar.bytes", &value.to_le_bytes());
        }
        (DataType::Float16, AnyValue::Float16(value)) => {
            writer.field_bytes(
                "dataframe.nested.scalar.bytes",
                &value.to_bits().to_le_bytes(),
            );
        }
        (DataType::Float32, AnyValue::Float32(value)) => {
            writer.field_bytes(
                "dataframe.nested.scalar.bytes",
                &value.to_bits().to_le_bytes(),
            );
        }
        (DataType::Float64, AnyValue::Float64(value)) => {
            writer.field_bytes(
                "dataframe.nested.scalar.bytes",
                &value.to_bits().to_le_bytes(),
            );
        }
        (DataType::String, AnyValue::String(value)) => {
            writer.field_str("dataframe.nested.scalar.string", value);
        }
        (DataType::String, AnyValue::StringOwned(value)) => {
            writer.field_str("dataframe.nested.scalar.string", value.as_str());
        }
        (DataType::Binary, AnyValue::Binary(value)) => {
            writer.field_bytes("dataframe.nested.scalar.bytes", value);
        }
        (DataType::Binary, AnyValue::BinaryOwned(value)) => {
            writer.field_bytes("dataframe.nested.scalar.bytes", &value);
        }
        (DataType::Null, AnyValue::Null) => {
            writer.field_str("dataframe.nested.value.tag", "null");
        }
        (dtype, value) => {
            return Err(nested_value_error(
                column_name,
                format!(
                    "scalar dtype mismatch: declared '{}', value '{}'",
                    dtype,
                    value.dtype()
                ),
            ));
        }
    }
    Ok(())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "budget mutation and owned limit diagnostics are not const on the pinned compiler"
    )
)]
fn record_nested_value_visit(
    budget: &mut NestedValueBudget,
    depth: usize,
    column_name: &str,
    limits: DataFrameDigestLimits,
) -> Result<(), DataFrameDigestError> {
    if depth > limits.max_value_depth {
        return Err(nested_limit_error(
            column_name,
            "value_depth",
            depth,
            limits.max_value_depth,
        ));
    }
    let next_count = budget.visited_values.saturating_add(1);
    if next_count > limits.max_total_values {
        return Err(nested_limit_error(
            column_name,
            "total_values",
            next_count,
            limits.max_total_values,
        ));
    }
    budget.visited_values = next_count;
    Ok(())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "owned collection-limit diagnostics are not const on the pinned compiler"
    )
)]
fn require_nested_collection_length(
    actual: usize,
    column_name: &str,
    limits: DataFrameDigestLimits,
) -> Result<(), DataFrameDigestError> {
    if actual > limits.max_collection_length {
        return Err(nested_limit_error(
            column_name,
            "collection_length",
            actual,
            limits.max_collection_length,
        ));
    }
    Ok(())
}

fn nested_limit_error(
    column: &str,
    limit: &'static str,
    actual: usize,
    maximum: usize,
) -> DataFrameDigestError {
    DataFrameDigestError::NestedLimitExceeded {
        column: column.to_string(),
        limit,
        actual,
        maximum,
    }
}

fn nested_value_error(column: &str, reason: String) -> DataFrameDigestError {
    DataFrameDigestError::NestedValueEncoding {
        column: column.to_string(),
        reason,
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "column error enrichment allocates owned strings through non-const APIs"
    )
)]
fn attach_column_to_dtype_error(error: DataFrameDigestError, column: &str) -> DataFrameDigestError {
    match error {
        DataFrameDigestError::UnsupportedDtype { dtype, .. } => {
            DataFrameDigestError::UnsupportedDtype {
                column: column.to_string(),
                dtype,
            }
        }
        DataFrameDigestError::NestedLimitExceeded {
            limit,
            actual,
            maximum,
            ..
        } => DataFrameDigestError::NestedLimitExceeded {
            column: column.to_string(),
            limit,
            actual,
            maximum,
        },
        other => other,
    }
}

/// Stable, explicit labels for DataFrame dtypes supported by the canonical digest.
pub fn stable_dataframe_dtype_label(dtype: &DataType) -> Result<String, DataFrameDigestError> {
    stable_dataframe_dtype_label_with_limits(dtype, DataFrameDigestLimits::default())
}

#[allow(
    unreachable_patterns,
    reason = "private dtype work queues retain a fail-closed fallback for future variants"
)]
fn stable_dataframe_dtype_label_with_limits(
    dtype: &DataType,
    limits: DataFrameDigestLimits,
) -> Result<String, DataFrameDigestError> {
    if let Some(label) = stable_scalar_dtype_label(dtype) {
        return Ok(label);
    }
    if !is_nested_digest_dtype(dtype) {
        return Err(unsupported_digest_dtype(dtype));
    }

    let mut work = vec![DtypeLabelWork::Visit { dtype, depth: 0 }];
    let mut labels = Vec::new();
    let mut visited_nodes = 0_usize;
    while let Some(item) = work.pop() {
        match item {
            DtypeLabelWork::Visit { dtype, depth } => {
                if depth > limits.max_dtype_depth {
                    return Err(nested_limit_error(
                        "",
                        "dtype_depth",
                        depth,
                        limits.max_dtype_depth,
                    ));
                }
                visited_nodes = visited_nodes.saturating_add(1);
                if visited_nodes > limits.max_dtype_nodes {
                    return Err(nested_limit_error(
                        "",
                        "dtype_nodes",
                        visited_nodes,
                        limits.max_dtype_nodes,
                    ));
                }
                if let Some(label) = stable_scalar_dtype_label(dtype) {
                    labels.push(label);
                    continue;
                }
                match dtype {
                    DataType::List(inner) => {
                        work.push(DtypeLabelWork::FinishList);
                        work.push(DtypeLabelWork::Visit {
                            dtype: inner,
                            depth: depth.saturating_add(1),
                        });
                    }
                    DataType::Array(inner, width) => {
                        require_nested_collection_length(*width, "", limits)?;
                        work.push(DtypeLabelWork::FinishArray { width: *width });
                        work.push(DtypeLabelWork::Visit {
                            dtype: inner,
                            depth: depth.saturating_add(1),
                        });
                    }
                    DataType::Struct(fields) => {
                        require_nested_collection_length(fields.len(), "", limits)?;
                        work.push(DtypeLabelWork::FinishStruct { fields });
                        for field in fields.iter().rev() {
                            work.push(DtypeLabelWork::Visit {
                                dtype: field.dtype(),
                                depth: depth.saturating_add(1),
                            });
                        }
                    }
                    _ => return Err(unsupported_digest_dtype(dtype)),
                }
            }
            DtypeLabelWork::FinishList => {
                let inner = pop_dtype_label(&mut labels)?;
                labels.push(format!("list|inner_len={}|{}", inner.len(), inner));
            }
            DtypeLabelWork::FinishArray { width } => {
                let inner = pop_dtype_label(&mut labels)?;
                labels.push(format!(
                    "array|width={width}|inner_len={}|{}",
                    inner.len(),
                    inner
                ));
            }
            DtypeLabelWork::FinishStruct { fields } => {
                let start = labels.len().checked_sub(fields.len()).ok_or_else(|| {
                    nested_value_error("", "missing struct dtype labels".to_string())
                })?;
                let field_labels = labels.split_off(start);
                let mut label = format!("struct|field_count={}|", fields.len());
                for (field, field_label) in fields.iter().zip(field_labels) {
                    let field_name = field.name().as_str();
                    label.push_str(&format!(
                        "field|name_len={}|{}|dtype_len={}|{}|",
                        field_name.len(),
                        field_name,
                        field_label.len(),
                        field_label
                    ));
                }
                labels.push(label);
            }
            _ => {
                return Err(nested_value_error(
                    "",
                    "unknown dtype label work item".to_string(),
                ));
            }
        }
    }
    if labels.len() != 1 {
        return Err(nested_value_error(
            "",
            "canonical dtype traversal produced an invalid result count".to_string(),
        ));
    }
    pop_dtype_label(&mut labels)
}

fn pop_dtype_label(labels: &mut Vec<String>) -> Result<String, DataFrameDigestError> {
    labels
        .pop()
        .ok_or_else(|| nested_value_error("", "missing canonical dtype label".to_string()))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "unsupported dtype diagnostics allocate owned strings through non-const APIs"
    )
)]
fn unsupported_digest_dtype(dtype: &DataType) -> DataFrameDigestError {
    DataFrameDigestError::UnsupportedDtype {
        column: String::new(),
        dtype: dtype.to_string(),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "canonical scalar labels allocate owned strings through non-const formatting APIs"
    )
)]
fn stable_scalar_dtype_label(dtype: &DataType) -> Option<String> {
    match dtype {
        DataType::Null => Some("null".to_string()),
        DataType::Boolean => Some("bool".to_string()),
        DataType::Int8 => Some("i8".to_string()),
        DataType::Int16 => Some("i16".to_string()),
        DataType::Int32 => Some("i32".to_string()),
        DataType::Int64 => Some("i64".to_string()),
        DataType::UInt8 => Some("u8".to_string()),
        DataType::UInt16 => Some("u16".to_string()),
        DataType::UInt32 => Some("u32".to_string()),
        DataType::UInt64 => Some("u64".to_string()),
        DataType::Int128 => Some("i128".to_string()),
        DataType::UInt128 => Some("u128".to_string()),
        DataType::Float16 => Some("f16".to_string()),
        DataType::Float32 => Some("f32".to_string()),
        DataType::Float64 => Some("f64".to_string()),
        DataType::String => Some("string".to_string()),
        DataType::Binary => Some("binary".to_string()),
        DataType::Date => Some("date".to_string()),
        DataType::Time => Some("time".to_string()),
        DataType::Datetime(unit, zone) => Some(format!(
            "datetime:{}:{}",
            stable_time_unit_label(unit),
            zone.as_ref().map_or("none", |value| value.as_str())
        )),
        DataType::Duration(unit) => Some(format!("duration:{}", stable_time_unit_label(unit))),
        // Precision and scale belong to the value: 1.50 at scale 2 is mantissa 150.
        DataType::Decimal(precision, scale) => Some(format!("decimal:{precision}:{scale}")),
        _ => None,
    }
}

const fn stable_time_unit_label(unit: &TimeUnit) -> &'static str {
    match unit {
        TimeUnit::Nanoseconds => "ns",
        TimeUnit::Microseconds => "us",
        TimeUnit::Milliseconds => "ms",
    }
}

#[cfg(test)]
mod hash_tests {
    use super::*;
    use polars::df;
    use polars::prelude::{
        DataFrame, Float64Chunked, Int64Chunked, IntoColumn, ListChunked, NamedFrom, Series,
        StructChunked,
    };

    #[test]
    fn decimal_columns_digest_by_mantissa_and_scale() -> Result<(), Box<dyn std::error::Error>> {
        // Whole numbers cast to DECIMAL(10, scale): 1 at scale 2 is mantissa 100.
        let decimal = |scale: usize, values: &[Option<i64>]| -> Result<DataFrame, Box<dyn std::error::Error>> {
            let typed = Series::new("price".into(), values).cast(&DataType::Decimal(10, scale))?;
            Ok(DataFrame::new(values.len(), vec![typed.into_column()])?)
        };
        let digest = |frame: &DataFrame| dataframe_content_digest(frame).map(|digest| format!("{digest:?}"));
        let first = decimal(2, &[Some(150), None, Some(-7)])?;
        assert!(matches!(first.column("price")?.dtype(), DataType::Decimal(10, 2)), "{:?}", first.column("price")?.dtype());
        // Equal frames agree; the same mantissas at another scale are other values.
        assert_eq!(digest(&first)?, digest(&decimal(2, &[Some(150), None, Some(-7)])?)?);
        assert_ne!(digest(&first)?, digest(&decimal(3, &[Some(150), None, Some(-7)])?)?);
        assert_ne!(digest(&first)?, digest(&decimal(2, &[Some(151), None, Some(-7)])?)?);
        Ok(())
    }

    const FIRST_VALUE: i64 = 1;
    const SECOND_VALUE: i64 = 2;
    const FIRST_FLOAT_VALUE: f64 = 1.0;
    const SECOND_FLOAT_VALUE: f64 = 2.0;
    const SCALAR_DIGEST_VECTOR: &str =
        "74293925cd07ba712d71ee3669f0c3c59e7041ee96745e0fa11871f1e76a4526";
    const SCALAR_LEGACY_HINT_VECTOR: u64 = 8_370_284_216_961_186_417;
    const NESTED_ROW_COUNT: usize = 2;
    const NESTED_FIELD_COUNT: usize = 2;
    const ARRAY_WIDTH: usize = 2;
    const TIGHT_NESTED_LIMIT: usize = 1;
    const NESTED_LIST_DIGEST_VECTOR: &str =
        "fb6c0b0028b31fafbd764fb91d59c4dc2acd5c1a196325f80503b3d5fbbc9de4";
    // Changing an existing encoding is a format change: bump the canonicalization label and
    // EXECUTION_RECEIPT_SCHEMA_VERSION. A new encoding for a dtype that failed closed needs none.
    const MIXED_SCALAR_DIGEST_VECTOR: &str =
        "7714e6268681bbc94817b0d881af2b6406d3a374dbf01ca402e3b780231b995a";
    const MIXED_ROW_COUNT: usize = 2;
    const DATE_DAYS: i32 = 19_000;
    const TEMPORAL_TICKS: i64 = 86_399_000_000_000;
    const NAN_PAYLOAD_F64_BITS: u64 = 0x7ff0_0000_0000_0001;
    const NAN_PAYLOAD_F32_BITS: u32 = 0x7f80_0001;
    const GARBAGE_ROW_COUNT: usize = 3;
    const GARBAGE_VALUE: i64 = 0x5eed_dead_beef;
    const PARALLEL_TEST_WORKERS: usize = 4;
    const LARGE_FRAME_ROWS: i64 = 400_000;
    const LARGE_FIRST_CHUNK_ROWS: i64 = 100_003;
    const LARGE_NULL_EVERY: i64 = 7;

    #[test]
    fn node_config_hash_is_derived_from_full_digest() {
        let mut node = Node::new(NodeId::try_from("node_1").expect("valid fixture ID"), "Config node");
        node.transformations.push(Transformation::new(
            "uppercase",
            "customer",
            "Uppercase customer",
        ));
        node.validations.push(
            Validation::new(
                "customer present",
                "customer IS NOT NULL",
                "customer required",
            )
            .with_mode(ValidationMode::Fail),
        );

        let digest = node.config_digest();
        let expected =
            legacy_u64_from_digest(&digest).expect("full node config digest should derive hint");

        assert_eq!(node.config_hash(), expected);
        assert_eq!(digest.domain, FingerprintDomain::NodeConfig.as_str());
    }

    #[test]
    fn node_config_digest_changes_when_validation_mode_changes() {
        let mut warn_node = Node::new(NodeId::try_from("node_1").expect("valid fixture ID"), "Config node");
        warn_node.validations.push(
            Validation::new(
                "customer present",
                "customer IS NOT NULL",
                "customer required",
            )
            .with_mode(ValidationMode::Warn),
        );
        let mut fail_node = warn_node.clone();
        fail_node.validations[0].mode = ValidationMode::Fail;

        assert_ne!(
            warn_node.config_digest().digest,
            fail_node.config_digest().digest
        );
    }

    #[test]
    fn dataframe_digest_is_stable_for_identical_content_and_derived_legacy_hint()
    -> Result<(), Box<dyn std::error::Error>> {
        let first = sample_dataframe()?;
        let second = sample_dataframe()?;

        let digest = dataframe_content_digest(&first)?;
        let legacy_hint = legacy_u64_from_digest(&digest)?;

        assert_eq!(digest.digest, SCALAR_DIGEST_VECTOR);
        assert_eq!(legacy_hint, SCALAR_LEGACY_HINT_VECTOR);
        assert_eq!(digest, dataframe_content_digest(&second)?);
        assert_eq!(hash_dataframe(&first), legacy_hint);
        assert_eq!(try_hash_dataframe(&first)?, legacy_hint);
        assert_eq!(digest.domain, FingerprintDomain::DataFrame.as_str());
        assert_eq!(
            digest.canonicalization,
            DATAFRAME_TYPED_COLUMNS_CANONICALIZATION
        );
        Ok(())
    }

    #[test]
    fn dataframe_digest_separates_values_dtypes_and_column_order()
    -> Result<(), Box<dyn std::error::Error>> {
        let base = sample_dataframe()?;
        let changed_value = df!("name" => &["a", "b"], "value" => &[FIRST_VALUE, FIRST_VALUE])?;
        let changed_dtype =
            df!("name" => &["a", "b"], "value" => &[FIRST_FLOAT_VALUE, SECOND_FLOAT_VALUE])?;
        let changed_order = df!("value" => &[FIRST_VALUE, SECOND_VALUE], "name" => &["a", "b"])?;

        let base_digest = dataframe_content_digest(&base)?.digest;

        assert_ne!(
            base_digest,
            dataframe_content_digest(&changed_value)?.digest
        );
        assert_ne!(
            base_digest,
            dataframe_content_digest(&changed_dtype)?.digest
        );
        assert_ne!(
            base_digest,
            dataframe_content_digest(&changed_order)?.digest
        );
        Ok(())
    }

    #[test]
    fn dataframe_digest_separates_null_empty_string_and_absent_values()
    -> Result<(), Box<dyn std::error::Error>> {
        let null_value = df!("text" => &[Some("a"), None::<&str>])?;
        let empty_value = df!("text" => &["a", ""])?;
        let absent_row = df!("text" => &["a"])?;
        let absent_column = DataFrame::empty();

        let digests = [
            dataframe_content_digest(&null_value)?.digest,
            dataframe_content_digest(&empty_value)?.digest,
            dataframe_content_digest(&absent_row)?.digest,
            dataframe_content_digest(&absent_column)?.digest,
        ];

        for (index, digest) in digests.iter().enumerate() {
            for other in &digests[index + 1..] {
                assert_ne!(digest, other);
            }
        }
        Ok(())
    }

    #[test]
    fn dataframe_digest_is_independent_of_chunk_layout() -> Result<(), Box<dyn std::error::Error>> {
        let mut chunked = df!(
            "int" => &[Some(FIRST_VALUE), None],
            "float" => &[Some(FIRST_FLOAT_VALUE), None],
            "text" => &[Some("a"), None],
            "flag" => &[Some(true), None]
        )?;
        chunked.vstack_mut(&df!(
            "int" => &[Some(SECOND_VALUE)],
            "float" => &[Some(f64::NAN)],
            "text" => &[Some("c")],
            "flag" => &[Some(false)]
        )?)?;
        let contiguous = df!(
            "int" => &[Some(FIRST_VALUE), None, Some(SECOND_VALUE)],
            "float" => &[Some(FIRST_FLOAT_VALUE), None, Some(f64::NAN)],
            "text" => &[Some("a"), None, Some("c")],
            "flag" => &[Some(true), None, Some(false)]
        )?;
        let mut rechunked = chunked.clone();
        rechunked.rechunk_mut();

        assert!(chunked.max_n_chunks() > 1);
        assert_eq!(rechunked.max_n_chunks(), 1);
        let expected = dataframe_content_digest(&contiguous)?;
        assert_eq!(dataframe_content_digest(&chunked)?, expected);
        assert_eq!(dataframe_content_digest(&rechunked)?, expected);
        Ok(())
    }

    #[test]
    fn dataframe_digest_canonicalizes_nan_and_keeps_signed_zero()
    -> Result<(), Box<dyn std::error::Error>> {
        let payload_f64 = f64::from_bits(NAN_PAYLOAD_F64_BITS);
        let payload_f32 = f32::from_bits(NAN_PAYLOAD_F32_BITS);
        assert!(payload_f64.is_nan() && payload_f64.to_bits() != f64::NAN.to_bits());
        assert!(payload_f32.is_nan() && payload_f32.to_bits() != f32::NAN.to_bits());
        let quiet = df!("x" => &[f64::NAN], "y" => &[f32::NAN])?;
        let payload = df!("x" => &[payload_f64], "y" => &[payload_f32])?;
        let negative = df!("x" => &[-f64::NAN], "y" => &[-f32::NAN])?;
        let positive_zero = df!("x" => &[0.0_f64], "y" => &[0.0_f32])?;
        let negative_zero_f64 = df!("x" => &[-0.0_f64], "y" => &[0.0_f32])?;
        let negative_zero_f32 = df!("x" => &[0.0_f64], "y" => &[-0.0_f32])?;

        let nan_digest = dataframe_content_digest(&quiet)?;
        let zero_digest = dataframe_content_digest(&positive_zero)?.digest;

        assert_eq!(dataframe_content_digest(&payload)?, nan_digest);
        assert_eq!(dataframe_content_digest(&negative)?, nan_digest);
        assert_ne!(
            dataframe_content_digest(&negative_zero_f64)?.digest,
            zero_digest
        );
        assert_ne!(
            dataframe_content_digest(&negative_zero_f32)?.digest,
            zero_digest
        );
        Ok(())
    }

    #[test]
    fn typed_dataframe_digest_pins_every_scalar_dtype_encoding()
    -> Result<(), Box<dyn std::error::Error>> {
        let frame = mixed_scalar_dtype_dataframe()?;

        let digest = dataframe_content_digest(&frame)?;

        assert_eq!(digest.digest, MIXED_SCALAR_DIGEST_VECTOR);
        Ok(())
    }

    #[test]
    fn dataframe_digest_ignores_values_under_null_slots() -> Result<(), Box<dyn std::error::Error>>
    {
        let mask = Int64Chunked::new(
            "mask".into(),
            &[Some(FIRST_VALUE), None, Some(SECOND_VALUE)],
        );
        let validity = mask
            .downcast_iter()
            .next()
            .and_then(|array| array.validity().cloned());
        assert!(validity.is_some());
        let frame_with = |hidden: i64, hidden_float: f64| {
            let ints = Int64Chunked::new("int".into(), &[FIRST_VALUE, hidden, SECOND_VALUE])
                .with_validity(validity.clone());
            let floats = Float64Chunked::new(
                "float".into(),
                &[FIRST_FLOAT_VALUE, hidden_float, SECOND_FLOAT_VALUE],
            )
            .with_validity(validity.clone());
            DataFrame::new(
                GARBAGE_ROW_COUNT,
                vec![ints.into_column(), floats.into_column()],
            )
        };
        let zeroed = frame_with(0, 0.0)?;
        let garbage = frame_with(GARBAGE_VALUE, f64::NAN)?;

        assert_eq!(garbage.column("int")?.null_count(), 1);
        assert_eq!(garbage.column("float")?.null_count(), 1);
        assert_eq!(
            dataframe_content_digest(&garbage)?,
            dataframe_content_digest(&zeroed)?
        );
        Ok(())
    }

    #[test]
    fn parallel_and_sequential_column_digests_match() -> Result<(), Box<dyn std::error::Error>> {
        let limits = DataFrameDigestLimits::default();
        let mixed = mixed_scalar_dtype_dataframe()?;
        let sequential = dataframe_digest_with_workers(&mixed, limits, 1)?;
        for workers in [2, PARALLEL_TEST_WORKERS] {
            assert_eq!(
                dataframe_digest_with_workers(&mixed, limits, workers)?,
                sequential
            );
        }

        let mut chunked = large_nullable_dataframe(0, LARGE_FIRST_CHUNK_ROWS)?;
        chunked.vstack_mut(&large_nullable_dataframe(
            LARGE_FIRST_CHUNK_ROWS,
            LARGE_FRAME_ROWS,
        )?)?;
        let mut rechunked = chunked.clone();
        rechunked.rechunk_mut();
        assert!(chunked.max_n_chunks() > 1);
        assert!(chunked.width() * chunked.height() > column_digest::PARALLEL_DIGEST_MIN_CELLS);
        assert!(chunked.height() > column_digest::SEGMENT_ROWS);
        let expected = dataframe_digest_with_workers(&rechunked, limits, 1)?;
        assert_eq!(dataframe_content_digest(&chunked)?, expected);
        assert_eq!(
            dataframe_digest_with_workers(&chunked, limits, 1)?,
            expected
        );
        assert_eq!(dataframe_content_digest(&rechunked)?, expected);
        Ok(())
    }

    fn large_nullable_dataframe(
        start: i64,
        end: i64,
    ) -> Result<DataFrame, polars::error::PolarsError> {
        let ints: Vec<Option<i64>> = (start..end)
            .map(|row| (row % LARGE_NULL_EVERY != 0).then_some(row))
            .collect();
        let texts: Vec<Option<String>> = (start..end)
            .map(|row| (row % LARGE_NULL_EVERY != 1).then(|| format!("row-{row}")))
            .collect();
        let floats: Vec<f64> = (start..end).map(|row| row as f64 / 3.0).collect();
        df!("int" => &ints, "text" => &texts, "float" => &floats)
    }

    #[test]
    fn stable_dtype_labels_encode_nested_types_deterministically() {
        let dtype = DataType::Struct(vec![
            Field::new("items".into(), DataType::List(Box::new(DataType::String))),
            Field::new(
                "pair".into(),
                DataType::Array(Box::new(DataType::Int64), ARRAY_WIDTH),
            ),
        ]);

        let first = stable_dataframe_dtype_label(&dtype).expect("nested dtype should encode");
        let second = stable_dataframe_dtype_label(&dtype).expect("nested dtype should repeat");

        assert_eq!(first, second);
        assert!(first.contains(&format!("field_count={NESTED_FIELD_COUNT}")));
        assert!(first.contains("name_len=5|items"));
        assert!(first.contains(&format!("array|width={ARRAY_WIDTH}")));
    }

    #[test]
    fn nested_list_digest_is_stable_and_order_sensitive() -> Result<(), Box<dyn std::error::Error>>
    {
        let first = list_dataframe(vec![
            Some(integer_series(&[FIRST_VALUE, SECOND_VALUE])),
            Some(integer_series(&[SECOND_VALUE, FIRST_VALUE])),
        ])?;
        let equivalent = first.clone();
        let reordered = list_dataframe(vec![
            Some(integer_series(&[SECOND_VALUE, FIRST_VALUE])),
            Some(integer_series(&[SECOND_VALUE, FIRST_VALUE])),
        ])?;

        let digest = dataframe_content_digest(&first)?;

        assert_eq!(digest.digest, NESTED_LIST_DIGEST_VECTOR);
        assert_eq!(digest, dataframe_content_digest(&equivalent)?);
        assert_ne!(digest.digest, dataframe_content_digest(&reordered)?.digest);
        Ok(())
    }

    #[test]
    fn nested_null_empty_and_value_states_have_distinct_digests()
    -> Result<(), Box<dyn std::error::Error>> {
        let null_list = list_dataframe(vec![
            None,
            Some(integer_series(&[FIRST_VALUE, SECOND_VALUE])),
        ])?;
        let empty_list = list_dataframe(vec![
            Some(Series::new_empty("".into(), &DataType::Int64)),
            Some(integer_series(&[FIRST_VALUE, SECOND_VALUE])),
        ])?;
        let changed_value = list_dataframe(vec![
            Some(integer_series(&[FIRST_VALUE])),
            Some(integer_series(&[FIRST_VALUE, SECOND_VALUE])),
        ])?;

        let null_digest = dataframe_content_digest(&null_list)?.digest;

        assert_ne!(null_digest, dataframe_content_digest(&empty_list)?.digest);
        assert_ne!(
            null_digest,
            dataframe_content_digest(&changed_value)?.digest
        );
        assert_ne!(
            dataframe_content_digest(&empty_list)?.digest,
            dataframe_content_digest(&changed_value)?.digest
        );
        Ok(())
    }

    #[test]
    fn nested_struct_field_name_and_order_change_digest() -> Result<(), Box<dyn std::error::Error>>
    {
        let base = struct_dataframe("name", false)?;
        let changed_name = struct_dataframe("label", false)?;
        let changed_order = struct_dataframe("name", true)?;

        let base_digest = dataframe_content_digest(&base)?.digest;

        assert_ne!(base_digest, dataframe_content_digest(&changed_name)?.digest);
        assert_ne!(
            base_digest,
            dataframe_content_digest(&changed_order)?.digest
        );
        Ok(())
    }

    #[test]
    fn fixed_size_array_digest_is_supported() -> Result<(), Box<dyn std::error::Error>> {
        let lists = list_dataframe(vec![
            Some(integer_series(&[FIRST_VALUE, SECOND_VALUE])),
            Some(integer_series(&[SECOND_VALUE, FIRST_VALUE])),
        ])?;
        let array = lists
            .column("items")?
            .cast(&DataType::Array(Box::new(DataType::Int64), ARRAY_WIDTH))?;
        let frame = DataFrame::new(NESTED_ROW_COUNT, vec![array])?;

        let first = dataframe_content_digest(&frame)?;
        let second = dataframe_content_digest(&frame)?;

        assert_eq!(first, second);
        Ok(())
    }

    #[test]
    fn nested_digest_limits_fail_with_column_context() -> Result<(), Box<dyn std::error::Error>> {
        let frame = list_dataframe(vec![
            Some(integer_series(&[FIRST_VALUE, SECOND_VALUE])),
            Some(integer_series(&[SECOND_VALUE, FIRST_VALUE])),
        ])?;
        let defaults = DataFrameDigestLimits::default();
        let limit_cases = [
            DataFrameDigestLimits {
                max_dtype_depth: 0,
                ..defaults
            },
            DataFrameDigestLimits {
                max_value_depth: 0,
                ..defaults
            },
            DataFrameDigestLimits {
                max_total_values: TIGHT_NESTED_LIMIT,
                ..defaults
            },
            DataFrameDigestLimits {
                max_collection_length: TIGHT_NESTED_LIMIT,
                ..defaults
            },
        ];

        for limits in limit_cases {
            let error = dataframe_content_digest_with_limits(&frame, limits)
                .expect_err("tight nested limit must fail closed");
            assert!(matches!(
                error,
                DataFrameDigestError::NestedLimitExceeded { ref column, .. }
                    if column == "items"
            ));
        }
        Ok(())
    }

    #[test]
    fn stable_dtype_labels_still_reject_unknown_variants() {
        let error = stable_dataframe_dtype_label(&DataType::BinaryOffset)
            .expect_err("unknown canonical dtype must fail closed");

        assert!(matches!(
            error,
            DataFrameDigestError::UnsupportedDtype { .. }
        ));
    }

    fn integer_series(values: &[i64]) -> Series {
        Series::new("".into(), values)
    }

    fn list_dataframe(rows: Vec<Option<Series>>) -> Result<DataFrame, polars::error::PolarsError> {
        let mut lists: ListChunked = rows.into_iter().collect();
        lists.rename("items".into());
        DataFrame::new(NESTED_ROW_COUNT, vec![lists.into_column()])
    }

    fn struct_dataframe(
        first_field_name: &str,
        reverse_fields: bool,
    ) -> Result<DataFrame, polars::error::PolarsError> {
        let names = Series::new(first_field_name.into(), &["alpha", "beta"]);
        let values = Series::new("value".into(), &[FIRST_VALUE, SECOND_VALUE]);
        let fields = if reverse_fields {
            vec![values, names]
        } else {
            vec![names, values]
        };
        let column = StructChunked::from_series("object".into(), NESTED_ROW_COUNT, fields.iter())?
            .into_column();
        DataFrame::new(NESTED_ROW_COUNT, vec![column])
    }

    fn sample_dataframe() -> Result<DataFrame, polars::error::PolarsError> {
        df!("name" => &["a", "b"], "value" => &[FIRST_VALUE, SECOND_VALUE])
    }

    fn mixed_scalar_dtype_dataframe() -> Result<DataFrame, polars::error::PolarsError> {
        let columns = vec![
            Series::new("bool".into(), &[Some(true), None]),
            Series::new("i8".into(), &[Some(i32::from(i8::MIN)), None]).cast(&DataType::Int8)?,
            Series::new("i16".into(), &[Some(i32::from(i16::MIN)), None]).cast(&DataType::Int16)?,
            Series::new("i32".into(), &[Some(i32::MIN), None]),
            Series::new("i64".into(), &[Some(i64::MIN), None]),
            Series::new("i128".into(), &[Some(i128::MIN), None]),
            Series::new("u32".into(), &[Some(u32::MAX), None]),
            Series::new("u64".into(), &[Some(u64::MAX), None]),
            Series::new("f32".into(), &[Some(-0.0_f32), Some(f32::NAN)]),
            Series::new("f64".into(), &[Some(f64::INFINITY), None]),
            Series::new("text".into(), &[Some("héllo"), None]),
            Series::new("bin".into(), &[Some("raw"), None]).cast(&DataType::Binary)?,
            Series::new("date".into(), &[Some(DATE_DAYS), None]).cast(&DataType::Date)?,
            Series::new("datetime".into(), &[Some(TEMPORAL_TICKS), None])
                .cast(&DataType::Datetime(TimeUnit::Microseconds, None))?,
            Series::new("duration".into(), &[Some(TEMPORAL_TICKS), None])
                .cast(&DataType::Duration(TimeUnit::Milliseconds))?,
            Series::new("time".into(), &[Some(TEMPORAL_TICKS), None]).cast(&DataType::Time)?,
            Series::full_null("none".into(), MIXED_ROW_COUNT, &DataType::Null),
        ];
        DataFrame::new(
            MIXED_ROW_COUNT,
            columns.into_iter().map(IntoColumn::into_column).collect(),
        )
    }
}
