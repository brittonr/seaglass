    #[test]
    fn pure_graph_validation_rejects_duplicate_validation_names() {
        let value = serde_json::json!({
            "pipeline": [{
                "id": NODE_A,
                "validations": [
                    {"name": "quality", "error_message": "first"},
                    {"name": "quality", "error_message": "second"}
                ]
            }]
        });
        let kinds = validation_kinds(&value);

        assert!(kinds.contains(&PipelineGraphViolationKind::DuplicateValidationName));
    }

    #[test]
    fn pure_graph_validation_accepts_valid_state_machine_trace() {
        let value = serde_json::json!({
            "pipeline": [{"id": NODE_A}, {"id": NODE_B}],
            "state_machine": {
                "node_traces": [
                    {
                        "node_id": NODE_A,
                        "initial": "idle",
                        "final": "completed",
                        "transitions": [
                            {"from": "idle", "to": "idle", "event": "mark_dirty", "dirty": true},
                            {"from": "idle", "to": "running", "event": "start"},
                            {"from": "running", "to": "completed", "event": "complete", "dirty": false}
                        ]
                    },
                    {
                        "node_id": NODE_B,
                        "initial": "idle",
                        "final": "cached",
                        "transitions": [
                            {"from": "idle", "to": "cached", "event": "cache_hit", "input_hash": INPUT_HASH, "output_hash": OUTPUT_HASH, "dirty": false}
                        ]
                    }
                ]
            }
        });
        let facts = pipeline_graph_facts_from_value(&value);
        let validation = validate_pipeline_graph_facts(&facts);

        let final_state = facts
            .state_machine
            .as_ref()
            .and_then(|state_machine| state_machine.node_traces.first())
            .and_then(|trace| trace.final_state.as_deref());

        assert!(validation.violations.is_empty());
        assert_eq!(final_state, Some("completed"));
    }

    #[test]
    fn pure_graph_validation_rejects_state_machine_trace_mismatches() {
        let value = serde_json::json!({
            "pipeline": [{"id": NODE_A}],
            "state_machine": {
                "node_traces": [
                    {"node_id": MISSING_NODE, "transitions": []},
                    {
                        "node_id": NODE_A,
                        "initial": "idle",
                        "final": "completed",
                        "transitions": [
                            {"from": "running", "to": "error", "event": "fail"}
                        ]
                    },
                    {
                        "node_id": NODE_A,
                        "initial": "idle",
                        "transitions": [
                            {"from": "idle", "to": "running", "event": "start", "message": "not an error"}
                        ]
                    },
                    {
                        "node_id": NODE_A,
                        "initial": "idle",
                        "transitions": [
                            {"from": "idle", "to": "cached", "event": "cache_hit", "dirty": true}
                        ]
                    },
                    {
                        "node_id": NODE_A,
                        "initial": "idle",
                        "transitions": [
                            {"from": "idle", "to": "idle", "event": "mark_dirty", "dirty": false}
                        ]
                    },
                    {
                        "node_id": NODE_A,
                        "initial": "idle",
                        "transitions": [
                            {"from": "idle", "to": "running", "event": "start"},
                            {"from": "running", "to": "completed", "event": "complete", "input_hash": INPUT_HASH, "dirty": false}
                        ]
                    },
                    {"node_id": NODE_A, "transitions": []}
                ]
            }
        });
        let kinds = validation_kinds(&value);

        assert!(kinds.contains(&PipelineGraphViolationKind::UnknownStateMachineNode));
        assert!(kinds.contains(&PipelineGraphViolationKind::DuplicateStateMachineTrace));
        assert!(kinds.contains(&PipelineGraphViolationKind::StateTransitionMismatch));
        assert!(kinds.contains(&PipelineGraphViolationKind::StateFinalMismatch));
        assert!(kinds.contains(&PipelineGraphViolationKind::MissingStateErrorMessage));
        assert!(kinds.contains(&PipelineGraphViolationKind::UnexpectedStateMessage));
        assert!(kinds.contains(&PipelineGraphViolationKind::MissingStateCacheHash));
        assert!(kinds.contains(&PipelineGraphViolationKind::StateDirtyMismatch));
        assert!(kinds.contains(&PipelineGraphViolationKind::PartialStateCacheHash));
    }

    #[test]
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "aggregate test oracle checks the complete validation result"))]
    fn pure_graph_validation_rejects_successful_node_with_failed_dependency() {
        let value = serde_json::json!({
            "pipeline": [
                {"id": NODE_A},
                {"id": NODE_B, "input_source": NODE_A}
            ],
            "state_machine": {
                "node_traces": [
                    {
                        "node_id": NODE_A,
                        "initial": "idle",
                        "transitions": [
                            {"from": "idle", "to": "error", "event": "reject", "message": "missing input"}
                        ]
                    },
                    {
                        "node_id": NODE_B,
                        "initial": "idle",
                        "transitions": [
                            {"from": "idle", "to": "running", "event": "start"},
                            {"from": "running", "to": "completed", "event": "complete", "dirty": false}
                        ]
                    }
                ]
            }
        });
        let kinds = validation_kinds(&value);

        assert!(kinds.contains(&PipelineGraphViolationKind::StateDependencyNotSuccessful));
    }

    #[test]
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "aggregate test oracle checks the complete validation result"))]
    fn pure_graph_validation_rejects_successful_node_without_dependency_trace() {
        let value = serde_json::json!({
            "pipeline": [
                {"id": NODE_A},
                {"id": NODE_B, "input_source": NODE_A}
            ],
            "state_machine": {
                "node_traces": [
                    {
                        "node_id": NODE_B,
                        "initial": "idle",
                        "transitions": [
                            {"from": "idle", "to": "running", "event": "start"},
                            {"from": "running", "to": "completed", "event": "complete", "dirty": false}
                        ]
                    }
                ]
            }
        });
        let kinds = validation_kinds(&value);

        assert!(kinds.contains(&PipelineGraphViolationKind::MissingStateDependencyTrace));
    }

    #[test]
    fn pure_graph_validation_reports_node_field_and_reason_for_semantic_mistakes() {
        let value = serde_json::json!({
            "pipeline": [{
                "id": NODE_A,
                "validations": [{
                    "name": "bad",
                    "error_message": "bad",
                    "tags": ["quality", "quality"]
                }]
            }]
        });
        let validation = validate_pipeline_graph_value(&value);
        let duplicate = validation
            .violations
            .iter()
            .find(|violation| violation.kind == PipelineGraphViolationKind::DuplicateValidationTag)
            .expect("duplicate validation tag should be reported");

        assert_eq!(duplicate.node_id, NODE_A);
        assert_eq!(duplicate.field, FIELD_VALIDATIONS);
        assert!(duplicate.message.contains("duplicates tag"));
    }
