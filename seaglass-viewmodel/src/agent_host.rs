//! Viewmodel-backed agent host for semantic agent-session commands.
//!
//! This adapter is the command-path companion to `agent_observation`: agents send
//! transport-neutral `AgentCommand`s, and this module maps supported commands to
//! the existing viewmodel command history instead of mutating DOM, browser state,
//! or Automerge internals directly. The migrated node focus/layout branch first
//! asks the agent-session planning core for deterministic intent/event decisions;
//! this shell still owns timestamps, merge instants, state access, and history.

use chrono::{DateTime, Utc};
use seaglass_agent_session::model_owner::{
    plan_agent_node_focus_command, plan_from_observation, AgentArtifactHost, AgentArtifactPayload,
    AgentArtifactQuery, AgentChangedEntity, AgentCommand, AgentCommandIntent, AgentCommandPlan,
    AgentCommandPlanRequest, AgentError, AgentErrorKind, AgentEvent, AgentEventKind,
    AgentExecutionHost, AgentMutationHost, AgentNodeSpec, AgentObservation, AgentObservationHost,
    AgentPatch, AgentPatchId, AgentPatchPreview, AgentPermission, AgentPolicy, AgentResult,
    AgentRunHost, AgentRunPlan, AgentRunRequest, AgentSemanticDiff, AgentTransactionId,
    AgentValidationContext,
};
use seaglass_command_model::{CommandError, DirectStateAccess};

use crate::adapters::agent_artifacts::PipelineAgentArtifactAdapter;
use crate::agent_observation::{observe_pipeline, AgentObservationOptions};
use crate::commands::history::CommandHistory;
use crate::commands::node_commands::{
    AddNodeCommand, CreateConnectionCommand, DeleteNodeCommand, MoveNodeCommand, SelectNodeCommand,
};
use crate::ports::agent_artifact_queries::AgentArtifactQueryPort;
use crate::state_access::StateAccess;
use seaglass_kernel::editor::Position;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;
#[cfg(target_arch = "wasm32")]
use web_time::Instant;

/// Viewmodel-owned host state for a semantic agent session.
pub struct ViewModelAgentHost<S> {
    state: S,
    history: CommandHistory,
    options: AgentObservationOptions,
    command_timestamp: DateTime<Utc>,
    move_timestamp: Instant,
    next_patch_serial: u64,
    provider_host: Option<seaglass_registry_model::ProviderHostCapability>,
    attached_manifests: Vec<seaglass_registry_model::PluginManifest>,
    attached_attestations: std::collections::BTreeMap<String, String>,
}

impl<S> ViewModelAgentHost<S>
where
    S: StateAccess,
{
    /// Create a host with explicit policy/options and deterministic command timestamp.
    pub fn new(
        state: S,
        options: AgentObservationOptions,
        command_timestamp: DateTime<Utc>,
        move_timestamp: Instant,
    ) -> Self {
        Self {
            state,
            history: CommandHistory::new(),
            options,
            command_timestamp,
            move_timestamp,
            next_patch_serial: 0,
            provider_host: None,
            attached_manifests: Vec::new(),
            attached_attestations: std::collections::BTreeMap::new(),
        }
    }

    /// Attach a caller-owned provider host capability (e.g. from a live `ProcessPortSession`)
    /// so interactive Studio and Agent sessions can run provider-backed previews without CLI.
    pub fn attach_provider_host(
        &mut self,
        provider_host: seaglass_registry_model::ProviderHostCapability,
    ) {
        self.provider_host = Some(provider_host);
    }

    /// Detach any currently attached provider host capability.
    pub fn detach_provider_host(&mut self) {
        self.provider_host = None;
        self.attached_manifests.clear();
        self.attached_attestations.clear();
    }

    /// Return the currently attached provider host capability, if any.
    pub fn provider_host(&self) -> Option<&seaglass_registry_model::ProviderHostCapability> {
        self.provider_host.as_ref()
    }

    /// Project currently attached process-port manifests into Studio autocomplete catalog entries.
    pub fn attached_provider_catalog(&self) -> Vec<crate::preview::StudioProviderCatalogEntry> {
        crate::preview::project_provider_catalog_with_attestation(
            &self.attached_manifests,
            &self.attached_attestations,
        )
    }

    /// Handshake and attach one or more persistent out-of-process provider ports to this
    /// interactive session (defaulting unset `session_mode` to `persistent_ndjson`).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn attach_process_ports(
        &mut self,
        configs: Vec<seaglass_registry_model::ProcessPortHostConfig>,
    ) -> Result<
        Vec<seaglass_registry_model::PluginManifest>,
        seaglass_registry_model::ProviderHostError,
    > {
        let attestations = collect_config_attestations(&configs)?;
        let session = seaglass_runtime::process_ports::attach_process_ports_from_configs(configs)?;
        let manifests: Vec<seaglass_registry_model::PluginManifest> =
            session.manifests().into_iter().cloned().collect();
        self.attached_attestations = match attestations {
            AttestationResolution::Single(Some(digest)) => manifests
                .first()
                .map(|manifest| (manifest.provider.name.clone(), digest))
                .into_iter()
                .collect(),
            AttestationResolution::Single(None) => std::collections::BTreeMap::new(),
            AttestationResolution::Mapped(map) => map,
        };
        self.provider_host = Some(session.capability());
        self.attached_manifests = manifests.clone();
        Ok(manifests)
    }

    /// Evaluate the current viewmodel pipeline live against the attached provider host
    /// (and optional in-memory table), returning structured runtime output and redacted
    /// provider receipts/diagnostics without invoking headless CLI.
    pub fn evaluate_live_preview(
        &self,
        input: Option<seaglass_runtime::RuntimeTable>,
        is_dry_run: bool,
    ) -> Result<seaglass_runtime::RuntimeExecutionResult, seaglass_runtime::RuntimeError> {
        let spec = self.state.read().durable_spec();
        let mut options = seaglass_runtime::ExecutionOptions::new();
        options.dry_run = is_dry_run;
        options.execution_timestamp = Some(self.command_timestamp);
        options.provider_host = self.provider_host.clone();
        seaglass_runtime::execute_spec_with_optional_input(spec, input, options)
    }

    /// Evaluate live preview and project bounded rows plus structured cell-pinned redacted
    /// diagnostics `(row_index, column, rule_id, fix_hint)` for Studio rendering.
    pub fn evaluate_studio_live_preview(
        &self,
        input: Option<seaglass_runtime::RuntimeTable>,
        is_dry_run: bool,
        max_rows: u32,
    ) -> Result<crate::preview::StudioLivePreview, seaglass_runtime::RuntimeError> {
        let result = self.evaluate_live_preview(input, is_dry_run)?;
        Ok(crate::preview::project_live_preview(
            &result, max_rows, is_dry_run,
        ))
    }

    /// Evaluate live preview against a baseline table and return both the Studio live preview
    /// and a row/cell diff projection carrying row-pinned diagnostics.
    pub fn evaluate_studio_diff_preview(
        &self,
        baseline: seaglass_runtime::RuntimeTable,
        is_dry_run: bool,
        max_rows: u32,
    ) -> Result<
        (
            crate::preview::StudioLivePreview,
            crate::preview::StudioDiffPreview,
        ),
        seaglass_runtime::RuntimeError,
    > {
        let preview =
            self.evaluate_studio_live_preview(Some(baseline.clone()), is_dry_run, max_rows)?;
        let diff = crate::preview::project_diff_preview(&baseline, &preview, max_rows);
        Ok((preview, diff))
    }

    /// Create a host with a direct pipeline accessor and the supplied policy.
    pub fn direct(
        pipeline: seaglass_types::pipeline::Pipeline,
        policy: AgentPolicy,
        command_timestamp: DateTime<Utc>,
        move_timestamp: Instant,
    ) -> ViewModelAgentHost<DirectStateAccess> {
        ViewModelAgentHost::new(
            DirectStateAccess::new(pipeline),
            AgentObservationOptions {
                policy,
                ..AgentObservationOptions::default()
            },
            command_timestamp,
            move_timestamp,
        )
    }

    /// Borrow the backing state accessor.
    pub fn state(&self) -> &S {
        &self.state
    }

    /// Mutably borrow the backing state accessor.
    pub fn state_mut(&mut self) -> &mut S {
        &mut self.state
    }

    /// Borrow command history for shell UI or tests.
    pub fn history(&self) -> &CommandHistory {
        &self.history
    }

    /// Mutably borrow command history for shell UI or tests.
    pub fn history_mut(&mut self) -> &mut CommandHistory {
        &mut self.history
    }

    /// Undo the last command through the backing viewmodel history.
    pub fn undo(&mut self) -> Result<(), CommandError> {
        self.history.undo(&mut self.state)
    }

    /// Redo the last undone command through the backing viewmodel history.
    pub fn redo(&mut self) -> Result<(), CommandError> {
        self.history.redo(&mut self.state)
    }

    /// Set the timestamp used for subsequently-created viewmodel commands.
    pub fn set_command_timestamp(&mut self, command_timestamp: DateTime<Utc>) {
        self.command_timestamp = command_timestamp;
    }

    /// Set the merge-window timestamp passed to move-node commands.
    pub fn set_move_timestamp(&mut self, move_timestamp: Instant) {
        self.move_timestamp = move_timestamp;
    }

    /// Consume the host and return its backing state and history.
    pub fn into_parts(self) -> (S, CommandHistory) {
        (self.state, self.history)
    }

    fn observe_current(&self) -> AgentObservation {
        observe_pipeline(self.state.read(), None, &self.options)
    }

    fn validate_command(&self, command: &AgentCommand) -> AgentResult<()> {
        self.options.policy.authorize_command(command)?;
        command.validate_with_context(&validation_context(self.state.read()))
    }

    fn require_permission(&self, permission: AgentPermission, action: &str) -> AgentResult<()> {
        if self.options.policy.allows(permission) {
            return Ok(());
        }

        Err(AgentError::permission_denied(format!(
            "{action} requires {permission:?} permission"
        )))
    }

    fn query_artifacts_through_port(
        &self,
        query: AgentArtifactQuery,
    ) -> AgentResult<Vec<AgentArtifactPayload>> {
        let adapter = PipelineAgentArtifactAdapter::new(self.state.read());
        adapter.query_artifacts(query)
    }

    fn apply_supported_command(&mut self, command: AgentCommand) -> AgentResult<AgentEvent> {
        if is_node_focus_command(&command) {
            return self.apply_planned_node_focus_command(command);
        }

        self.validate_command(&command)?;
        match command {
            AgentCommand::AddNode { node } => self.apply_add_node(node),
            AgentCommand::DeleteNode { node_id } => self.apply_delete_node(node_id),
            AgentCommand::ConnectNodes {
                from_node_id,
                to_node_id,
            } => self.apply_connect_nodes(from_node_id, to_node_id),
            unsupported => Err(unsupported_operation(format!(
                "agent command '{}' is not mapped to a viewmodel command yet",
                command_name(&unsupported)
            ))),
        }
    }

    fn apply_planned_node_focus_command(
        &mut self,
        command: AgentCommand,
    ) -> AgentResult<AgentEvent> {
        let plan = plan_agent_node_focus_command(AgentCommandPlanRequest {
            command,
            policy: self.options.policy.clone(),
            validation_context: validation_context(self.state.read()),
        })
        .map_err(AgentError::from)?;
        self.apply_agent_command_plan(plan)
    }

    fn apply_agent_command_plan(&mut self, plan: AgentCommandPlan) -> AgentResult<AgentEvent> {
        let event = plan.event;
        match plan.intent {
            AgentCommandIntent::SelectNode { node_id } => self
                .history
                .execute_command(
                    Box::new(SelectNodeCommand::select_at(
                        node_id,
                        self.command_timestamp,
                    )),
                    &mut self.state,
                )
                .map_err(command_error_to_agent_error)?,
            AgentCommandIntent::ClearSelection => self
                .history
                .execute_command(
                    Box::new(SelectNodeCommand::clear_at(self.command_timestamp)),
                    &mut self.state,
                )
                .map_err(command_error_to_agent_error)?,
            AgentCommandIntent::MoveNode { node_id, position } => self
                .history
                .execute_command(
                    Box::new(MoveNodeCommand::new_at(
                        &node_id,
                        (position.x, position.y),
                        self.move_timestamp,
                        self.command_timestamp,
                    )),
                    &mut self.state,
                )
                .map_err(command_error_to_agent_error)?,
        }
        Ok(event)
    }

    fn preview_supported_patch(&mut self, patch: AgentPatch) -> AgentResult<AgentPatchPreview> {
        if !self.options.policy.allows(AgentPermission::PreviewPatch) {
            return Err(AgentError::permission_denied(
                "patch preview requires PreviewPatch permission",
            ));
        }

        patch.validate()?;
        let patch_id = self.next_patch_id();
        let mut preview_host = ViewModelAgentHost::new(
            DirectStateAccess::new(self.state.read().clone()),
            self.options.clone(),
            self.command_timestamp,
            self.move_timestamp,
        );
        let command_count = patch.commands.len();
        let mut changed_entities = Vec::with_capacity(command_count);
        let mut blocking_errors = Vec::with_capacity(command_count);

        let base_revision = patch.base_revision.clone();
        for command in patch.commands.clone() {
            match preview_host.apply_supported_command(command) {
                Ok(event) => changed_entities.extend(event.affected_entities),
                Err(error) => {
                    blocking_errors.push(error);
                    break;
                }
            }
        }

        Ok(AgentPatchPreview {
            patch_id,
            summary: patch.summary,
            changed_entities: changed_entities.clone(),
            semantic_diffs: changed_entities
                .iter()
                .map(|entity| AgentSemanticDiff {
                    entity_type: entity.entity_type.clone(),
                    entity_id: entity.entity_id.clone(),
                    before: Some("source session".to_string()),
                    after: Some(entity.change.clone()),
                })
                .collect(),
            validation: None,
            execution_impact: Some(
                "preview only; source session state was not mutated".to_string(),
            ),
            expected_artifact_changes: changed_entities
                .iter()
                .filter(|entity| entity.entity_type == "node")
                .map(|entity| format!("latest:{}:output", entity.entity_id))
                .collect(),
            base_revision,
            conflict: None,
            blocking_errors,
        })
    }

    fn next_patch_id(&mut self) -> AgentPatchId {
        self.next_patch_serial = self.next_patch_serial.saturating_add(1);
        AgentPatchId(format!("viewmodel-preview-{}", self.next_patch_serial))
    }

    fn apply_add_node(&mut self, node: AgentNodeSpec) -> AgentResult<AgentEvent> {
        let node_id = node.id.clone();
        let mut pipeline_node = seaglass_types::pipeline::Node::new(
            seaglass_kernel::pipeline::NodeId::try_from(node.id)
                .map_err(|error| AgentError::validation(error.to_string(), Some("node.id")))?,
            &node.name,
        );
        pipeline_node.position = Some(Position {
            x: f64_to_f32(node.position.x, "node.position.x")?,
            y: f64_to_f32(node.position.y, "node.position.y")?,
        });
        self.history
            .execute_command(
                Box::new(AddNodeCommand::new_at(
                    pipeline_node,
                    self.command_timestamp,
                )),
                &mut self.state,
            )
            .map_err(command_error_to_agent_error)?;
        Ok(command_event(
            format!("added node '{node_id}'"),
            "node",
            node_id,
            "added",
        ))
    }

    fn apply_delete_node(&mut self, node_id: String) -> AgentResult<AgentEvent> {
        self.history
            .execute_command(
                Box::new(DeleteNodeCommand::new_at(&node_id, self.command_timestamp)),
                &mut self.state,
            )
            .map_err(command_error_to_agent_error)?;
        Ok(command_event(
            format!("deleted node '{node_id}'"),
            "node",
            node_id,
            "deleted",
        ))
    }

    fn apply_connect_nodes(
        &mut self,
        from_node_id: String,
        to_node_id: String,
    ) -> AgentResult<AgentEvent> {
        self.history
            .execute_command(
                Box::new(CreateConnectionCommand::new_at(
                    &from_node_id,
                    &to_node_id,
                    self.command_timestamp,
                )),
                &mut self.state,
            )
            .map_err(command_error_to_agent_error)?;
        Ok(command_event(
            format!("connected node '{from_node_id}' to '{to_node_id}'"),
            "connection",
            format!("{from_node_id}->{to_node_id}"),
            "created",
        ))
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl<S> AgentObservationHost for ViewModelAgentHost<S>
where
    S: StateAccess + Send + Sync,
{
    fn observe(&self) -> AgentResult<AgentObservation> {
        Ok(self.observe_current())
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl<S> AgentMutationHost for ViewModelAgentHost<S>
where
    S: StateAccess + Send + Sync,
{
    fn apply_command(&mut self, command: AgentCommand) -> AgentResult<AgentEvent> {
        self.apply_supported_command(command)
    }

    fn preview_patch(&mut self, patch: AgentPatch) -> AgentResult<AgentPatchPreview> {
        self.preview_supported_patch(patch)
    }

    fn commit_patch(&mut self, _patch_id: &AgentPatchId) -> AgentResult<AgentEvent> {
        Err(unsupported_operation(
            "patch commit is not implemented for the viewmodel host yet",
        ))
    }

    fn discard_patch(&mut self, _patch_id: &AgentPatchId) -> AgentResult<AgentEvent> {
        Err(unsupported_operation(
            "patch discard is not implemented for the viewmodel host yet",
        ))
    }

    fn rollback_transaction(
        &mut self,
        _transaction_id: &AgentTransactionId,
    ) -> AgentResult<AgentEvent> {
        Err(unsupported_operation(
            "transaction rollback is not implemented for the viewmodel host yet",
        ))
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl<S> AgentExecutionHost for ViewModelAgentHost<S>
where
    S: StateAccess + Send + Sync,
{
    fn run_validation(&mut self) -> AgentResult<AgentEvent> {
        Err(unsupported_operation(
            "validation execution is not implemented for the viewmodel host yet",
        ))
    }

    fn run_pipeline(&mut self) -> AgentResult<AgentEvent> {
        Err(unsupported_operation(
            "pipeline execution is not implemented for the viewmodel host yet",
        ))
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl<S> AgentArtifactHost for ViewModelAgentHost<S>
where
    S: StateAccess + Send + Sync,
{
    fn query_artifacts(
        &mut self,
        query: AgentArtifactQuery,
    ) -> AgentResult<Vec<AgentArtifactPayload>> {
        self.require_permission(AgentPermission::ReadArtifacts, "artifact query")?;
        self.query_artifacts_through_port(query)
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl<S> AgentRunHost for ViewModelAgentHost<S>
where
    S: StateAccess + Send + Sync,
{
    fn plan_run(&mut self, request: AgentRunRequest) -> AgentResult<AgentRunPlan> {
        self.require_permission(AgentPermission::RunPipeline, "run planning")?;
        Ok(plan_from_observation(&self.observe_current(), request))
    }
}

#[cfg(target_arch = "wasm32")]
impl<S: StateAccess> AgentObservationHost for ViewModelAgentHost<S> {
    fn observe(&self) -> AgentResult<AgentObservation> {
        Ok(self.observe_current())
    }
}

#[cfg(target_arch = "wasm32")]
impl<S: StateAccess> AgentMutationHost for ViewModelAgentHost<S> {
    fn apply_command(&mut self, command: AgentCommand) -> AgentResult<AgentEvent> {
        self.apply_supported_command(command)
    }

    fn preview_patch(&mut self, patch: AgentPatch) -> AgentResult<AgentPatchPreview> {
        self.preview_supported_patch(patch)
    }

    fn commit_patch(&mut self, _patch_id: &AgentPatchId) -> AgentResult<AgentEvent> {
        Err(unsupported_operation(
            "patch commit is not implemented for the viewmodel host yet",
        ))
    }

    fn discard_patch(&mut self, _patch_id: &AgentPatchId) -> AgentResult<AgentEvent> {
        Err(unsupported_operation(
            "patch discard is not implemented for the viewmodel host yet",
        ))
    }

    fn rollback_transaction(
        &mut self,
        _transaction_id: &AgentTransactionId,
    ) -> AgentResult<AgentEvent> {
        Err(unsupported_operation(
            "transaction rollback is not implemented for the viewmodel host yet",
        ))
    }
}

#[cfg(target_arch = "wasm32")]
impl<S: StateAccess> AgentExecutionHost for ViewModelAgentHost<S> {
    fn run_validation(&mut self) -> AgentResult<AgentEvent> {
        Err(unsupported_operation(
            "validation execution is not implemented for the viewmodel host yet",
        ))
    }

    fn run_pipeline(&mut self) -> AgentResult<AgentEvent> {
        Err(unsupported_operation(
            "pipeline execution is not implemented for the viewmodel host yet",
        ))
    }
}

#[cfg(target_arch = "wasm32")]
impl<S: StateAccess> AgentArtifactHost for ViewModelAgentHost<S> {
    fn query_artifacts(
        &mut self,
        query: AgentArtifactQuery,
    ) -> AgentResult<Vec<AgentArtifactPayload>> {
        self.require_permission(AgentPermission::ReadArtifacts, "artifact query")?;
        self.query_artifacts_through_port(query)
    }
}

#[cfg(target_arch = "wasm32")]
impl<S: StateAccess> AgentRunHost for ViewModelAgentHost<S> {
    fn plan_run(&mut self, request: AgentRunRequest) -> AgentResult<AgentRunPlan> {
        self.require_permission(AgentPermission::RunPipeline, "run planning")?;
        Ok(plan_from_observation(&self.observe_current(), request))
    }
}

fn validation_context(pipeline: &seaglass_types::pipeline::Pipeline) -> AgentValidationContext {
    AgentValidationContext::with_transformation_counts(
        pipeline.pipeline.iter().map(|node| node.id.to_string()),
        pipeline.pipeline.iter().map(|node| {
            (
                node.id.to_string(),
                saturating_u32(node.transformations.len()),
            )
        }),
    )
}

fn saturating_u32(value: usize) -> u32 {
    match u32::try_from(value) {
        Ok(count) => count,
        Err(_) => 0,
    }
}

fn f64_to_f32(value: f64, path: &'static str) -> AgentResult<f32> {
    if !value.is_finite() || value < f32::MIN as f64 || value > f32::MAX as f64 {
        return Err(AgentError::validation(
            format!("{path} must fit in an f32 coordinate"),
            Some(path),
        ));
    }
    Ok(value as f32)
}

fn command_event(
    message: String,
    entity_type: &'static str,
    entity_id: String,
    change: &'static str,
) -> AgentEvent {
    AgentEvent {
        kind: AgentEventKind::CommandApplied,
        message,
        affected_entities: vec![AgentChangedEntity {
            entity_type: entity_type.to_string(),
            entity_id,
            change: change.to_string(),
        }],
        sequence: None,
        revision: None,
    }
}

fn command_error_to_agent_error(error: CommandError) -> AgentError {
    AgentError {
        kind: AgentErrorKind::Execution,
        message: error.to_string(),
        path: None,
        entity: None,
        retryable: false,
    }
}

fn unsupported_operation(message: impl Into<String>) -> AgentError {
    AgentError {
        kind: AgentErrorKind::UnsupportedOperation,
        message: message.into(),
        path: None,
        entity: None,
        retryable: false,
    }
}

fn is_node_focus_command(command: &AgentCommand) -> bool {
    matches!(
        command,
        AgentCommand::SelectNode { .. }
            | AgentCommand::ClearSelection
            | AgentCommand::MoveNode { .. }
    )
}

fn command_name(command: &AgentCommand) -> &'static str {
    match command {
        AgentCommand::SelectNode { .. } => "select_node",
        AgentCommand::ClearSelection => "clear_selection",
        AgentCommand::AddNode { .. } => "add_node",
        AgentCommand::DeleteNode { .. } => "delete_node",
        AgentCommand::MoveNode { .. } => "move_node",
        AgentCommand::ConnectNodes { .. } => "connect_nodes",
        AgentCommand::UpdateTransformation { .. } => "update_transformation",
        AgentCommand::AddValidation { .. } => "add_validation",
        AgentCommand::RunValidation => "run_validation",
        AgentCommand::RunPipeline => "run_pipeline",
    }
}

#[cfg(not(target_arch = "wasm32"))]
enum AttestationResolution {
    Single(Option<String>),
    Mapped(std::collections::BTreeMap<String, String>),
}

#[cfg(not(target_arch = "wasm32"))]
fn collect_config_attestations(
    configs: &[seaglass_registry_model::ProcessPortHostConfig],
) -> Result<AttestationResolution, seaglass_registry_model::ProviderHostError> {
    if configs.len() == 1 {
        return Ok(AttestationResolution::Single(
            configs[0].executable_blake3.clone(),
        ));
    }
    if configs.iter().all(|cfg| cfg.executable_blake3.is_none()) {
        return Ok(AttestationResolution::Mapped(
            std::collections::BTreeMap::new(),
        ));
    }
    let mut mapped = std::collections::BTreeMap::new();
    for cfg in configs {
        let Some(digest) = cfg.executable_blake3.clone() else {
            continue;
        };
        let probe =
            seaglass_runtime::process_ports::attach_process_ports_from_configs(vec![cfg.clone()])?;
        if let Some(manifest) = probe.manifests().first() {
            mapped.insert(manifest.provider.name.clone(), digest);
        }
    }
    Ok(AttestationResolution::Mapped(mapped))
}

#[cfg(test)]
#[allow(unknown_lints)]
#[allow(
    ambient_clock,
    ambiguous_params,
    no_unwrap,
    reason = "viewmodel agent host unit tests use explicit local helpers for readable fixtures"
)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use polars::df;
    use seaglass_agent_session::model_owner::{
        AgentArtifactQuery, AgentArtifactQueryMode, AgentNodeSpec, AgentPermission, AgentPosition,
        AgentTrustMode,
    };
    use seaglass_kernel::pipeline::InputSource;
    use seaglass_types::pipeline::{Node, Transformation};

    const METADATA_BYTE_LIMIT: u64 = 128;
    const METADATA_ROW_LIMIT: u32 = 1;
    const PLANNED_MOVE_X: f64 = 42.0;
    const PLANNED_MOVE_Y: f64 = 24.0;
    const SAMPLE_BYTE_LIMIT: u64 = 4096;
    const SAMPLE_ROW_LIMIT: u32 = 2;

    fn fixed_time() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 5, 2, 12, 0, 0)
            .single()
            .expect("valid timestamp")
    }

    fn fixed_instant() -> Instant {
        Instant::now()
    }

    fn select_policy() -> AgentPolicy {
        AgentPolicy {
            permissions: vec![AgentPermission::Observe, AgentPermission::Select],
            trust_mode: AgentTrustMode::ApprovalRequired,
        }
    }

    fn edit_policy() -> AgentPolicy {
        AgentPolicy {
            permissions: vec![
                AgentPermission::Observe,
                AgentPermission::Select,
                AgentPermission::Edit,
            ],
            trust_mode: AgentTrustMode::ApprovalRequired,
        }
    }

    fn preview_policy() -> AgentPolicy {
        AgentPolicy {
            permissions: vec![
                AgentPermission::Observe,
                AgentPermission::Select,
                AgentPermission::PreviewPatch,
                AgentPermission::Edit,
            ],
            trust_mode: AgentTrustMode::ApprovalRequired,
        }
    }

    fn artifact_read_policy() -> AgentPolicy {
        AgentPolicy {
            permissions: vec![AgentPermission::Observe, AgentPermission::ReadArtifacts],
            trust_mode: AgentTrustMode::ReadOnly,
        }
    }

    fn valid_agent_node(id: &str, name: &str) -> AgentNodeSpec {
        AgentNodeSpec {
            id: id.to_string(),
            name: name.to_string(),
            kind: None,
            position: AgentPosition { x: 10.0, y: 20.0 },
        }
    }

    fn connectable_target() -> Node {
        let mut target = Node::new(("target").try_into().expect("valid fixture ID"), "Target");
        target
            .transformations
            .push(Transformation::new("UpperCase", "name", ""));
        target
    }

    fn host_with_nodes_policy(policy: AgentPolicy) -> ViewModelAgentHost<DirectStateAccess> {
        let pipeline = seaglass_types::pipeline::Pipeline::with_nodes(vec![
            Node::new("node_a".try_into().expect("valid fixture ID"), "Node A"),
            Node::new("node_b".try_into().expect("valid fixture ID"), "Node B"),
        ]);
        ViewModelAgentHost::<DirectStateAccess>::direct(
            pipeline,
            policy,
            fixed_time(),
            fixed_instant(),
        )
    }

    fn host_with_nodes() -> ViewModelAgentHost<DirectStateAccess> {
        host_with_nodes_policy(select_policy())
    }

    #[test]
    fn applies_select_node_through_command_history() {
        let mut host = host_with_nodes();

        let event = host
            .apply_command(AgentCommand::SelectNode {
                node_id: "node_b".to_string(),
            })
            .expect("select command should apply");

        assert_eq!(event.kind, AgentEventKind::CommandApplied);
        assert_eq!(
            host.state().read().selected_node_id.as_deref(),
            Some("node_b")
        );
        assert!(host.history().state().can_undo);
        assert_eq!(
            host.history().recent_commands(1),
            vec!["Select Node".to_string()]
        );
    }

    #[test]
    fn select_node_undo_redo_round_trips_selection() {
        let mut host = host_with_nodes();
        host.state_mut().write().selected_node_id = Some("node_a".to_string());

        host.apply_command(AgentCommand::SelectNode {
            node_id: "node_b".to_string(),
        })
        .expect("select command should apply");
        host.undo().expect("selection undo should restore snapshot");
        assert_eq!(
            host.state().read().selected_node_id.as_deref(),
            Some("node_a")
        );

        host.redo().expect("selection redo should reapply command");
        assert_eq!(
            host.state().read().selected_node_id.as_deref(),
            Some("node_b")
        );
    }

    #[test]
    fn rejects_select_node_for_unknown_id_without_mutation() {
        let mut host = host_with_nodes();
        host.state_mut().write().selected_node_id = Some("node_a".to_string());

        let error = host
            .apply_command(AgentCommand::SelectNode {
                node_id: "missing".to_string(),
            })
            .expect_err("unknown node should be rejected");

        assert_eq!(error.kind, AgentErrorKind::Validation);
        assert_eq!(
            host.state().read().selected_node_id.as_deref(),
            Some("node_a")
        );
        assert!(!host.history().state().can_undo);
    }

    #[test]
    fn clear_selection_uses_command_history() {
        let mut host = host_with_nodes();
        host.state_mut().write().selected_node_id = Some("node_a".to_string());

        host.apply_command(AgentCommand::ClearSelection)
            .expect("clear selection should apply");
        assert_eq!(host.state().read().selected_node_id, None);
        assert!(host.history().state().can_undo);
    }

    #[test]
    fn planned_select_branch_preserves_event_and_history_contract() {
        let mut host = host_with_nodes();

        let event = host
            .apply_command(AgentCommand::SelectNode {
                node_id: "node_a".to_string(),
            })
            .expect("planned select command should apply");

        assert_eq!(event.kind, AgentEventKind::CommandApplied);
        assert_eq!(event.message, "selected node 'node_a'");
        assert_eq!(event.affected_entities.len(), 1);
        assert_eq!(event.affected_entities[0].entity_type, "node");
        assert_eq!(event.affected_entities[0].entity_id, "node_a");
        assert_eq!(event.affected_entities[0].change, "selected");
        assert_eq!(
            host.history().recent_commands(1),
            vec!["Select Node".to_string()]
        );
    }

    #[test]
    fn planned_move_rejects_non_finite_position_without_state_or_history_mutation() {
        let mut host = ViewModelAgentHost::<DirectStateAccess>::direct(
            seaglass_types::pipeline::Pipeline::with_nodes(vec![Node::new(
                "node_a".try_into().expect("valid fixture ID"),
                "Node A",
            )]),
            edit_policy(),
            fixed_time(),
            fixed_instant(),
        );

        let error = host
            .apply_command(AgentCommand::MoveNode {
                node_id: "node_a".to_string(),
                position: AgentPosition {
                    x: f64::INFINITY,
                    y: PLANNED_MOVE_Y,
                },
            })
            .expect_err("planner should reject non-finite move position");

        assert_eq!(error.kind, AgentErrorKind::Validation);
        assert_eq!(error.path.as_deref(), Some("position.x"));
        assert!(host
            .state()
            .read()
            .get_node_by_id("node_a")
            .expect("node remains present")
            .position
            .is_none());
        assert!(!host.history().state().can_undo);
    }

    #[test]
    fn applies_add_node_through_command_history() {
        let pipeline = seaglass_types::pipeline::Pipeline::new();
        let mut host = ViewModelAgentHost::<DirectStateAccess>::direct(
            pipeline,
            edit_policy(),
            fixed_time(),
            fixed_instant(),
        );

        let event = host
            .apply_command(AgentCommand::AddNode {
                node: valid_agent_node("node_new", "Node New"),
            })
            .expect("add node command should apply");

        assert_eq!(event.kind, AgentEventKind::CommandApplied);
        let node = host
            .state()
            .read()
            .get_node_by_id("node_new")
            .expect("node should be added");
        assert_eq!(node.name, "Node New");
        assert_eq!(node.position.expect("position should be set").x, 10.0);
        assert!(host.history().state().can_undo);
    }

    #[test]
    fn add_node_undo_redo_round_trips_pipeline() {
        let pipeline = seaglass_types::pipeline::Pipeline::new();
        let mut host = ViewModelAgentHost::<DirectStateAccess>::direct(
            pipeline,
            edit_policy(),
            fixed_time(),
            fixed_instant(),
        );

        host.apply_command(AgentCommand::AddNode {
            node: valid_agent_node("node_new", "Node New"),
        })
        .expect("add node command should apply");
        assert_eq!(host.state().read().node_count(), 1);

        host.undo().expect("add node undo should restore snapshot");
        assert_eq!(host.state().read().node_count(), 0);

        host.redo().expect("add node redo should reapply command");
        assert_eq!(host.state().read().node_count(), 1);
    }

    #[test]
    fn delete_node_reuses_existing_viewmodel_command() {
        let mut host = ViewModelAgentHost::<DirectStateAccess>::direct(
            seaglass_types::pipeline::Pipeline::with_nodes(vec![
                Node::new("node_a".try_into().expect("valid fixture ID"), "Node A"),
                Node::new("node_b".try_into().expect("valid fixture ID"), "Node B"),
            ]),
            edit_policy(),
            fixed_time(),
            fixed_instant(),
        );

        host.apply_command(AgentCommand::DeleteNode {
            node_id: "node_a".to_string(),
        })
        .expect("delete command should apply");

        assert!(host.state().read().get_node_by_id("node_a").is_none());
        assert_eq!(host.state().read().node_count(), 1);
        assert!(host.history().state().can_undo);
    }

    #[test]
    fn delete_node_undo_redo_round_trips_pipeline() {
        let mut host = ViewModelAgentHost::<DirectStateAccess>::direct(
            seaglass_types::pipeline::Pipeline::with_nodes(vec![
                Node::new("node_a".try_into().expect("valid fixture ID"), "Node A"),
                Node::new("node_b".try_into().expect("valid fixture ID"), "Node B"),
            ]),
            edit_policy(),
            fixed_time(),
            fixed_instant(),
        );

        host.apply_command(AgentCommand::DeleteNode {
            node_id: "node_a".to_string(),
        })
        .expect("delete command should apply");
        assert!(host.state().read().get_node_by_id("node_a").is_none());

        host.undo()
            .expect("delete node undo should restore snapshot");
        assert!(host.state().read().get_node_by_id("node_a").is_some());
        assert_eq!(host.state().read().node_count(), 2);

        host.redo()
            .expect("delete node redo should reapply command");
        assert!(host.state().read().get_node_by_id("node_a").is_none());
        assert_eq!(host.state().read().node_count(), 1);
    }

    #[test]
    fn move_node_reuses_existing_viewmodel_command_with_explicit_merge_time() {
        let mut host = ViewModelAgentHost::<DirectStateAccess>::direct(
            seaglass_types::pipeline::Pipeline::with_nodes(vec![Node::new(
                "node_a".try_into().expect("valid fixture ID"),
                "Node A",
            )]),
            edit_policy(),
            fixed_time(),
            fixed_instant(),
        );

        host.apply_command(AgentCommand::MoveNode {
            node_id: "node_a".to_string(),
            position: AgentPosition {
                x: PLANNED_MOVE_X,
                y: PLANNED_MOVE_Y,
            },
        })
        .expect("move command should apply");

        let node = host
            .state()
            .read()
            .get_node_by_id("node_a")
            .expect("node should exist");
        let position = node.position.expect("node should be positioned");
        assert_eq!(f64::from(position.x), PLANNED_MOVE_X);
        assert_eq!(f64::from(position.y), PLANNED_MOVE_Y);
        assert!(host.history().state().can_undo);
    }

    #[test]
    fn move_node_undo_redo_round_trips_position() {
        let mut host = ViewModelAgentHost::<DirectStateAccess>::direct(
            seaglass_types::pipeline::Pipeline::with_nodes(vec![Node::new(
                "node_a".try_into().expect("valid fixture ID"),
                "Node A",
            )]),
            edit_policy(),
            fixed_time(),
            fixed_instant(),
        );

        host.apply_command(AgentCommand::MoveNode {
            node_id: "node_a".to_string(),
            position: AgentPosition {
                x: PLANNED_MOVE_X,
                y: PLANNED_MOVE_Y,
            },
        })
        .expect("move command should apply");

        host.undo().expect("move node undo should restore snapshot");
        assert!(host
            .state()
            .read()
            .get_node_by_id("node_a")
            .expect("node should exist")
            .position
            .is_none());

        host.redo().expect("move node redo should reapply command");
        let position = host
            .state()
            .read()
            .get_node_by_id("node_a")
            .expect("node should exist")
            .position
            .clone()
            .expect("node should be positioned after redo");
        assert_eq!(
            (f64::from(position.x), f64::from(position.y)),
            (PLANNED_MOVE_X, PLANNED_MOVE_Y)
        );
    }

    #[test]
    fn connect_nodes_reuses_existing_viewmodel_command() {
        let mut host = ViewModelAgentHost::<DirectStateAccess>::direct(
            seaglass_types::pipeline::Pipeline::with_nodes(vec![
                Node::new("source".try_into().expect("valid fixture ID"), "Source"),
                connectable_target(),
            ]),
            edit_policy(),
            fixed_time(),
            fixed_instant(),
        );

        host.apply_command(AgentCommand::ConnectNodes {
            from_node_id: "source".to_string(),
            to_node_id: "target".to_string(),
        })
        .expect("connect command should apply");

        let target = host
            .state()
            .read()
            .get_node_by_id("target")
            .expect("target node exists");
        assert_eq!(
            target.input_source,
            InputSource::Node("source".try_into().expect("valid fixture ID"))
        );
        assert!(host.history().state().can_undo);
    }

    #[test]
    fn connect_nodes_undo_redo_round_trips_input_source() {
        let mut host = ViewModelAgentHost::<DirectStateAccess>::direct(
            seaglass_types::pipeline::Pipeline::with_nodes(vec![
                Node::new("source".try_into().expect("valid fixture ID"), "Source"),
                connectable_target(),
            ]),
            edit_policy(),
            fixed_time(),
            fixed_instant(),
        );

        host.apply_command(AgentCommand::ConnectNodes {
            from_node_id: "source".to_string(),
            to_node_id: "target".to_string(),
        })
        .expect("connect command should apply");

        host.undo().expect("connect undo should restore snapshot");
        assert_eq!(
            host.state()
                .read()
                .get_node_by_id("target")
                .expect("target node exists")
                .input_source,
            InputSource::Original
        );

        host.redo().expect("connect redo should reapply command");
        assert_eq!(
            host.state()
                .read()
                .get_node_by_id("target")
                .expect("target node exists")
                .input_source,
            InputSource::Node("source".try_into().expect("valid fixture ID"))
        );
    }

    #[test]
    fn query_artifacts_returns_bounded_schema_and_sample_rows() {
        let mut node = Node::new(("source").try_into().expect("valid fixture ID"), "Source");
        node.output_df = Some(
            df!(
                "name" => &["alice", "bob", "carol"],
                "age" => &[30_i32, 25, 40]
            )
            .expect("valid dataframe")
            .into(),
        );
        let mut host = ViewModelAgentHost::<DirectStateAccess>::direct(
            seaglass_types::pipeline::Pipeline::with_nodes(vec![node]),
            AgentPolicy {
                permissions: vec![AgentPermission::Observe, AgentPermission::ReadArtifacts],
                trust_mode: AgentTrustMode::ReadOnly,
            },
            fixed_time(),
            fixed_instant(),
        );

        let payloads = host
            .query_artifacts(AgentArtifactQuery {
                handles: vec!["latest:source:output".to_string()],
                mode: AgentArtifactQueryMode::Sample,
                maximum_row_count: SAMPLE_ROW_LIMIT,
                byte_limit_bytes: SAMPLE_BYTE_LIMIT,
                cursor: None,
            })
            .expect("artifact query succeeds");

        assert_eq!(payloads.len(), 1);
        assert_eq!(payloads[0].schema.len(), 2);
        assert_eq!(payloads[0].sample_rows.len(), 2);
        assert_eq!(payloads[0].row_count, Some(3));
        let first_row = serde_json::to_string(&payloads[0].sample_rows[0])
            .expect("sample row serializes deterministically");
        assert_eq!(first_row, r#"{"name":"alice","age":30}"#);
        assert!(payloads[0].truncated);
        assert_eq!(payloads[0].next_cursor.as_deref(), Some("1"));
    }

    #[test]
    fn query_artifacts_rejects_malformed_handles() {
        let mut host = host_with_nodes_policy(artifact_read_policy());
        let error = host
            .query_artifacts(AgentArtifactQuery {
                handles: vec!["bad-handle".to_string()],
                mode: AgentArtifactQueryMode::Metadata,
                maximum_row_count: METADATA_ROW_LIMIT,
                byte_limit_bytes: METADATA_BYTE_LIMIT,
                cursor: None,
            })
            .expect_err("bad handle rejected");

        assert_eq!(error.kind, AgentErrorKind::Validation);
        assert_eq!(error.path.as_deref(), Some("handles"));
    }

    #[test]
    fn query_artifacts_rejects_empty_handle_fields() {
        let mut host = host_with_nodes_policy(artifact_read_policy());
        let error = host
            .query_artifacts(AgentArtifactQuery {
                handles: vec!["latest::output".to_string()],
                mode: AgentArtifactQueryMode::Metadata,
                maximum_row_count: METADATA_ROW_LIMIT,
                byte_limit_bytes: METADATA_BYTE_LIMIT,
                cursor: None,
            })
            .expect_err("empty handle field rejected");

        assert_eq!(error.kind, AgentErrorKind::Validation);
        assert_eq!(error.path.as_deref(), Some("handles"));
    }

    #[test]
    fn query_artifacts_rejects_missing_dataframe_payload_without_history_mutation() {
        let mut host = host_with_nodes_policy(artifact_read_policy());
        let error = host
            .query_artifacts(AgentArtifactQuery {
                handles: vec!["latest:node_a:output".to_string()],
                mode: AgentArtifactQueryMode::Metadata,
                maximum_row_count: METADATA_ROW_LIMIT,
                byte_limit_bytes: METADATA_BYTE_LIMIT,
                cursor: None,
            })
            .expect_err("missing dataframe payload should fail explicitly");

        assert_eq!(error.kind, AgentErrorKind::Validation);
        assert_eq!(error.path.as_deref(), Some("handles"));
        assert!(error.message.contains("no dataframe payload"));
        assert!(!host.history().state().can_undo);
    }

    #[test]
    fn preview_patch_rejects_connection_to_inferred_source_without_mutating_state() {
        let mut host = ViewModelAgentHost::<DirectStateAccess>::direct(
            seaglass_types::pipeline::Pipeline::with_nodes(vec![Node::new(
                "source".try_into().expect("valid fixture ID"),
                "Source",
            )]),
            preview_policy(),
            fixed_time(),
            fixed_instant(),
        );

        let preview = host
            .preview_patch(AgentPatch {
                summary: "add and connect target".to_string(),
                base_revision: None,
                commands: vec![
                    AgentCommand::AddNode {
                        node: valid_agent_node("target", "Target"),
                    },
                    AgentCommand::ConnectNodes {
                        from_node_id: "source".to_string(),
                        to_node_id: "target".to_string(),
                    },
                ],
            })
            .expect("patch preview should succeed");

        assert_eq!(
            preview.patch_id,
            AgentPatchId("viewmodel-preview-1".to_string())
        );
        assert_eq!(preview.blocking_errors.len(), 1);
        assert_eq!(preview.blocking_errors[0].kind, AgentErrorKind::Execution);
        assert!(preview.blocking_errors[0]
            .message
            .contains("does not accept a primary input"));
        assert_eq!(preview.changed_entities.len(), 1);
        assert!(host.state().read().get_node_by_id("target").is_none());
        assert!(!host.history().state().can_undo);
    }

    #[test]
    fn preview_patch_blocks_invalid_later_command_without_partial_source_mutation() {
        let mut host = ViewModelAgentHost::<DirectStateAccess>::direct(
            seaglass_types::pipeline::Pipeline::with_nodes(vec![Node::new(
                "source".try_into().expect("valid fixture ID"),
                "Source",
            )]),
            preview_policy(),
            fixed_time(),
            fixed_instant(),
        );

        let preview = host
            .preview_patch(AgentPatch {
                summary: "add then fail".to_string(),
                base_revision: None,
                commands: vec![
                    AgentCommand::AddNode {
                        node: valid_agent_node("target", "Target"),
                    },
                    AgentCommand::ConnectNodes {
                        from_node_id: "target".to_string(),
                        to_node_id: "missing".to_string(),
                    },
                ],
            })
            .expect("patch preview should return a blocking preview");

        assert_eq!(preview.blocking_errors.len(), 1);
        assert_eq!(preview.blocking_errors[0].kind, AgentErrorKind::Validation);
        assert!(preview.blocking_errors[0]
            .message
            .contains("node 'missing' does not exist"));
        assert_eq!(preview.changed_entities.len(), 1);
        assert!(host.state().read().get_node_by_id("target").is_none());
        assert!(!host.history().state().can_undo);
    }

    #[test]
    fn preview_patch_requires_preview_permission() {
        let mut host = host_with_nodes();

        let error = host
            .preview_patch(AgentPatch {
                summary: "select".to_string(),
                base_revision: None,
                commands: vec![AgentCommand::SelectNode {
                    node_id: "node_a".to_string(),
                }],
            })
            .expect_err("preview permission should be required");

        assert_eq!(error.kind, AgentErrorKind::PermissionDenied);
        assert_eq!(host.state().read().selected_node_id, None);
    }

    #[test]
    fn unmapped_validation_command_fails_closed_without_history_mutation() {
        let mut host = ViewModelAgentHost::<DirectStateAccess>::direct(
            seaglass_types::pipeline::Pipeline::with_nodes(vec![Node::new(
                "node_a".try_into().expect("valid fixture ID"),
                "A",
            )]),
            AgentPolicy {
                permissions: vec![AgentPermission::Observe, AgentPermission::Validate],
                trust_mode: AgentTrustMode::ApprovalRequired,
            },
            fixed_time(),
            fixed_instant(),
        );

        let error = host
            .apply_command(AgentCommand::RunValidation)
            .expect_err("unmapped validation command should fail closed");

        assert_eq!(error.kind, AgentErrorKind::UnsupportedOperation);
        assert!(error.message.contains("run_validation"));
        assert_eq!(host.state().read().selected_node_id, None);
        assert!(!host.history().state().can_undo);
    }

    #[test]
    fn lifecycle_methods_fail_closed_without_state_mutation() {
        let mut host = host_with_nodes();
        host.state_mut().write().selected_node_id = Some("node_a".to_string());

        let commit_error = host
            .commit_patch(&AgentPatchId("missing".to_string()))
            .expect_err("patch commit is not implemented");
        let discard_error = host
            .discard_patch(&AgentPatchId("missing".to_string()))
            .expect_err("patch discard is not implemented");
        let rollback_error = host
            .rollback_transaction(&AgentTransactionId("txn".to_string()))
            .expect_err("transaction rollback is not implemented");

        assert_eq!(commit_error.kind, AgentErrorKind::UnsupportedOperation);
        assert_eq!(discard_error.kind, AgentErrorKind::UnsupportedOperation);
        assert_eq!(rollback_error.kind, AgentErrorKind::UnsupportedOperation);
        assert_eq!(
            host.state().read().selected_node_id.as_deref(),
            Some("node_a")
        );
        assert!(!host.history().state().can_undo);
    }

    #[test]
    fn read_only_policy_denies_selection() {
        let pipeline = seaglass_types::pipeline::Pipeline::with_nodes(vec![Node::new(
            "node_a".try_into().expect("valid fixture ID"),
            "A",
        )]);
        let mut host = ViewModelAgentHost::<DirectStateAccess>::direct(
            pipeline,
            AgentPolicy::read_only(),
            fixed_time(),
            fixed_instant(),
        );

        let error = host
            .apply_command(AgentCommand::SelectNode {
                node_id: "node_a".to_string(),
            })
            .expect_err("read-only policy should reject selection");

        assert_eq!(error.kind, AgentErrorKind::PermissionDenied);
        assert_eq!(host.state().read().selected_node_id, None);
        assert!(!host.history().state().can_undo);
    }

    #[test]
    fn artifact_query_requires_read_artifacts_permission_without_state_mutation() {
        let mut host = host_with_nodes();
        host.state_mut().write().selected_node_id = Some("node_a".to_string());

        let error = host
            .query_artifacts(AgentArtifactQuery {
                handles: vec!["latest:node_a:output".to_string()],
                mode: AgentArtifactQueryMode::Metadata,
                maximum_row_count: METADATA_ROW_LIMIT,
                byte_limit_bytes: METADATA_BYTE_LIMIT,
                cursor: None,
            })
            .expect_err("artifact query should require ReadArtifacts permission");

        assert_eq!(error.kind, AgentErrorKind::PermissionDenied);
        assert!(error.message.contains("ReadArtifacts"));
        assert_eq!(
            host.state().read().selected_node_id.as_deref(),
            Some("node_a")
        );
        assert!(!host.history().state().can_undo);
    }

    #[test]
    fn run_planning_requires_run_pipeline_permission_without_state_mutation() {
        let mut host = host_with_nodes();
        host.state_mut().write().selected_node_id = Some("node_a".to_string());

        let error = host
            .plan_run(AgentRunRequest::default())
            .expect_err("run planning should require RunPipeline permission");

        assert_eq!(error.kind, AgentErrorKind::PermissionDenied);
        assert!(error.message.contains("RunPipeline"));
        assert_eq!(
            host.state().read().selected_node_id.as_deref(),
            Some("node_a")
        );
        assert!(!host.history().state().can_undo);
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn live_preview_input_table() -> seaglass_runtime::RuntimeTable {
        seaglass_runtime::RuntimeTable::new(vec![
            seaglass_runtime::RuntimeColumn::new(
                "id",
                vec![
                    seaglass_runtime::RuntimeValue::Integer(1),
                    seaglass_runtime::RuntimeValue::Integer(2),
                ],
            )
            .expect("id column"),
            seaglass_runtime::RuntimeColumn::new(
                "status",
                vec![
                    seaglass_runtime::RuntimeValue::Text("ok".to_string()),
                    seaglass_runtime::RuntimeValue::Text("warn".to_string()),
                ],
            )
            .expect("status column"),
        ])
        .expect("runtime table from columns")
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::ambient_env,
            reason = "native integration test writes an executable fixture script under the OS temp directory"
        )
    )]
    #[test]
    fn attach_process_ports_and_live_preview_evaluates_persistent_provider() {
        use std::os::unix::fs::PermissionsExt;

        const PORT_TIMEOUT_MS: u64 = 5_000;
        const PORT_MAX_RESPONSE_BYTES: u64 = 65_536;
        const PORT_MAX_ROWS: u64 = 1_000;
        const PORT_MAX_PAYLOAD_BYTES: u64 = 1024 * 1024;
        const SCRIPT_EXECUTABLE_MODE: u32 = 0o700;

        let script_path =
            std::env::temp_dir().join(format!("seaglass-vm-port-{}.sh", std::process::id()));
        let proto = seaglass_registry_model::PROCESS_PORT_PROTOCOL_VERSION;
        let script = format!(
            "#!/bin/sh\nwhile IFS= read -r req; do\n  printf '%s\\n' '{{\"kind\":\"manifest\",\"protocol_version\":\"{proto}\",\"manifest\":{{\"abi_version\":\"seaglass.plugin-abi.v1\",\"provider\":{{\"name\":\"vm-live-port\",\"version\":\"1.0.0\",\"display_name\":\"VM Live Port\",\"description\":\"Interactive preview port\",\"adapter\":\"process\",\"capabilities\":[\"source_read\",\"process_spawn\"]}},\"operations\":[],\"source_endpoints\":[],\"sink_endpoints\":[]}}}}'\ndone\n"
        );
        std::fs::write(&script_path, script).expect("write script");
        std::fs::set_permissions(
            &script_path,
            std::fs::Permissions::from_mode(SCRIPT_EXECUTABLE_MODE),
        )
        .expect("chmod 0700");

        let mut host = ViewModelAgentHost::<DirectStateAccess>::direct(
            seaglass_types::pipeline::Pipeline::with_nodes(vec![Node::new(
                "pass".try_into().expect("valid id"),
                "Pass",
            )]),
            AgentPolicy::read_only(),
            fixed_time(),
            fixed_instant(),
        );
        let config = seaglass_registry_model::ProcessPortHostConfig {
            schema_version: seaglass_registry_model::PROCESS_PORT_HOST_CONFIG_SCHEMA_VERSION
                .to_string(),
            executable: script_path.to_string_lossy().to_string(),
            args: Vec::new(),
            timeout_ms: PORT_TIMEOUT_MS,
            max_response_bytes: PORT_MAX_RESPONSE_BYTES,
            max_rows: PORT_MAX_ROWS,
            max_payload_bytes: PORT_MAX_PAYLOAD_BYTES,
            allowed_capabilities: vec![
                seaglass_registry_model::ProviderCapability::SourceRead,
                seaglass_registry_model::ProviderCapability::ProcessSpawn,
            ],
            handoff_dir: None,
            inline_payload_threshold_bytes: None,
            session_mode: None,
            sandbox: None,
            preferred_format: None,
            handoff_transport: None,
            executable_blake3: None,
        };
        let manifests = host
            .attach_process_ports(vec![config])
            .expect("attach_process_ports should handshake persistent port");
        std::fs::remove_file(&script_path).expect("remove temporary port script");
        assert_eq!(manifests.len(), 1);
        assert_eq!(manifests[0].provider.name, "vm-live-port");
        assert!(host.provider_host().is_some());

        let preview = host
            .evaluate_live_preview(Some(live_preview_input_table()), true)
            .expect("evaluate_live_preview succeeds with attached provider host");
        assert_eq!(preview.output.row_count(), 2);
    }
}
