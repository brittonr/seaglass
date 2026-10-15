/// Observation capability implemented by native, browser, and test shells.
pub trait AgentObservationHost {
    fn observe(&self) -> AgentResult<AgentObservation>;
}

/// Semantic mutation capability implemented by an agent host shell.
pub trait AgentMutationHost {
    fn apply_command(&mut self, command: AgentCommand) -> AgentResult<AgentEvent>;
    fn preview_patch(&mut self, patch: AgentPatch) -> AgentResult<AgentPatchPreview>;
    fn commit_patch(&mut self, patch_id: &AgentPatchId) -> AgentResult<AgentEvent>;
    fn discard_patch(&mut self, patch_id: &AgentPatchId) -> AgentResult<AgentEvent>;
    fn rollback_transaction(
        &mut self,
        transaction_id: &AgentTransactionId,
    ) -> AgentResult<AgentEvent>;
}

/// Validation and pipeline execution capability implemented by an agent shell.
pub trait AgentExecutionHost {
    fn run_validation(&mut self) -> AgentResult<AgentEvent>;
    fn run_pipeline(&mut self) -> AgentResult<AgentEvent>;
}

/// Artifact query capability with a bounded observation-backed default.
pub trait AgentArtifactHost: AgentObservationHost {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::defaulting_trait_method,
            reason = "the bounded observation-backed query is the safe shared behavior for every artifact host"
        )
    )]
    fn query_artifacts(
        &mut self,
        query: AgentArtifactQuery,
    ) -> AgentResult<Vec<AgentArtifactPayload>> {
        query.validate_bounds()?;
        if query.handles.is_empty() {
            return Ok(Vec::new());
        }
        let observation = self.observe()?;
        resolve_observation_artifacts(&observation, &query)
    }
}

/// Run planning and launch capability composed from observation and execution roles.
pub trait AgentRunHost: AgentObservationHost + AgentExecutionHost {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::defaulting_trait_method,
            reason = "run planning is a deterministic projection shared by all host shells"
        )
    )]
    fn plan_run(&mut self, request: AgentRunRequest) -> AgentResult<AgentRunPlan> {
        let observation = self.observe()?;
        Ok(plan_from_observation(&observation, request))
    }

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::defaulting_trait_method,
            reason = "the default enforces dry-run non-mutation before shell execution"
        )
    )]
    fn start_run(&mut self, request: AgentRunRequest) -> AgentResult<AgentEvent> {
        if request.dry_run {
            let _plan = self.plan_run(request)?;
            return Ok(AgentEvent {
                kind: AgentEventKind::PipelineRun,
                message: "dry-run plan generated".to_string(),
                affected_entities: Vec::new(),
                sequence: None,
                revision: None,
            });
        }
        self.run_pipeline()
    }
}

/// Complete native host contract composed from cohesive capability roles.
#[cfg(not(target_arch = "wasm32"))]
pub trait AgentHost:
    AgentObservationHost
    + AgentMutationHost
    + AgentExecutionHost
    + AgentArtifactHost
    + AgentRunHost
    + Send
    + Sync
{
}

#[cfg(not(target_arch = "wasm32"))]
impl<T> AgentHost for T where
    T: AgentObservationHost
        + AgentMutationHost
        + AgentExecutionHost
        + AgentArtifactHost
        + AgentRunHost
        + Send
        + Sync
{
}

/// Complete browser host contract without native thread-safety bounds.
#[cfg(target_arch = "wasm32")]
pub trait AgentHost:
    AgentObservationHost + AgentMutationHost + AgentExecutionHost + AgentArtifactHost + AgentRunHost
{
}

#[cfg(target_arch = "wasm32")]
impl<T> AgentHost for T where
    T: AgentObservationHost
        + AgentMutationHost
        + AgentExecutionHost
        + AgentArtifactHost
        + AgentRunHost
{
}

/// Resolve artifact metadata from an observation using the common bounded contract.
pub fn resolve_observation_artifacts(
    observation: &AgentObservation,
    query: &AgentArtifactQuery,
) -> AgentResult<Vec<AgentArtifactPayload>> {
    query.validate_bounds()?;
    if query.handles.is_empty() {
        return Ok(Vec::new());
    }

    let run = latest_run_with_artifacts(observation)?;
    query
        .handles
        .iter()
        .map(|handle| resolve_observation_artifact(run, handle, query.mode))
        .collect()
}

fn latest_run_with_artifacts(observation: &AgentObservation) -> AgentResult<&RunObservation> {
    observation.latest_run.as_ref().ok_or_else(|| {
        AgentError::validation("no latest run artifacts are available", Some("handles"))
    })
}

fn resolve_observation_artifact(
    run: &RunObservation,
    handle: &str,
    mode: AgentArtifactQueryMode,
) -> AgentResult<AgentArtifactPayload> {
    run.artifacts
        .iter()
        .find(|artifact| artifact.handle == handle)
        .map(|artifact| AgentArtifactPayload::from_observation(artifact, mode))
        .ok_or_else(|| {
            AgentError::validation(
                format!("artifact handle '{handle}' was not found"),
                Some("handles"),
            )
        })
}

/// Build a conservative dry-run plan from current observation state.
pub fn plan_from_observation(
    observation: &AgentObservation,
    request: AgentRunRequest,
) -> AgentRunPlan {
    let blocking_errors = observation_count_blocking_errors(observation);
    let selected = observation.selected_node_id.clone();
    let affected_node_ids = affected_node_ids(observation, &request.scope, selected);
    let expected_artifact_handles = affected_node_ids
        .iter()
        .map(|node_id| format!("latest:{node_id}:output"))
        .collect();
    AgentRunPlan {
        request,
        affected_node_ids,
        skipped_node_ids: Vec::new(),
        expected_artifact_handles,
        blocking_errors,
        summary: Some("dry-run plan derived from current agent observation".to_string()),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "run scope projection clones owned node identifiers through non-const collection APIs"
    )
)]
fn affected_node_ids(
    observation: &AgentObservation,
    scope: &AgentRunScope,
    selected: Option<String>,
) -> Vec<String> {
    match scope {
        AgentRunScope::FullPipeline | AgentRunScope::ValidationOnly => observation
            .graph
            .nodes
            .iter()
            .map(|node| node.id.clone())
            .collect(),
        AgentRunScope::SelectedNode => selected.into_iter().collect(),
        AgentRunScope::Node { node_id }
        | AgentRunScope::Upstream { node_id }
        | AgentRunScope::Downstream { node_id } => vec![node_id.clone()],
    }
}

fn observation_count_blocking_errors(observation: &AgentObservation) -> Vec<AgentError> {
    let visible_node_count = observation.graph.nodes.len();
    [
        missing_visible_count_error(
            "graph.node_count",
            observation.graph.node_count,
            visible_node_count,
        ),
        missing_visible_count_error(
            "pipeline.node_count",
            observation.pipeline.node_count,
            visible_node_count,
        ),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn missing_visible_count_error(
    path: &'static str,
    count: u32,
    visible_count: usize,
) -> Option<AgentError> {
    count_less_than_visible(count, visible_count).then(|| {
        AgentError::validation(
            format!("{path} {count} is less than {visible_count} visible graph nodes"),
            Some(path),
        )
    })
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "checked platform-width conversion uses the non-const TryFrom trait API"
    )
)]
fn count_less_than_visible(count: u32, visible_count: usize) -> bool {
    match usize::try_from(count) {
        Ok(count) => count < visible_count,
        Err(_) => false,
    }
}

include!("host/support.rs");
