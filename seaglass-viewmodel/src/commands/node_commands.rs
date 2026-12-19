//! Commands for node operations
//!
//! Imperative shell: node creation, deletion, and property mutation commands.

use super::{kernel_graph_adapter, utils, Command, CommandError, CommandResult};

use crate::state_access::StateAccess;
use crate::{impl_command, with_node_mut};
use chrono::{DateTime, Utc};
use seaglass_kernel::editor::Position;
use seaglass_kernel::pipeline::InputSource;
use seaglass_types::pipeline::{Node, Pipeline};
use seaglass_ui_model::history::HistoryActionType;
use seaglass_validation_core::validation::{
    preflight_schema_compatibility, SchemaCompatibilityDecision, SchemaCompatibilityPolicy,
    SchemaCompatibilityPreflight,
};
use std::any::Any;

// Use web_time for WASM compatibility
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;
#[cfg(target_arch = "wasm32")]
use web_time::Instant;

/// Command to select or clear a node selection.
pub struct SelectNodeCommand {
    node_id: Option<String>,
    created_at: DateTime<Utc>,
}

impl SelectNodeCommand {
    pub fn select_at(node_id: String, created_at: DateTime<Utc>) -> Self {
        Self {
            node_id: Some(node_id),
            created_at,
        }
    }

    pub fn clear_at(created_at: DateTime<Utc>) -> Self {
        Self {
            node_id: None,
            created_at,
        }
    }

    fn execute_impl(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        let pipeline = state.write();
        if let Some(node_id) = &self.node_id {
            if pipeline.select_node(node_id) {
                return Ok(());
            }
            return Err(CommandError::InvalidState(format!(
                "Node {node_id} not found"
            )));
        }
        pipeline.clear_selection();
        Ok(())
    }
}

impl std::fmt::Debug for SelectNodeCommand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SelectNodeCommand")
            .field("node_id", &self.node_id)
            .finish_non_exhaustive()
    }
}

impl Command for SelectNodeCommand {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn description(&self) -> String {
        "Select Node".to_string()
    }

    fn execute(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        self.execute_impl(state)
    }

    fn timestamp(&self) -> DateTime<Utc> {
        self.created_at
    }

    fn action_type(&self) -> HistoryActionType {
        HistoryActionType::NodeModified
    }

    fn affected_node_id(&self) -> Option<String> {
        self.node_id.clone()
    }
}

/// Command to add a node
pub struct AddNodeCommand {
    node: Node,
    created_at: DateTime<Utc>,
}

impl AddNodeCommand {
    pub fn new_at(node: Node, created_at: DateTime<Utc>) -> Self {
        Self { node, created_at }
    }

    fn execute_impl(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        let pipeline = state.write();
        kernel_graph_adapter::add_node(pipeline, &self.node)
    }
}

impl_command!(AddNodeCommand, "Add Node");

/// Command to delete a node
pub struct DeleteNodeCommand {
    node_id: String,
    created_at: DateTime<Utc>,
}

impl DeleteNodeCommand {
    pub fn new_at(node_id: &str, created_at: DateTime<Utc>) -> Self {
        Self {
            node_id: node_id.to_string(),
            created_at,
        }
    }

    fn execute_impl(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        debug_assert!(!self.node_id.is_empty(), "Node ID cannot be empty");

        let pipeline = state.write();

        let public_node_index = pipeline.find_node_index(&self.node_id).ok_or_else(|| {
            CommandError::InvalidState(format!("Node {} not found", self.node_id))
        })?;
        let node_index = usize::try_from(public_node_index).map_err(|_| {
            CommandError::InvalidState(format!("Node index {public_node_index} does not fit usize"))
        })?;

        pipeline.pipeline.remove(node_index);

        // Update dependent nodes' input sources
        for node in &mut pipeline.pipeline {
            if node.input_source.get_node_id() == Some(self.node_id.as_str()) {
                node.input_source = InputSource::File;
                node.dirty = true;
            }
            if node
                .join_source
                .as_ref()
                .is_some_and(|source| source.get_node_id() == Some(self.node_id.as_str()))
            {
                node.join_source = None;
                node.dirty = true;
            }
        }
        pipeline.force_rebuild_index();

        Ok(())
    }
}

impl_command!(DeleteNodeCommand, "Delete Node");

/// Command to update node position
pub struct MoveNodeCommand {
    node_id: String,
    new_position: (f64, f64),
    /// Timestamp for merge window (merges within 500ms)
    timestamp: Instant,
    created_at: DateTime<Utc>,
}

impl Clone for MoveNodeCommand {
    fn clone(&self) -> Self {
        Self {
            node_id: self.node_id.clone(),
            new_position: self.new_position,
            timestamp: self.timestamp,
            created_at: self.created_at,
        }
    }
}

impl MoveNodeCommand {
    pub fn new_at(
        node_id: &str,
        new_position: (f64, f64),
        now: Instant,
        created_at: DateTime<Utc>,
    ) -> Self {
        Self {
            node_id: node_id.to_string(),
            new_position,
            timestamp: now,
            created_at,
        }
    }

    fn execute_impl(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        let pipeline = state.write();
        let new_position = Position {
            x: self.new_position.0 as f32,
            y: self.new_position.1 as f32,
        };
        kernel_graph_adapter::move_node(pipeline, &self.node_id, new_position)
    }

    /// Check if this move can be merged with another move of the same node
    pub fn can_merge_with(&self, other: &MoveNodeCommand) -> bool {
        self.node_id == other.node_id && self.timestamp.elapsed().as_millis() < 500
    }
}

impl std::fmt::Debug for MoveNodeCommand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MoveNodeCommand")
            .field("node_id", &self.node_id)
            .field("new_position", &self.new_position)
            .finish_non_exhaustive()
    }
}

impl Command for MoveNodeCommand {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn can_merge(&self, other: &dyn Command) -> bool {
        if let Some(other_move) = other.as_any().downcast_ref::<MoveNodeCommand>() {
            self.can_merge_with(other_move)
        } else {
            false
        }
    }

    fn merge(&mut self, mut other: Box<dyn Command>) -> Result<(), Box<dyn Command>> {
        if let Some(other_move) = other.as_any_mut().downcast_mut::<MoveNodeCommand>() {
            self.new_position = other_move.new_position;
            self.timestamp = other_move.timestamp;
            Ok(())
        } else {
            Err(other)
        }
    }

    fn description(&self) -> String {
        "Move Node".to_string()
    }

    fn execute(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        self.execute_impl(state)
    }

    fn timestamp(&self) -> DateTime<Utc> {
        self.created_at
    }
}

/// Command to create a connection between nodes
pub struct CreateConnectionCommand {
    from_node_id: String,
    to_node_id: String,
    /// If true, creates `InputSource::NodeUnmatched` instead of `InputSource::Node`.
    unmatched: bool,
    schema_preflight: Option<ConnectionSchemaPreflight>,
    last_schema_preflight: Option<SchemaCompatibilityPreflight>,
    created_at: DateTime<Utc>,
}

struct ConnectionSchemaPreflight {
    decision: SchemaCompatibilityDecision,
    policy: SchemaCompatibilityPolicy,
}

impl CreateConnectionCommand {
    pub fn new_at(from_node_id: &str, to_node_id: &str, created_at: DateTime<Utc>) -> Self {
        Self {
            from_node_id: from_node_id.to_string(),
            to_node_id: to_node_id.to_string(),
            unmatched: false,
            schema_preflight: None,
            last_schema_preflight: None,
            created_at,
        }
    }

    pub fn new_unmatched_at(
        from_node_id: &str,
        to_node_id: &str,
        created_at: DateTime<Utc>,
    ) -> Self {
        Self {
            from_node_id: from_node_id.to_string(),
            to_node_id: to_node_id.to_string(),
            unmatched: true,
            schema_preflight: None,
            last_schema_preflight: None,
            created_at,
        }
    }

    pub fn new_with_schema_preflight_at(
        from_node_id: &str,
        to_node_id: &str,
        decision: SchemaCompatibilityDecision,
        policy: SchemaCompatibilityPolicy,
        created_at: DateTime<Utc>,
    ) -> Self {
        let mut command = Self::new_at(from_node_id, to_node_id, created_at);
        command.schema_preflight = Some(ConnectionSchemaPreflight { decision, policy });
        command
    }

    pub fn last_schema_preflight(&self) -> Option<&SchemaCompatibilityPreflight> {
        self.last_schema_preflight.as_ref()
    }

    fn execute_impl(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        self.apply_schema_preflight()?;

        let pipeline = state.write();
        kernel_graph_adapter::connect_nodes(
            pipeline,
            kernel_graph_adapter::KernelConnection {
                source_node_id: &self.from_node_id,
                target_node_id: &self.to_node_id,
                unmatched: self.unmatched,
            },
        )
    }

    fn apply_schema_preflight(&mut self) -> CommandResult {
        let Some(schema_preflight) = &self.schema_preflight else {
            return Ok(());
        };

        let result =
            preflight_schema_compatibility(&schema_preflight.decision, schema_preflight.policy);
        let allows_mutation = result.allows_mutation;
        let message = result.message.clone();
        self.last_schema_preflight = Some(result);

        if allows_mutation {
            return Ok(());
        }

        Err(CommandError::InvalidState(message))
    }
}

impl_command!(CreateConnectionCommand, "Create Connection");

/// Command to delete a connection (reset node to original source)
pub struct DeleteConnectionCommand {
    node_id: String,
    created_at: DateTime<Utc>,
}

impl DeleteConnectionCommand {
    pub fn new_at(node_id: &str, created_at: DateTime<Utc>) -> Self {
        Self {
            node_id: node_id.to_string(),
            created_at,
        }
    }

    fn execute_impl(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        let pipeline = state.write();

        with_node_mut!(pipeline, &self.node_id, |node: &mut Node| {
            match &node.input_source {
                InputSource::Node(_) | InputSource::NodeUnmatched(_) => {
                    node.input_source = InputSource::Original;
                    Ok(())
                }
                _ => Err(CommandError::InvalidState(
                    "Node has no connection to delete".to_string(),
                )),
            }
        })?;

        Ok(())
    }
}

impl_command!(DeleteConnectionCommand, "Delete Connection");

/// Command to change a node's input source
pub struct ChangeNodeInputSourceCommand {
    node_id: String,
    new_input_source: InputSource,
    executed: bool,
    /// Timestamp for merge window (merges within 500ms)
    timestamp: Instant,
    created_at: DateTime<Utc>,
}

impl ChangeNodeInputSourceCommand {
    pub fn new_at(
        node_id: &str,
        new_input_source: InputSource,
        now: Instant,
        created_at: DateTime<Utc>,
    ) -> Self {
        Self {
            node_id: node_id.to_string(),
            new_input_source,
            executed: false,
            timestamp: now,
            created_at,
        }
    }

    fn execute_impl(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        utils::check_not_executed(self.executed)?;

        let pipeline = state.write();

        // Validate the selected port before changing any pipeline state.
        if let Some(source_node_id) = self.new_input_source.get_node_id() {
            kernel_graph_adapter::validate_connection(
                pipeline,
                &kernel_graph_adapter::KernelConnection {
                    source_node_id,
                    target_node_id: &self.node_id,
                    unmatched: self.new_input_source.is_unmatched(),
                },
            )?;
        }

        with_node_mut!(pipeline, &self.node_id, |node: &mut Node| {
            node.input_source = self.new_input_source.clone();
            Ok(())
        })?;

        self.executed = true;
        Ok(())
    }

    fn description(&self) -> String {
        format!(
            "Change input source to {}",
            self.new_input_source.display_string()
        )
    }
}

/// Command to change a node's join source.
pub struct ChangeJoinSourceCommand {
    node_id: String,
    new_join_source: Option<InputSource>,
    previous_join_source: Option<InputSource>,
    changed: bool,
    created_at: DateTime<Utc>,
}

impl ChangeJoinSourceCommand {
    pub fn new_at(
        node_id: &str,
        new_join_source: Option<InputSource>,
        created_at: DateTime<Utc>,
    ) -> Self {
        Self {
            node_id: node_id.to_string(),
            new_join_source,
            previous_join_source: None,
            changed: false,
            created_at,
        }
    }

    fn execute_impl(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        let pipeline = state.write();
        validate_join_source_change(pipeline, &self.node_id, self.new_join_source.as_ref())?;

        let previous_join_source = utils::find_node(pipeline, &self.node_id)?
            .join_source
            .clone();
        self.changed = previous_join_source != self.new_join_source;
        self.previous_join_source = previous_join_source;

        if !self.changed {
            return Ok(());
        }

        with_node_mut!(pipeline, &self.node_id, |node: &mut Node| {
            node.join_source = self.new_join_source.clone();
            Ok(())
        })
    }

    fn description(&self) -> String {
        format!(
            "Change join source to {}",
            join_source_description(&self.new_join_source)
        )
    }
}

fn join_source_description(join_source: &Option<InputSource>) -> String {
    match join_source {
        Some(source) => source.display_string(),
        None => "none".to_string(),
    }
}

fn validate_join_source_change(
    pipeline: &Pipeline,
    target_node_id: &str,
    new_join_source: Option<&InputSource>,
) -> CommandResult {
    let target = utils::find_node(pipeline, target_node_id)?;

    let Some(join_source) = new_join_source else {
        return Ok(());
    };
    let target_roles = seaglass_kernel::editor::node_port_role_facts(&target.durable_spec())
        .map_err(|error| CommandError::InvalidState(error.to_string()))?;
    if !target_roles.join_input {
        return Err(CommandError::InvalidState(format!(
            "Node {target_node_id} has no enabled Join input"
        )));
    }
    let Some(source_node_id) = join_source.get_node_id() else {
        return Err(CommandError::InvalidState(format!(
            "Join source must reference a node, got {}",
            join_source.as_str()
        )));
    };
    if source_node_id == target_node_id {
        return Err(CommandError::InvalidState(format!(
            "Join source cannot reference target node {target_node_id}"
        )));
    }
    let source = utils::find_node(pipeline, source_node_id).map_err(|_| {
        CommandError::InvalidState(format!("Join source node {source_node_id} not found"))
    })?;
    let source_roles = seaglass_kernel::editor::node_port_role_facts(&source.durable_spec())
        .map_err(|error| CommandError::InvalidState(error.to_string()))?;
    if !source_roles.matched_output
        || (join_source.is_unmatched() && !source_roles.unmatched_output)
    {
        return Err(CommandError::InvalidState(format!(
            "Node {source_node_id} does not expose the requested output port"
        )));
    }

    if join_source_would_cycle(&pipeline.pipeline, target_node_id, join_source) {
        return Err(CommandError::InvalidState(
            "Join source would create a circular dependency".to_string(),
        ));
    }

    Ok(())
}

fn join_source_would_cycle(
    nodes: &[Node],
    target_node_id: &str,
    join_source: &InputSource,
) -> bool {
    let proposed_nodes = nodes
        .iter()
        .cloned()
        .map(|mut node| {
            if node.id == target_node_id {
                node.join_source = Some(join_source.clone());
            }
            node
        })
        .collect::<Vec<_>>();

    seaglass_types::pipeline::dag::PipelineDag::from_nodes(&proposed_nodes).has_cycles()
}

impl std::fmt::Debug for ChangeJoinSourceCommand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChangeJoinSourceCommand")
            .field("node_id", &self.node_id)
            .field("new_join_source", &self.new_join_source)
            .field("previous_join_source", &self.previous_join_source)
            .field("changed", &self.changed)
            .finish_non_exhaustive()
    }
}

impl Command for ChangeJoinSourceCommand {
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

    fn modifies_state(&self) -> bool {
        self.changed
    }

    fn timestamp(&self) -> DateTime<Utc> {
        self.created_at
    }

    fn action_type(&self) -> HistoryActionType {
        HistoryActionType::NodeModified
    }

    fn affected_node_id(&self) -> Option<String> {
        Some(self.node_id.clone())
    }
}

impl std::fmt::Debug for ChangeNodeInputSourceCommand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChangeNodeInputSourceCommand")
            .field("node_id", &self.node_id)
            .field("new_input_source", &self.new_input_source)
            .finish_non_exhaustive()
    }
}

impl Command for ChangeNodeInputSourceCommand {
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

    fn can_merge(&self, other: &dyn Command) -> bool {
        if let Some(other_cmd) = other
            .as_any()
            .downcast_ref::<ChangeNodeInputSourceCommand>()
        {
            self.node_id == other_cmd.node_id && self.timestamp.elapsed().as_millis() < 500
        } else {
            false
        }
    }

    fn merge(&mut self, mut other: Box<dyn Command>) -> Result<(), Box<dyn Command>> {
        if let Some(other_cmd) = other
            .as_any_mut()
            .downcast_mut::<ChangeNodeInputSourceCommand>()
        {
            self.new_input_source = other_cmd.new_input_source.clone();
            self.timestamp = other_cmd.timestamp;
            Ok(())
        } else {
            Err(other)
        }
    }

    fn timestamp(&self) -> DateTime<Utc> {
        self.created_at
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::history::CommandHistory;
    use crate::state_access::DirectStateAccess;
    use seaglass_types::pipeline::Transformation;
    use seaglass_validation_core::validation::{
        evaluate_connection_schema_compatibility, ConnectionSchemaCompatibilityRequest,
        ConnectionSchemaRequirement, DiscoveryColumn, DiscoveryTableSchema,
        SchemaCompatibilityStatus, TableSchemaFact, TargetSchemaRequirement,
    };

    const CREATED_AT: &str = "2026-01-01T00:00:00Z";
    const SOURCE_NODE_ID: &str = "node_source";
    const TARGET_NODE_ID: &str = "node_target";
    const DOWNSTREAM_NODE_ID: &str = "node_downstream";
    const MISSING_NODE_ID: &str = "node_missing";
    const AMOUNT_COLUMN: &str = "amount";
    const MISSING_COLUMN: &str = "missing";
    const FLOAT64_TYPE: &str = "float64";
    const INT64_TYPE: &str = "int64";
    const UNKNOWN_SCHEMA_REASON: &str = "schema facts unavailable";
    const EXPECTED_HISTORY_SIZE_AFTER_EXECUTE: usize = 1;
    const EMPTY_HISTORY_SIZE: usize = 0;

    fn fixed_timestamp() -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(CREATED_AT)
            .expect("fixed timestamp should parse")
            .with_timezone(&Utc)
    }

    fn node(id: &str) -> Node {
        Node::new((id).try_into().expect("valid fixture ID"), id)
    }

    fn pipeline_with_source_and_target() -> Pipeline {
        let source = node(SOURCE_NODE_ID);
        let mut target = node(TARGET_NODE_ID);
        target
            .transformations
            .push(Transformation::new("Join", "", ""));
        Pipeline::with_nodes(vec![source, target])
    }

    fn pipeline_with_cycle_candidate() -> Pipeline {
        let mut pipeline = pipeline_with_source_and_target();
        pipeline.pipeline[0].input_source = InputSource::Node(
            (TARGET_NODE_ID.to_string())
                .try_into()
                .expect("valid fixture ID"),
        );
        pipeline
    }

    fn pipeline_with_existing_join() -> Pipeline {
        let mut pipeline = pipeline_with_source_and_target();
        pipeline.pipeline[1].join_source = Some(InputSource::Node(
            (SOURCE_NODE_ID.to_string())
                .try_into()
                .expect("valid fixture ID"),
        ));
        pipeline
    }

    fn join_source_for(pipeline: &Pipeline, node_id: &str) -> Option<InputSource> {
        pipeline
            .pipeline
            .iter()
            .find(|node| node.id == node_id)
            .and_then(|node| node.join_source.clone())
    }

    fn command_for(join_source: Option<InputSource>) -> ChangeJoinSourceCommand {
        ChangeJoinSourceCommand::new_at(TARGET_NODE_ID, join_source, fixed_timestamp())
    }

    fn schema_column(name: &str, data_type: &str) -> DiscoveryColumn {
        DiscoveryColumn {
            name: name.to_string(),
            data_type: data_type.to_string(),
            nullable: false,
        }
    }

    fn source_schema() -> DiscoveryTableSchema {
        DiscoveryTableSchema {
            schema_fingerprint: None,
            columns: vec![schema_column(AMOUNT_COLUMN, FLOAT64_TYPE)],
        }
    }

    fn incompatible_schema_decision() -> SchemaCompatibilityDecision {
        evaluate_connection_schema_compatibility(&ConnectionSchemaCompatibilityRequest::new(
            TableSchemaFact::current(source_schema()),
            TargetSchemaRequirement::known(ConnectionSchemaRequirement::new(
                vec![schema_column(MISSING_COLUMN, INT64_TYPE)],
                Vec::new(),
            )),
        ))
    }

    fn unknown_schema_decision() -> SchemaCompatibilityDecision {
        evaluate_connection_schema_compatibility(&ConnectionSchemaCompatibilityRequest::new(
            TableSchemaFact::unknown(UNKNOWN_SCHEMA_REASON),
            TargetSchemaRequirement::AnyTable,
        ))
    }

    fn execute_join_command(
        pipeline: Pipeline,
        join_source: Option<InputSource>,
    ) -> (DirectStateAccess, CommandHistory) {
        let mut state = DirectStateAccess::new(pipeline);
        let mut history = CommandHistory::new();
        history
            .execute_command(Box::new(command_for(join_source)), &mut state)
            .expect("join source command should execute");
        (state, history)
    }

    fn assert_rejected_without_mutation(
        pipeline: Pipeline,
        target_node_id: &str,
        join_source: Option<InputSource>,
    ) {
        let original = pipeline.clone();
        let mut state = DirectStateAccess::new(pipeline);
        let mut history = CommandHistory::new();
        let result = history.execute_command(
            Box::new(ChangeJoinSourceCommand::new_at(
                target_node_id,
                join_source,
                fixed_timestamp(),
            )),
            &mut state,
        );

        assert!(matches!(result, Err(CommandError::InvalidState(_))));
        assert_eq!(state.read(), &original);
        assert_eq!(history.state().history_size, EMPTY_HISTORY_SIZE);
    }

    fn assert_connection_rejected_without_mutation(
        pipeline: Pipeline,
        source_node_id: &str,
        target_node_id: &str,
    ) {
        let original = pipeline.clone();
        let mut state = DirectStateAccess::new(pipeline);
        let mut history = CommandHistory::new();
        let result = history.execute_command(
            Box::new(CreateConnectionCommand::new_at(
                source_node_id,
                target_node_id,
                fixed_timestamp(),
            )),
            &mut state,
        );

        assert!(matches!(result, Err(CommandError::InvalidState(_))));
        assert_eq!(state.read(), &original);
        assert_eq!(history.state().history_size, EMPTY_HISTORY_SIZE);
    }

    #[test]
    fn move_command_rejects_invalid_positions_and_missing_nodes_without_mutation() {
        let pipeline = pipeline_with_source_and_target();
        for (node_id, position) in [
            (SOURCE_NODE_ID, (f64::NAN, 1.0)),
            (SOURCE_NODE_ID, (1.0, f64::INFINITY)),
            (SOURCE_NODE_ID, (f64::MAX, 1.0)),
            (MISSING_NODE_ID, (1.0, 2.0)),
            ("", (1.0, 2.0)),
        ] {
            let mut state = DirectStateAccess::new(pipeline.clone());
            let mut history = CommandHistory::new();
            let error = history
                .execute_command(
                    Box::new(MoveNodeCommand::new_at(
                        node_id,
                        position,
                        Instant::now(),
                        fixed_timestamp(),
                    )),
                    &mut state,
                )
                .expect_err("invalid move should return a command error");
            assert!(matches!(error, CommandError::InvalidState(_)));
            assert_eq!(state.read(), &pipeline, "{node_id:?} {position:?}");
            assert_eq!(history.state().history_size, EMPTY_HISTORY_SIZE);
        }
    }

    #[test]
    fn change_input_source_preserves_selected_unmatched_port_and_builtins() {
        let source_id = "node_1:unmatched";
        let mut pipeline = pipeline_with_source_and_target();
        pipeline.pipeline[0].id = source_id.try_into().expect("valid fixture ID");
        pipeline.pipeline[0]
            .transformations
            .push(Transformation::new("ConditionalSplit", AMOUNT_COLUMN, ""));
        let mut state = DirectStateAccess::new(pipeline);
        let mut history = CommandHistory::new();

        for selected in [
            InputSource::NodeUnmatched(
                (source_id.to_string())
                    .try_into()
                    .expect("valid fixture ID"),
            ),
            InputSource::File,
            InputSource::Original,
        ] {
            history
                .execute_command(
                    Box::new(ChangeNodeInputSourceCommand::new_at(
                        TARGET_NODE_ID,
                        selected.clone(),
                        Instant::now(),
                        fixed_timestamp(),
                    )),
                    &mut state,
                )
                .expect("selected source should be accepted");
            assert_eq!(
                state
                    .read()
                    .get_node_by_id(TARGET_NODE_ID)
                    .unwrap()
                    .input_source,
                selected
            );
        }
    }

    #[test]
    fn change_input_source_rejects_unavailable_port_missing_node_and_cycle() {
        for (pipeline, selected) in [
            (
                pipeline_with_source_and_target(),
                InputSource::NodeUnmatched(
                    (SOURCE_NODE_ID.to_string())
                        .try_into()
                        .expect("valid fixture ID"),
                ),
            ),
            (
                pipeline_with_source_and_target(),
                InputSource::Node(
                    (MISSING_NODE_ID.to_string())
                        .try_into()
                        .expect("valid fixture ID"),
                ),
            ),
            (
                pipeline_with_cycle_candidate(),
                InputSource::Node(
                    (SOURCE_NODE_ID.to_string())
                        .try_into()
                        .expect("valid fixture ID"),
                ),
            ),
        ] {
            let original = pipeline.clone();
            let mut state = DirectStateAccess::new(pipeline);
            let mut history = CommandHistory::new();
            let error = history
                .execute_command(
                    Box::new(ChangeNodeInputSourceCommand::new_at(
                        TARGET_NODE_ID,
                        selected,
                        Instant::now(),
                        fixed_timestamp(),
                    )),
                    &mut state,
                )
                .expect_err("invalid selected source must fail");
            assert!(matches!(error, CommandError::InvalidState(_)));
            assert_eq!(state.read(), &original);
            assert_eq!(history.state().history_size, EMPTY_HISTORY_SIZE);
        }
    }

    #[test]
    fn change_join_source_command_sets_undoes_redoes_and_clears_source() {
        let new_source = InputSource::Node(
            (SOURCE_NODE_ID.to_string())
                .try_into()
                .expect("valid fixture ID"),
        );
        let (mut state, mut history) =
            execute_join_command(pipeline_with_source_and_target(), Some(new_source.clone()));

        assert_eq!(
            join_source_for(state.read(), TARGET_NODE_ID),
            Some(new_source.clone())
        );
        assert_eq!(
            history.state().history_size,
            EXPECTED_HISTORY_SIZE_AFTER_EXECUTE
        );

        history
            .undo(&mut state)
            .expect("undo should restore snapshot");
        assert_eq!(join_source_for(state.read(), TARGET_NODE_ID), None);

        history
            .redo(&mut state)
            .expect("redo should reapply command");
        assert_eq!(
            join_source_for(state.read(), TARGET_NODE_ID),
            Some(new_source.clone())
        );

        history
            .execute_command(Box::new(command_for(None)), &mut state)
            .expect("clearing join source should execute");
        assert_eq!(join_source_for(state.read(), TARGET_NODE_ID), None);

        history
            .undo(&mut state)
            .expect("undo clear should restore previous source");
        assert_eq!(
            join_source_for(state.read(), TARGET_NODE_ID),
            Some(new_source)
        );
    }

    #[test]
    fn create_connection_command_rejects_forged_invalid_edges_without_history() {
        assert_connection_rejected_without_mutation(
            pipeline_with_source_and_target(),
            "",
            TARGET_NODE_ID,
        );
        assert_connection_rejected_without_mutation(
            pipeline_with_source_and_target(),
            SOURCE_NODE_ID,
            "",
        );
        assert_connection_rejected_without_mutation(
            pipeline_with_source_and_target(),
            MISSING_NODE_ID,
            TARGET_NODE_ID,
        );
        assert_connection_rejected_without_mutation(
            pipeline_with_source_and_target(),
            SOURCE_NODE_ID,
            MISSING_NODE_ID,
        );
        let mut self_cycle = pipeline_with_source_and_target();
        self_cycle.pipeline[0]
            .transformations
            .push(Transformation::new("UpperCase", AMOUNT_COLUMN, ""));
        assert_connection_rejected_without_mutation(self_cycle, SOURCE_NODE_ID, SOURCE_NODE_ID);
        assert_connection_rejected_without_mutation(
            pipeline_with_cycle_candidate(),
            SOURCE_NODE_ID,
            TARGET_NODE_ID,
        );
    }

    #[test]
    fn create_connection_command_blocks_schema_incompatibility_without_history() {
        let pipeline = pipeline_with_source_and_target();
        let original = pipeline.clone();
        let mut state = DirectStateAccess::new(pipeline);
        let mut history = CommandHistory::new();
        let decision = incompatible_schema_decision();

        assert_eq!(decision.status, SchemaCompatibilityStatus::Incompatible);

        let result = history.execute_command(
            Box::new(CreateConnectionCommand::new_with_schema_preflight_at(
                SOURCE_NODE_ID,
                TARGET_NODE_ID,
                decision,
                SchemaCompatibilityPolicy::block_incompatible(),
                fixed_timestamp(),
            )),
            &mut state,
        );

        assert!(matches!(result, Err(CommandError::InvalidState(_))));
        assert_eq!(state.read(), &original);
        assert_eq!(history.state().history_size, EMPTY_HISTORY_SIZE);
    }

    #[test]
    fn create_connection_command_surfaces_unknown_schema_without_blocking_default_policy() {
        let mut command = CreateConnectionCommand::new_with_schema_preflight_at(
            SOURCE_NODE_ID,
            TARGET_NODE_ID,
            unknown_schema_decision(),
            SchemaCompatibilityPolicy::block_incompatible(),
            fixed_timestamp(),
        );
        let mut state = DirectStateAccess::new(pipeline_with_source_and_target());

        command
            .execute(&mut state)
            .expect("unknown schema should be advisory under default policy");

        let target = state
            .read()
            .get_node_by_id(TARGET_NODE_ID)
            .expect("target node should remain present");
        assert_eq!(
            target.input_source,
            InputSource::Node(SOURCE_NODE_ID.try_into().expect("valid fixture ID"))
        );
        let preflight = command
            .last_schema_preflight()
            .expect("schema preflight should be recorded");
        assert!(preflight.allows_mutation);
        assert!(preflight.requires_diagnostic);
        assert_eq!(
            preflight.decision.status,
            SchemaCompatibilityStatus::Unknown
        );
    }

    #[test]
    fn change_join_source_command_reports_history_metadata() {
        let command = command_for(Some(InputSource::Node(
            (SOURCE_NODE_ID.to_string())
                .try_into()
                .expect("valid fixture ID"),
        )));

        assert_eq!(command.timestamp(), fixed_timestamp());
        assert_eq!(command.action_type(), HistoryActionType::NodeModified);
        assert_eq!(command.affected_node_id(), Some(TARGET_NODE_ID.to_string()));
    }

    #[test]
    fn change_join_source_command_rejects_invalid_sources_without_history() {
        assert_rejected_without_mutation(
            pipeline_with_source_and_target(),
            MISSING_NODE_ID,
            Some(InputSource::Node(
                (SOURCE_NODE_ID.to_string())
                    .try_into()
                    .expect("valid fixture ID"),
            )),
        );
        assert_rejected_without_mutation(
            pipeline_with_source_and_target(),
            TARGET_NODE_ID,
            Some(InputSource::Node(
                (MISSING_NODE_ID.to_string())
                    .try_into()
                    .expect("valid fixture ID"),
            )),
        );
        assert_rejected_without_mutation(
            pipeline_with_source_and_target(),
            TARGET_NODE_ID,
            Some(InputSource::Node(
                (TARGET_NODE_ID.to_string())
                    .try_into()
                    .expect("valid fixture ID"),
            )),
        );
        assert_rejected_without_mutation(
            pipeline_with_cycle_candidate(),
            TARGET_NODE_ID,
            Some(InputSource::Node(
                (SOURCE_NODE_ID.to_string())
                    .try_into()
                    .expect("valid fixture ID"),
            )),
        );
        assert_rejected_without_mutation(
            pipeline_with_source_and_target(),
            TARGET_NODE_ID,
            Some(InputSource::Original),
        );
    }

    #[test]
    fn change_join_source_command_treats_same_source_as_noop_without_history() {
        let mut state = DirectStateAccess::new(pipeline_with_existing_join());
        let original = state.read().clone();
        let mut history = CommandHistory::new();

        history
            .execute_command(
                Box::new(command_for(Some(InputSource::Node(
                    (SOURCE_NODE_ID.to_string())
                        .try_into()
                        .expect("valid fixture ID"),
                )))),
                &mut state,
            )
            .expect("same join source should be accepted as a no-op");

        assert_eq!(state.read(), &original);
        assert_eq!(history.state().history_size, EMPTY_HISTORY_SIZE);
    }

    #[test]
    fn change_join_source_command_allows_enabled_unmatched_node_source() {
        let new_source = InputSource::NodeUnmatched(
            (SOURCE_NODE_ID.to_string())
                .try_into()
                .expect("valid fixture ID"),
        );
        let mut pipeline = pipeline_with_source_and_target();
        pipeline.pipeline[0]
            .transformations
            .push(Transformation::new("ConditionalSplit", "", ""));
        let (state, history) = execute_join_command(pipeline, Some(new_source.clone()));

        assert_eq!(
            join_source_for(state.read(), TARGET_NODE_ID),
            Some(new_source)
        );
        assert_eq!(
            history.state().history_size,
            EXPECTED_HISTORY_SIZE_AFTER_EXECUTE
        );
    }

    #[test]
    fn connection_commands_reject_disabled_roles_and_terminal_directions_without_history() {
        let mut no_join = pipeline_with_source_and_target();
        no_join.pipeline[1].transformations[0].enabled = false;
        assert_rejected_without_mutation(
            no_join,
            TARGET_NODE_ID,
            Some(InputSource::Node(
                (SOURCE_NODE_ID.to_string())
                    .try_into()
                    .expect("valid fixture ID"),
            )),
        );

        assert_rejected_without_mutation(
            pipeline_with_source_and_target(),
            TARGET_NODE_ID,
            Some(InputSource::NodeUnmatched(
                (SOURCE_NODE_ID.to_string())
                    .try_into()
                    .expect("valid fixture ID"),
            )),
        );

        let mut sink_source = pipeline_with_source_and_target();
        sink_source.pipeline[0].role = Some(seaglass_kernel::pipeline::NodeRoleKind::Sink);
        assert_connection_rejected_without_mutation(sink_source, SOURCE_NODE_ID, TARGET_NODE_ID);

        let mut source_target = pipeline_with_source_and_target();
        source_target.pipeline[1].role = Some(seaglass_kernel::pipeline::NodeRoleKind::Source);
        source_target.pipeline[1].transformations.clear();
        assert_connection_rejected_without_mutation(source_target, SOURCE_NODE_ID, TARGET_NODE_ID);
    }

    #[test]
    fn connection_commands_reject_inferred_source_and_sink_roles_without_history() {
        let mut inferred_sink = pipeline_with_source_and_target();
        inferred_sink.pipeline[0]
            .transformations
            .push(Transformation::new("Export", "", ""));
        assert_connection_rejected_without_mutation(inferred_sink, SOURCE_NODE_ID, TARGET_NODE_ID);

        let mut inferred_source = pipeline_with_source_and_target();
        inferred_source.pipeline[1].transformations.clear();
        inferred_source.pipeline[1].input_source = InputSource::Original;
        assert_connection_rejected_without_mutation(
            inferred_source,
            SOURCE_NODE_ID,
            TARGET_NODE_ID,
        );
    }

    #[test]
    fn join_source_cycle_validation_ignores_unrelated_downstream_edges() {
        let mut downstream = node(DOWNSTREAM_NODE_ID);
        downstream.input_source = InputSource::Node(
            (TARGET_NODE_ID.to_string())
                .try_into()
                .expect("valid fixture ID"),
        );
        let mut pipeline = pipeline_with_source_and_target();
        pipeline.pipeline.push(downstream);

        let (state, _) = execute_join_command(
            pipeline,
            Some(InputSource::Node(
                (SOURCE_NODE_ID.to_string())
                    .try_into()
                    .expect("valid fixture ID"),
            )),
        );

        assert_eq!(
            join_source_for(state.read(), TARGET_NODE_ID),
            Some(InputSource::Node(
                SOURCE_NODE_ID.try_into().expect("valid fixture ID")
            ))
        );
    }
}
