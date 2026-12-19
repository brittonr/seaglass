#[test]
fn dyn_field_budget_ratchets_reviewed_dynamic_fields() -> Result<(), String> {
    seaglass_config_nickel::derivation::validate_dyn_field_budget()?;
    let receipt_budget = seaglass_config_nickel::derivation::dyn_field_budgets()
        .iter()
        .find(|budget| budget.family_id == RECEIPT_FAMILY_ID)
        .ok_or_else(|| "missing receipt Dyn budget".to_string())?;
    assert_eq!(
        receipt_budget.max_dynamic_fields,
        RECEIPT_DYN_BUDGET_AFTER_STREAMING_REPLACEMENT
    );
    assert!(receipt_budget
        .selected_replacements
        .contains(&"ExecutionFacts.streaming_chunk_estimate"));
    Ok(())
}

#[test]
fn receipt_fixture_validates_exact_schema_version(
) -> Result<(), seaglass_config_nickel::NickelError> {
    let source = fixture_source(EXECUTION_RECEIPT_JSON)?;
    let value: serde_json::Value =
        seaglass_config_nickel::evaluate_with_contract(seaglass_config_nickel::ContractSource {
            source: &source,
            contract: RECEIPT_CONTRACT,
            type_name: "ExecutionReceipt",
        })?;

    assert_eq!(value["schema_version"], 3);
    // The fixture is a receipt from a real `--audit-receipt` run, so this also proves the
    // contract accepts what the executor writes: the content-addressed digests, the
    // streaming progress facts, the file artifacts, and the `null` option fields.
    assert_eq!(
        value["pipeline_behavior_digest"]["canonicalization"],
        "seaglass.pipeline-behavior.v1"
    );
    assert_eq!(
        value["facts"]["streaming_progress"]["source_byte_count"],
        serde_json::Value::Null
    );
    Ok(())
}

#[test]
fn failure_receipt_fixture_validates_the_failure_contract(
) -> Result<(), seaglass_config_nickel::NickelError> {
    // A failure receipt has its own shape: `error` and `failed_phase` instead of
    // `output_digest`, `plan`, and `run_id`. The fixture is a real failed run's receipt.
    let source = fixture_source(EXECUTION_FAILURE_RECEIPT_JSON)?;
    let value: serde_json::Value =
        seaglass_config_nickel::evaluate_with_contract(seaglass_config_nickel::ContractSource {
            source: &source,
            contract: RECEIPT_CONTRACT,
            type_name: "ExecutionFailureReceipt",
        })?;

    assert_eq!(value["schema_version"], 3);
    assert_eq!(value["failed_phase"], "execution");
    Ok(())
}

#[test]
fn nullable_receipt_fields_accept_null_and_still_check_the_inner_type(
) -> Result<(), seaglass_config_nickel::NickelError> {
    // `Option` fields without `skip_serializing_if` serialize as `null`; `| optional` only
    // allows an absent field, so the contract blamed every real receipt.
    let progress = "{
  approximate = false,
  chunk_row_count = null,
  estimate_method = \"not_supplied\",
  row_count = null,
  source_byte_count = null,
  unknown_reason = null,
}";
    let evaluated = seaglass_config_nickel::evaluate_with_contract::<serde_json::Value>(
        seaglass_config_nickel::ContractSource {
            source: progress,
            contract: RECEIPT_CONTRACT,
            type_name: "StreamingProgressFacts",
        },
    )?;
    assert_eq!(evaluated["approximate"], false);

    let wrong_type = progress.replace("source_byte_count = null", "source_byte_count = \"1\"");
    let error = must_error(
        seaglass_config_nickel::evaluate_with_contract::<serde_json::Value>(
            seaglass_config_nickel::ContractSource {
                source: &wrong_type,
                contract: RECEIPT_CONTRACT,
                type_name: "StreamingProgressFacts",
            },
        ),
        "a non-null value must still satisfy the inner contract",
    )
    .to_string();
    assert!(error.contains("non-negative integer"), "{error}");
    Ok(())
}

#[test]
fn receipt_fixture_requires_the_behavior_and_options_digests() -> Result<(), String> {
    // The receipt DTO has emitted `pipeline_behavior_digest` and
    // `execution_options_digest` since schema version 3, but the derived contract listed
    // neither, so a receipt without them passed validation.
    let fixture: serde_json::Value =
        serde_json::from_str(EXECUTION_RECEIPT_JSON).map_err(|error| error.to_string())?;
    assert!(fixture.is_object(), "receipt fixture must be a JSON object");
    for field in ["pipeline_behavior_digest", "execution_options_digest"] {
        let mut value = fixture.clone();
        value
            .as_object_mut()
            .ok_or_else(|| "receipt fixture must be an object".to_string())?
            .remove(field);
        let source = fixture_source(&value.to_string()).map_err(|error| error.to_string())?;
        let error = must_error(
            seaglass_config_nickel::evaluate_with_contract::<serde_json::Value>(
                seaglass_config_nickel::ContractSource {
                    source: &source,
                    contract: RECEIPT_CONTRACT,
                    type_name: "ExecutionReceipt",
                },
            ),
            "receipt without a required digest must fail",
        )
        .to_string();
        assert!(error.contains(field), "{field}: {error}");
    }
    Ok(())
}

#[test]
fn domain_artifact_plan_rejects_unknown_domains_mismatches_and_invalid_commands() {
    let unknown_domain_error = must_error(
        seaglass_config_nickel::derivation::generated_contract_artifacts_for_domain("unknown"),
        "unknown domain must fail",
    )
    .to_string();
    assert!(unknown_domain_error.contains("unknown"));
    assert!(unknown_domain_error.contains("artifact plan"));

    let plan = *must_value(
        seaglass_config_nickel::derivation::domain_artifact_plan(RECEIPT_DOMAIN_ID),
        "receipt plan must exist",
    );
    let mut mismatched_artifact = plan;
    mismatched_artifact.generated_contract_path =
        "seaglass-config-nickel/src/contracts/generated/wrong.ncl";
    let artifact_error = must_error(
        seaglass_config_nickel::derivation::validate_domain_artifact_plan(&mismatched_artifact),
        "mismatched receipt artifact must fail",
    )
    .to_string();
    assert!(artifact_error.contains(RECEIPT_DOMAIN_ID));
    assert!(artifact_error.contains("generated artifact path"));

    let mut invalid_command = plan;
    invalid_command.validation_command = "cargo test -p seaglass-config-nickel";
    let command_error = must_error(
        seaglass_config_nickel::derivation::validate_domain_artifact_plan(&invalid_command),
        "receipt plan without domain command must fail",
    )
    .to_string();
    assert!(command_error.contains(RECEIPT_DOMAIN_ID));
    assert!(command_error.contains("validation command"));
}

#[test]
fn malformed_fixture_parse_names_rust_derived_context() {
    let error = must_error(fixture_source("{"), "malformed fixture JSON must fail");

    match error {
        seaglass_config_nickel::NickelError::Serialization { context, .. } => {
            assert_eq!(context.as_deref(), Some("rust-derived contract fixture"));
        }
        other => {
            assert!(false, "expected serialization error, got {other:?}");
            std::process::abort();
        }
    }
}

#[test]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::function_length,
        reason = "table-driven negative matrix keeps fixture setup and aggregate oracle together"
    )
)]
fn negative_fixtures_reject_missing_fields_wrong_tags_extra_fields_and_stale_versions() {
    assert!(
        seaglass_config_nickel::evaluate_with_contract::<serde_json::Value>(
            seaglass_config_nickel::ContractSource {
                source: r#"{ graph = { edge_count = 0, node_count = 0, nodes = [] } }"#,
                contract: AGENT_SESSION_CONTRACT,
                type_name: "AgentObservation",
            }
        )
        .is_err(),
        "missing required observation fields must fail"
    );

    assert!(
        seaglass_config_nickel::evaluate_with_contract::<serde_json::Value>(
            seaglass_config_nickel::ContractSource {
                source: r#"{ kind = "NotARealKind", message = "bad", retryable = false }"#,
                contract: MCP_CONTRACT,
                type_name: "McpAgentError",
            }
        )
        .is_err(),
        "wrong enum tags must fail"
    );

    assert!(
        seaglass_config_nickel::evaluate_with_contract::<serde_json::Value>(
            seaglass_config_nickel::ContractSource {
                source: r#"{ name = "ui.observe", extra = true }"#,
                contract: MCP_CONTRACT,
                type_name: "McpToolCall",
            }
        )
        .is_err(),
        "closed Rust DTO contracts must reject extra fields"
    );

    assert!(
        seaglass_config_nickel::evaluate_with_contract::<serde_json::Value>(seaglass_config_nickel::ContractSource {
            source: r#"
            {
              schema_version = 3,
              run_id = "run-1",
              execution_timestamp = "2026-05-06T00:00:00Z",
              pipeline_digest = { algorithm = "blake3-256", hex = "0000000000000000000000000000000000000000000000000000000000000000" },
              output_digest = { algorithm = "blake3-256", hex = "1111111111111111111111111111111111111111111111111111111111111111" },
              options = {},
              facts = {
                first_input_file_size_source = "explicit",
                streaming_chunk_estimate = { kind = "unknown", reason = 42 },
              },
              plan = {},
              nodes = [],
              cache_hits = 0,
              cache_misses = 0,
              diagnostics = [],
            }
            "#,
            contract: RECEIPT_CONTRACT,
            type_name: "ExecutionReceipt",
        })
        .is_err(),
        "typed streaming chunk estimate must reject malformed reason fields"
    );

    assert!(
        seaglass_config_nickel::evaluate_with_contract::<serde_json::Value>(seaglass_config_nickel::ContractSource {
            source: r#"
            {
              schema_version = 1,
              run_id = "run-1",
              execution_timestamp = "2026-05-06T00:00:00Z",
              pipeline_digest = { algorithm = "blake3-256", hex = "0000000000000000000000000000000000000000000000000000000000000000" },
              output_digest = { algorithm = "blake3-256", hex = "1111111111111111111111111111111111111111111111111111111111111111" },
              options = {},
              facts = {
                first_input_file_size_source = "explicit",
                streaming_chunk_estimate = { kind = "unknown", reason = "not supplied" },
              },
              plan = {},
              nodes = [],
              cache_hits = 0,
              cache_misses = 0,
              diagnostics = [],
            }
            "#,
            contract: RECEIPT_CONTRACT,
            type_name: "ExecutionReceipt",
        })
        .is_err(),
        "versioned receipt DTOs must reject stale schema versions"
    );
}
