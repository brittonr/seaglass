    use super::*;
    const NODE_A: &str = "node-a";
    const NODE_B: &str = "node-b";
    const NODE_C: &str = "node-c";
    const NODE_D: &str = "node-d";
    const SINK_A: &str = "sink-a";
    const MISSING_NODE: &str = "missing";
    const DECLARED_PLUGIN_TRANSFORM: &str = "plugin:test.PluginOwned";
    const DECLARED_CUSTOM_TRANSFORM: &str = "custom:test.CustomOwned";
    const REGISTRY_TRANSFORM: &str = "PluginOwned";
    const TYPO_TRANSFORM: &str = "Trimm";
    const INVALID_EXTENSION_MARKER_COUNT: usize = 2;
    const INPUT_HASH: u64 = 11;
    const OUTPUT_HASH: u64 = 19;
    const UNSAFE_NODE_ID_FIXTURE_COUNT: usize = 4;

    fn valid_pipeline() -> serde_json::Value {
        serde_json::json!({
            "pipeline": [
                {
                    "id": NODE_A,
                    "input_source": "original",
                    "transformations": [
                        {"type": "Trim", "column": "name", "index": 0},
                        {"type": "LowerCase", "column": "name", "index": 2},
                        {"type": DECLARED_PLUGIN_TRANSFORM, "output_mode": {"customcolumn": "custom_name"}}
                    ],
                    "validations": [
                        {"name": "required", "error_message": "required", "index": 0, "color": "#FF5733", "tags": ["required", "profile"]}
                    ]
                },
                {"id": NODE_B, "input_source": NODE_A, "transformations": [
                    {"type": "ConditionalSplit", "column": "age", "params": {"where_clause": "age >= 18"}, "index": 0}
                ]},
                {"id": NODE_C, "input_source": "node-b:unmatched"}
            ]
        })
    }

    fn validation_kinds(value: &serde_json::Value) -> Vec<PipelineGraphViolationKind> {
        validate_pipeline_graph_value(value)
            .violations
            .into_iter()
            .map(|violation| violation.kind)
            .collect()
    }

    #[test]
    fn pure_graph_validation_accepts_valid_sparse_ordering() {
        let validation = validate_pipeline_graph_value(&valid_pipeline());

        assert!(validation.violations.is_empty());
    }

    #[test]
    fn pure_graph_validation_accepts_declared_extension_transform_names() {
        let value = serde_json::json!({
            "pipeline": [{
                "id": NODE_A,
                "transformations": [
                    {"type": DECLARED_PLUGIN_TRANSFORM},
                    {"type": DECLARED_CUSTOM_TRANSFORM}
                ]
            }]
        });
        let validation = validate_pipeline_graph_value(&value);

        assert!(validation.violations.is_empty());
    }

    #[test]
    fn pure_graph_validation_accepts_registry_known_transform_names_from_policy() {
        let value = serde_json::json!({
            "pipeline": [{
                "id": NODE_A,
                "transformations": [
                    {"type": REGISTRY_TRANSFORM}
                ]
            }]
        });
        let facts = pipeline_graph_facts_from_value(&value);
        let policy =
            TransformNamePolicy::strict_builtin().with_additional_known_names([REGISTRY_TRANSFORM]);
        let validation = validate_pipeline_graph_facts_with_policy(&facts, &policy);

        assert!(validation.violations.is_empty());
    }

    #[test]
    fn pure_graph_validation_rejects_typo_like_unknown_transform_names() {
        let value = serde_json::json!({
            "pipeline": [{
                "id": NODE_A,
                "transformations": [
                    {"type": TYPO_TRANSFORM}
                ]
            }]
        });
        let validation = validate_pipeline_graph_value(&value);

        assert!(validation.violations.iter().any(|violation| {
            violation.kind == PipelineGraphViolationKind::UnsupportedTransformName
                && violation.message.contains(TYPO_TRANSFORM)
                && violation
                    .message
                    .contains("not a known built-in or registry transform")
        }));
    }

    fn unknown_transform_message(typed: &str) -> String {
        let value = serde_json::json!({
            "pipeline": [{"id": NODE_A, "transformations": [{"type": typed}]}]
        });
        validate_pipeline_graph_value(&value)
            .violations
            .into_iter()
            .find(|violation| violation.kind == PipelineGraphViolationKind::UnsupportedTransformName)
            .map(|violation| violation.message)
            .unwrap_or_default()
    }

    #[test]
    fn unknown_transform_names_suggest_the_closest_known_name() {
        for (typed, meant) in [
            ("Uppercase", "UpperCase"),
            ("lowercase", "LowerCase"),
            (TYPO_TRANSFORM, "Trim"),
            ("ToStrng", "ToString"),
        ] {
            let message = unknown_transform_message(typed);
            assert!(
                message.contains(&format!("(did you mean '{meant}'?)")),
                "{typed}: {message}"
            );
        }
    }

    #[test]
    fn unknown_transform_names_far_from_every_known_name_suggest_nothing() {
        for typed in ["Frobnicate", "Foo", "Xyzzy123"] {
            let message = unknown_transform_message(typed);
            assert!(
                message.contains("is not a known built-in or registry transform"),
                "{typed}: {message}"
            );
            assert!(!message.contains("did you mean"), "{typed}: {message}");
        }
    }

    #[test]
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "aggregate test oracle checks the complete validation result"))]
    fn pure_graph_validation_rejects_invalid_declared_extension_markers() {
        let value = serde_json::json!({
            "pipeline": [{
                "id": NODE_A,
                "transformations": [
                    {"type": "plugin:MissingProvider"},
                    {"type": "custom:"}
                ]
            }]
        });
        let validation = validate_pipeline_graph_value(&value);
        let extension_marker_violations = validation
            .violations
            .iter()
            .filter(|violation| {
                violation.kind == PipelineGraphViolationKind::UnsupportedTransformName
                    && violation.message.contains(DECLARED_EXTENSION_MARKERS)
            })
            .count();

        assert_eq!(extension_marker_violations, INVALID_EXTENSION_MARKER_COUNT);
    }

    #[test]
    fn pure_graph_validation_accepts_declared_sink_node_reference() {
        let value = serde_json::json!({
            "pipeline": [
                {"id": NODE_A}
            ],
            "sinks": [
                {"id": SINK_A, "node_id": NODE_A}
            ]
        });
        let facts = pipeline_graph_facts_from_value(&value);
        let validation = validate_pipeline_graph_value(&value);

        assert_eq!(facts.sinks.len(), 1);
        assert_eq!(facts.sinks[0].node_id.as_deref(), Some(NODE_A));
        assert!(validation.violations.is_empty());
    }

    #[test]
    fn pure_graph_validation_rejects_sink_node_reference_outside_graph() {
        let value = serde_json::json!({
            "pipeline": [
                {"id": NODE_A}
            ],
            "sinks": [
                {"id": SINK_A, "node_id": MISSING_NODE}
            ]
        });
        let validation = validate_pipeline_graph_value(&value);

        assert!(validation.violations.iter().any(|violation| violation.kind
            == PipelineGraphViolationKind::UnknownSinkNode
            && violation.message.contains(MISSING_NODE)));
    }

    #[test]
    fn pure_graph_validation_extracts_declared_sink_role_metadata() {
        let value = serde_json::json!({
            "pipeline": [
                {"id": NODE_A}
            ],
            "sinks": [{
                "id": SINK_A,
                "node_id": NODE_A,
                "role_metadata": {
                    "role": "sink",
                    "provider": "plugin:local-file",
                    "authority": "declared",
                    "accepted_schema": {"columns": [{"name": "name"}]},
                    "compatibility_node_id": NODE_A,
                    "output_policy": "consumes_rows"
                }
            }]
        });
        let facts = pipeline_graph_facts_from_value(&value);
        let validation = validate_pipeline_graph_value(&value);
        let metadata = facts.sinks[0]
            .role_metadata
            .as_ref()
            .expect("role metadata should be extracted");

        assert_eq!(metadata.role.as_deref(), Some("sink"));
        assert_eq!(metadata.provider.as_deref(), Some("plugin:local-file"));
        assert_eq!(metadata.authority.as_deref(), Some("declared"));
        assert_eq!(metadata.accepted_schema_columns, vec!["name".to_string()]);
        assert!(validation.violations.is_empty());
    }

    #[test]
    fn pure_graph_validation_rejects_invalid_sink_role_metadata() {
        let value = serde_json::json!({
            "pipeline": [
                {"id": NODE_A}
            ],
            "sinks": [{
                "id": SINK_A,
                "node_id": NODE_A,
                "role_metadata": {
                    "role": "transform",
                    "provider": "plugin:local-file",
                    "authority": "declared",
                    "compatibility_node_id": NODE_B,
                    "output_policy": "emits_rows"
                }
            }]
        });
        let validation = validate_pipeline_graph_value(&value);
        let role_violations = validation
            .violations
            .iter()
            .filter(|violation| {
                violation.kind == PipelineGraphViolationKind::InvalidSinkRoleMetadata
            })
            .count();

        assert_eq!(role_violations, 4);
        assert!(validation
            .violations
            .iter()
            .any(|violation| violation.message.contains("accepted_schema columns")));
    }
