#[derive(Default)]
struct RecordingHost {
    applied_command: Option<AgentCommand>,
    observe_calls: std::sync::atomic::AtomicUsize,
}

impl AgentObservationHost for RecordingHost {
    fn observe(&self) -> AgentResult<AgentObservation> {
        self.observe_calls
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Ok(sample_observation())
    }
}

impl AgentMutationHost for RecordingHost {
    fn apply_command(&mut self, command: AgentCommand) -> AgentResult<AgentEvent> {
        self.applied_command = Some(command);
        Ok(event(AgentEventKind::CommandApplied))
    }

    fn preview_patch(&mut self, _patch: AgentPatch) -> AgentResult<crate::AgentPatchPreview> {
        Err(unsupported("not needed".to_string()))
    }

    fn commit_patch(&mut self, _patch_id: &AgentPatchId) -> AgentResult<AgentEvent> {
        Ok(event(AgentEventKind::PatchCommitted))
    }

    fn discard_patch(&mut self, _patch_id: &AgentPatchId) -> AgentResult<AgentEvent> {
        Ok(event(AgentEventKind::PatchDiscarded))
    }

    fn rollback_transaction(
        &mut self,
        _transaction_id: &crate::AgentTransactionId,
    ) -> AgentResult<AgentEvent> {
        Ok(event(AgentEventKind::TransactionRolledBack))
    }
}

impl AgentExecutionHost for RecordingHost {
    fn run_validation(&mut self) -> AgentResult<AgentEvent> {
        Ok(event(AgentEventKind::ValidationRun))
    }

    fn run_pipeline(&mut self) -> AgentResult<AgentEvent> {
        Ok(event(AgentEventKind::PipelineRun))
    }
}

impl AgentArtifactHost for RecordingHost {}
impl AgentRunHost for RecordingHost {}

fn sample_observation() -> AgentObservation {
    AgentObservation {
        session: AgentSessionObservation::default(),
        project: None,
        selected_node: None,
        selected_node_id: Some("node_a".to_string()),
        graph: GraphObservation {
            node_count: 1,
            edge_count: 0,
            nodes: vec![NodeObservation {
                id: "node_a".to_string(),
                name: Some("Node A".to_string()),
                kind: Some("input".to_string()),
                transformation_count: 0,
                validation_count: 0,
            }],
        },
        pipeline: PipelineObservation {
            node_count: 1,
            dirty_node_count: 0,
            has_input_data: true,
            summary: Some("1 node".to_string()),
        },
        latest_validation: None,
        latest_run: Some(RunObservation {
            status: RunStatus::Succeeded,
            run_id: None,
            summary: Some("ok".to_string()),
            scope: None,
            progress: None,
            artifact_count: 1,
            artifacts: vec![crate::AgentArtifactObservation {
                handle: "latest:node_a:output".to_string(),
                kind: "node_output".to_string(),
                summary: Some("node_a output".to_string()),
                node_id: Some("node_a".to_string()),
                mime_type: Some("application/json".to_string()),
                row_count: None,
                byte_count: None,
            }],
        }),
        denied_actions: Vec::new(),
        available_actions: vec![AgentAvailableAction {
            kind: crate::AgentActionKind::Observe,
            reason: None,
        }],
        policy: AgentPolicy {
            permissions: vec![AgentPermission::Observe],
            trust_mode: AgentTrustMode::ReadOnly,
        },
        audit: AuditObservation::default(),
        event_cursor: None,
    }
}

fn event(kind: AgentEventKind) -> AgentEvent {
    AgentEvent {
        kind,
        message: "ok".to_string(),
        affected_entities: vec![AgentChangedEntity {
            entity_type: "node".to_string(),
            entity_id: "node_a".to_string(),
            change: "updated".to_string(),
        }],
        sequence: None,
        revision: None,
    }
}
