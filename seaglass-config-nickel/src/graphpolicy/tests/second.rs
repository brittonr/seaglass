    #[test]
    fn pure_graph_validation_extracts_semantic_facts_without_runtime_dependencies() {
        let facts = pipeline_graph_facts_from_value(&valid_pipeline());

        assert_eq!(
            facts.nodes[0].transformations[2].type_name.as_deref(),
            Some(DECLARED_PLUGIN_TRANSFORM)
        );
        assert_eq!(
            facts.nodes[0].transformations[2].output_mode,
            Some(OutputModeFact::CustomColumn("custom_name".to_string()))
        );
        assert!(facts.nodes[0].transformations[2].enabled);
        assert_eq!(
            facts.nodes[1].transformations[0].split_condition_fields,
            SplitConditionFields {
                has_where_clause: true,
                has_condition: false,
            }
        );
        assert_eq!(
            facts.nodes[0].validations[0].name,
            Some(TextFact::String("required".to_string()))
        );
        assert_eq!(
            facts.nodes[0].validations[0].color,
            Some(TextFact::String("#FF5733".to_string()))
        );
        assert_eq!(facts.nodes[0].validations[0].tags.len(), 2);
    }

    #[test]
    fn pure_graph_validation_rejects_reserved_and_ambiguous_node_ids() {
        let value = serde_json::json!({
            "pipeline": [
                {"id": "original"},
                {"id": "node-a:unmatched"}
            ]
        });
        let kinds = validation_kinds(&value);

        assert!(kinds.contains(&PipelineGraphViolationKind::ReservedNodeId));
        assert!(kinds.contains(&PipelineGraphViolationKind::AmbiguousUnmatchedNodeId));
    }

    #[test]
    fn pure_graph_validation_rejects_unsafe_node_ids() {
        let value = serde_json::json!({
            "pipeline": [
                {"id": "node bad"},
                {"id": "node/escape"},
                {"id": "node\\escape"},
                {"id": "node..escape"}
            ]
        });
        let invalid_count = validation_kinds(&value)
            .into_iter()
            .filter(|kind| *kind == PipelineGraphViolationKind::InvalidNodeId)
            .count();

        assert_eq!(invalid_count, UNSAFE_NODE_ID_FIXTURE_COUNT);
    }

    #[test]
    fn pure_graph_validation_rejects_duplicate_missing_self_and_cycle_references() {
        let value = serde_json::json!({
            "pipeline": [
                {"id": NODE_A, "input_source": NODE_B},
                {"id": NODE_B, "input_source": NODE_A},
                {"id": NODE_C, "input_source": MISSING_NODE},
                {"id": NODE_D, "input_source": NODE_D},
                {"id": NODE_D, "input_source": "original"}
            ]
        });
        let kinds = validation_kinds(&value);

        assert!(kinds.contains(&PipelineGraphViolationKind::DuplicateNodeId));
        assert!(kinds.contains(&PipelineGraphViolationKind::DanglingReference));
        assert!(kinds.contains(&PipelineGraphViolationKind::SelfReference));
        assert!(kinds.contains(&PipelineGraphViolationKind::UnsupportedCycle));
    }

    #[test]
    fn pure_graph_validation_rejects_unmatched_source_without_conditional_split() {
        let value = serde_json::json!({
            "pipeline": [
                {"id": NODE_A, "input_source": "original"},
                {"id": NODE_B, "input_source": "node-a:unmatched"}
            ]
        });
        let kinds = validation_kinds(&value);

        assert!(kinds.contains(&PipelineGraphViolationKind::InvalidUnmatchedReference));
    }

    #[test]
    fn pure_graph_validation_rejects_unmatched_source_from_disabled_conditional_split() {
        let value = serde_json::json!({
            "pipeline": [
                {"id": NODE_A, "input_source": "original", "transformations": [
                    {"type": "ConditionalSplit", "enabled": false}
                ]},
                {"id": NODE_B, "input_source": "node-a:unmatched"}
            ]
        });
        let kinds = validation_kinds(&value);

        assert!(kinds.contains(&PipelineGraphViolationKind::InvalidUnmatchedReference));
    }

    #[test]
    fn pure_graph_validation_accepts_filter_predicate_sources() {
        let value = serde_json::json!({
            "pipeline": [
                {"id": NODE_A, "transformations": [
                    {"type": "Filter", "where_clause": "age >= 18", "index": 0}
                ]},
                {"id": NODE_B, "transformations": [
                    {"type": "Filter", "params": {"where_clause": "status = 'active'"}, "index": 0}
                ]},
                {"id": NODE_C, "transformations": [
                    {"type": "Filter", "params": {"condition": "country = 'US'"}, "index": 0}
                ]}
            ]
        });
        let validation = validate_pipeline_graph_value(&value);

        assert!(validation.violations.is_empty());
    }

    #[test]
    fn pure_graph_validation_rejects_filter_predicate_source_mismatches() {
        let value = serde_json::json!({
            "pipeline": [
                {"id": NODE_A, "transformations": [
                    {"type": "Filter", "index": 0}
                ]},
                {"id": NODE_B, "transformations": [
                    {"type": "Filter", "where_clause": "age >= 18", "params": {"condition": "status = 'active'"}, "index": 0}
                ]},
                {"id": NODE_C, "transformations": [
                    {"type": "Filter", "params": {"condition": ""}, "index": 0}
                ]}
            ]
        });
        let kinds = validation_kinds(&value);

        assert!(kinds.contains(&PipelineGraphViolationKind::MissingFilterPredicate));
        assert!(kinds.contains(&PipelineGraphViolationKind::AmbiguousFilterPredicate));
        assert!(kinds.contains(&PipelineGraphViolationKind::InvalidFilterPredicate));
    }

    #[test]
    fn pure_graph_validation_rejects_conditional_split_semantic_mismatches() {
        let value = serde_json::json!({
            "pipeline": [
                {"id": NODE_A, "transformations": [
                    {"type": "ConditionalSplit", "params": {"where_clause": ""}, "index": 0}
                ]},
                {"id": NODE_B, "transformations": [
                    {"type": "ConditionalSplit", "params": {"where_clause": "age >= 18"}, "index": 0},
                    {"type": "ConditionalSplit", "params": {"condition": "status = 'active'"}, "index": 1}
                ]},
                {"id": NODE_C, "transformations": [
                    {"type": "ConditionalSplit", "params": {"where_clause": "age >= 18"}, "index": 0},
                    {"type": "UpperCase", "column": "name", "index": 1}
                ]}
            ]
        });
        let kinds = validation_kinds(&value);

        assert!(kinds.contains(&PipelineGraphViolationKind::MissingConditionalSplitCondition));
        assert!(kinds.contains(&PipelineGraphViolationKind::DuplicateConditionalSplit));
        assert!(kinds.contains(&PipelineGraphViolationKind::ConditionalSplitNotLast));
    }

    #[test]
    fn pure_graph_validation_rejects_ambiguous_conditional_split_condition_sources() {
        let value = serde_json::json!({
            "pipeline": [{
                "id": NODE_A,
                "transformations": [{
                    "type": "ConditionalSplit",
                    "params": {
                        "where_clause": "age >= 18",
                        "condition": "status = 'active'"
                    },
                    "index": 0
                }]
            }]
        });
        let kinds = validation_kinds(&value);

        assert!(kinds.contains(&PipelineGraphViolationKind::AmbiguousConditionalSplitCondition));
    }

    #[test]
    fn pure_graph_validation_rejects_join_semantic_mismatches() {
        let value = serde_json::json!({
            "pipeline": [
                {"id": NODE_A, "transformations": [
                    {"type": "Join", "index": 0}
                ]},
                {"id": NODE_B, "join_source": NODE_A, "transformations": [
                    {"type": "Trim", "column": "name", "index": 0}
                ]},
                {"id": NODE_C, "join_source": NODE_A, "transformations": [
                    {"type": "Join", "index": 0},
                    {"type": "UpperCase", "column": "name", "index": 1}
                ]}
            ]
        });
        let kinds = validation_kinds(&value);

        assert!(kinds.contains(&PipelineGraphViolationKind::MissingJoinSource));
        assert!(kinds.contains(&PipelineGraphViolationKind::UnexpectedJoinSource));
        assert!(kinds.contains(&PipelineGraphViolationKind::MixedJoinTransformation));
        assert!(kinds.contains(&PipelineGraphViolationKind::InvalidJoinParameters));
    }
