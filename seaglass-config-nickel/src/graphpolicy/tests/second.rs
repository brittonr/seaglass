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
    fn pure_graph_validation_resolves_tagged_reserved_and_unmatched_ids() {
        let value = serde_json::json!({
            "pipeline": [
                {"id": "original", "transformations": [
                    {"type": "ConditionalSplit", "params": {"where_clause": "age >= 18"}, "index": 0}
                ]},
                {"id": "node-a:unmatched", "input_source": {"Node": "original"}},
                {"id": "child", "input_source": {"NodeUnmatched": "original"},
                 "join_source": {"Node": "node-a:unmatched"},
                 "transformations": [{"type": "Join", "index": 0, "params": {"join_type": "cross"}}]}
            ]
        });
        assert!(validation_kinds(&value).is_empty());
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
    fn pure_graph_validation_rejects_where_clause_on_transformations_that_ignore_it() {
        let value = serde_json::json!({
            "pipeline": [
                {"id": NODE_A, "transformations": [
                    {"type": "Replace", "column": "country", "where_clause": "age > 18", "params": {"from": "US", "to": "XX"}, "index": 0}
                ]},
                {"id": NODE_B, "transformations": [
                    {"type": "ConditionalSplit", "where_clause": "age > 18", "params": {"condition": "age > 18"}, "index": 0}
                ]}
            ]
        });
        let validation = validate_pipeline_graph_value(&value);
        let messages: Vec<&str> = validation
            .violations
            .iter()
            .filter(|violation| violation.kind == PipelineGraphViolationKind::IgnoredTransformationWhereClause)
            .map(|violation| violation.message.as_str())
            .collect();

        assert_eq!(messages.len(), 2, "{messages:?}");
        assert!(messages[0].contains("enabled Replace at transformations[0]"), "{messages:?}");
        assert!(messages[1].contains("enabled ConditionalSplit at transformations[0]"), "{messages:?}");
    }

    #[test]
    fn pure_graph_validation_allows_where_clause_only_where_it_is_read_or_inert() {
        let value = serde_json::json!({
            "pipeline": [
                {"id": NODE_A, "transformations": [
                    {"type": "Filter", "where_clause": "age >= 18", "index": 0},
                    {"type": "Replace", "column": "country", "where_clause": "age > 18", "enabled": false, "params": {"from": "US", "to": "XX"}, "index": 1},
                    {"type": "UpperCase", "column": "country", "where_clause": "  ", "index": 2},
                    {"type": "LowerCase", "column": "country", "index": 3}
                ]}
            ]
        });
        let kinds = validation_kinds(&value);

        assert!(
            !kinds.contains(&PipelineGraphViolationKind::IgnoredTransformationWhereClause),
            "{kinds:?}"
        );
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
    fn conditional_split_must_be_last_by_index_then_authored_position() {
        for (split_index, other_index, split_first, should_reject) in [
            (10, 0, true, false),
            (0, 10, true, true),
            (0, 0, true, true),
            (0, 0, false, false),
        ] {
            let split = serde_json::json!({
                "type": "ConditionalSplit",
                "params": {"where_clause": "quantity > 0"},
                "index": split_index,
            });
            let other = serde_json::json!({
                "type": "UpperCase", "column": "name", "index": other_index,
            });
            let transformations = if split_first {
                vec![split, other]
            } else {
                vec![other, split]
            };
            let value = serde_json::json!({
                "pipeline": [{"id": NODE_A, "transformations": transformations}],
            });
            let kinds = validation_kinds(&value);
            assert_eq!(
                kinds.contains(&PipelineGraphViolationKind::ConditionalSplitNotLast),
                should_reject,
                "split index {split_index}, other index {other_index}, split first {split_first}"
            );
        }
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
