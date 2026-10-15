    #[test]
    fn pure_graph_validation_rejects_join_parameter_mismatches() {
        let value = serde_json::json!({
            "pipeline": [
                {"id": NODE_A},
                {"id": NODE_B, "join_source": NODE_A, "transformations": [
                    {"type": "Join", "params": {
                        "join_type": "sideways",
                        "left_on": "[\"id\"]",
                        "right_on": "[\"id\", \"tenant\"]"
                    }}
                ]}
            ]
        });
        let kinds = validation_kinds(&value);

        assert!(kinds.contains(&PipelineGraphViolationKind::InvalidJoinParameters));
    }

    #[test]
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "aggregate test oracle checks the complete validation result"))]
    fn pure_graph_validation_rejects_empty_join_suffix() {
        let value = serde_json::json!({
            "pipeline": [
                {"id": NODE_A},
                {"id": NODE_B, "join_source": NODE_A, "transformations": [
                    {"type": "Join", "params": {
                        "join_type": "inner",
                        "left_on": "[\"id\"]",
                        "right_on": "[\"id\"]",
                        "suffix": ""
                    }}
                ]}
            ]
        });
        let validation = validate_pipeline_graph_value(&value);
        let empty_suffix_violation = validation.violations.iter().find(|violation| {
            violation.kind == PipelineGraphViolationKind::InvalidJoinParameters
                && violation
                    .message
                    .contains("params.suffix must be non-empty")
        });

        assert!(empty_suffix_violation.is_some());
    }

    #[test]
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "aggregate test oracle checks the complete validation result"))]
    fn pure_graph_validation_rejects_too_many_join_keys() {
        let too_many_keys: Vec<String> = (0..=MAX_JOIN_KEYS)
            .map(|index| format!("key_{index}"))
            .collect();
        let encoded_keys = serde_json::to_string(&too_many_keys)
            .expect("join key fixture should serialize to JSON");
        let value = serde_json::json!({
            "pipeline": [
                {"id": NODE_A},
                {"id": NODE_B, "join_source": NODE_A, "transformations": [
                    {"type": "Join", "params": {
                        "left_on": encoded_keys,
                        "right_on": "[\"id\"]"
                    }}
                ]}
            ]
        });
        let kinds = validation_kinds(&value);

        assert!(kinds.contains(&PipelineGraphViolationKind::InvalidJoinParameters));
    }

    #[test]
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "aggregate test oracle checks the complete validation result"))]
    fn pure_graph_validation_rejects_duplicate_join_keys() {
        let value = serde_json::json!({
            "pipeline": [
                {"id": NODE_A},
                {"id": NODE_B, "join_source": NODE_A, "transformations": [
                    {"type": "Join", "params": {
                        "join_type": "inner",
                        "left_on": "[\"id\", \"id\"]",
                        "right_on": "[\"id\", \"tenant\"]"
                    }}
                ]}
            ]
        });
        let validation = validate_pipeline_graph_value(&value);
        let duplicate_key_violation = validation.violations.iter().find(|violation| {
            violation.kind == PipelineGraphViolationKind::InvalidJoinParameters
                && violation.message.contains("must not repeat column 'id'")
        });

        assert!(duplicate_key_violation.is_some());
    }

    #[test]
    fn pure_graph_validation_accepts_cross_join_without_key_lists() {
        let value = serde_json::json!({
            "pipeline": [
                {"id": NODE_A},
                {"id": NODE_B, "join_source": NODE_A, "transformations": [
                    {"type": "Join", "params": {"join_type": "cross"}}
                ]}
            ]
        });
        let validation = validate_pipeline_graph_value(&value);

        assert!(validation.violations.is_empty());
    }

    #[test]
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "aggregate test oracle checks the complete validation result"))]
    fn pure_graph_validation_rejects_cross_join_key_lists() {
        let value = serde_json::json!({
            "pipeline": [
                {"id": NODE_A},
                {"id": NODE_B, "join_source": NODE_A, "transformations": [
                    {"type": "Join", "params": {
                        "join_type": "cross",
                        "left_on": "[\"id\"]",
                        "right_on": "[\"id\"]"
                    }}
                ]}
            ]
        });
        let validation = validate_pipeline_graph_value(&value);
        let cross_join_key_violation = validation.violations.iter().find(|violation| {
            violation.kind == PipelineGraphViolationKind::InvalidJoinParameters
                && violation.message.contains("must omit left_on/right_on")
        });

        assert!(cross_join_key_violation.is_some());
    }

    #[test]
    fn pure_graph_validation_rejects_noncanonical_join_type_case() {
        let value = serde_json::json!({
            "pipeline": [
                {"id": NODE_A},
                {"id": NODE_B, "join_source": NODE_A, "transformations": [
                    {"type": "Join", "params": {"join_type": "CROSS"}}
                ]}
            ]
        });
        let validation = validate_pipeline_graph_value(&value);
        let join_type_violation = validation.violations.iter().find(|violation| {
            violation.kind == PipelineGraphViolationKind::InvalidJoinParameters
                && violation.message.contains("params.join_type")
        });

        assert!(join_type_violation.is_some());
    }

    #[test]
    fn pure_graph_validation_accepts_disabled_join_with_other_enabled_transform() {
        let value = serde_json::json!({
            "pipeline": [{
                "id": NODE_A,
                "transformations": [
                    {"type": "Join", "enabled": false, "index": 0},
                    {"type": "UpperCase", "column": "name", "index": 1}
                ]
            }]
        });
        let validation = validate_pipeline_graph_value(&value);

        assert!(validation.violations.is_empty());
    }

    #[test]
    fn pure_graph_validation_rejects_indices_that_disagree_with_array_order() {
        let value = serde_json::json!({
            "pipeline": [{
                "id": NODE_A,
                "transformations": [
                    {"type": "Trim", "index": 2},
                    {"type": "Uppercase", "index": 1}
                ],
                "validations": [
                    {"name": "first", "error_message": "first", "index": 3},
                    {"name": "second", "error_message": "second", "index": 2}
                ]
            }]
        });
        let kinds = validation_kinds(&value);

        assert!(kinds.contains(&PipelineGraphViolationKind::OutOfOrderIndex));
    }

    #[test]
    fn pure_graph_validation_rejects_duplicate_fractional_and_negative_indices() {
        let value = serde_json::json!({
            "pipeline": [{
                "id": NODE_A,
                "transformations": [
                    {"type": "Trim", "column": "name", "index": -1},
                    {"type": "LowerCase", "column": "name", "index": 1.5},
                    {"type": "UpperCase", "column": "name", "index": 2},
                    {"type": "TitleCase", "column": "name", "index": 2}
                ],
                "validations": [
                    {"name": "required", "error_message": "required", "index": "late"}
                ]
            }]
        });
        let kinds = validation_kinds(&value);

        assert!(kinds.contains(&PipelineGraphViolationKind::NegativeIndex));
        assert!(kinds.contains(&PipelineGraphViolationKind::FractionalIndex));
        assert!(kinds.contains(&PipelineGraphViolationKind::DuplicateIndex));
        assert!(kinds.contains(&PipelineGraphViolationKind::WrongIndexType));
    }

    #[test]
    fn pure_graph_validation_rejects_semantic_pipeline_mistakes() {
        let value = serde_json::json!({
            "pipeline": [{
                "id": NODE_A,
                "transformations": [
                    {"type": "Bad Transform", "output_mode": {"customcolumn": ""}},
                    {"type": "Trim", "output_mode": {"other": "missing"}}
                ],
                "validations": [{
                    "name": "bad",
                    "error_message": "bad",
                    "color": "red",
                    "tags": ["quality", "quality"]
                }]
            }]
        });
        let kinds = validation_kinds(&value);

        assert!(kinds.contains(&PipelineGraphViolationKind::UnsupportedTransformName));
        assert!(kinds.contains(&PipelineGraphViolationKind::InvalidCustomOutputColumn));
        assert!(kinds.contains(&PipelineGraphViolationKind::InvalidValidationColor));
        assert!(kinds.contains(&PipelineGraphViolationKind::DuplicateValidationTag));
    }
