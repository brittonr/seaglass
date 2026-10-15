#[test]
fn generated_rust_derived_contracts_are_fresh() -> Result<(), String> {
    for (path, expected) in seaglass_config_nickel::derivation::generated_contract_artifacts() {
        let actual = match path.as_str() {
            "seaglass-config-nickel/src/contracts/generated/agent-session.ncl" => {
                AGENT_SESSION_CONTRACT
            }
            "seaglass-config-nickel/src/contracts/generated/mcp.ncl" => MCP_CONTRACT,
            "seaglass-config-nickel/src/contracts/generated/receipt.ncl" => RECEIPT_CONTRACT,
            "seaglass-config-nickel/src/contracts/generated/registry.ncl" => REGISTRY_MANIFEST,
            _ => return Err(format!("unexpected generated artifact path: {path}")),
        };
        assert_eq!(actual, expected, "stale generated artifact: {path}");
    }
    Ok(())
}

#[test]
fn registry_manifest_records_source_truth_metadata() -> Result<(), seaglass_config_nickel::NickelError> {
    let manifest: serde_json::Value = seaglass_config_nickel::evaluate_str(REGISTRY_MANIFEST)?;

    assert_eq!(
        manifest["families"]["agent-session"]["source_truth"],
        "rust-derived"
    );
    assert_eq!(
        manifest["families"]["agent-session"]["rust_source_file"],
        "seaglass-agent-session/src/lib.rs"
    );
    assert!(value_array_contains(
        &manifest["families"]["receipt"]["fixture_paths"],
        EXECUTION_RECEIPT_FIXTURE_PATH,
    ));
    assert_eq!(
        manifest["families"]["receipt"]["artifact_plan"]["owner_domain"],
        "execution receipt domain"
    );
    assert!(value_array_contains(
        &manifest["families"]["receipt"]["artifact_plan"]["failure_modes"],
        RECEIPT_STALE_FAILURE_MODE,
    ));
    assert!(seaglass_config_nickel::derivation::non_candidate_surface("secrets-and-crypto").is_some());
    assert_eq!(
        manifest["non_candidates"]["secrets-and-crypto"]["source_truth"],
        "non-candidate"
    );
    Ok(())
}

#[test]
fn agent_session_observation_fixture_validates() -> Result<(), seaglass_config_nickel::NickelError> {
    let source = fixture_source(AGENT_OBSERVATION_JSON)?;
    let value: serde_json::Value = seaglass_config_nickel::evaluate_with_contract(seaglass_config_nickel::ContractSource {
        source: &source,
        contract: AGENT_SESSION_CONTRACT,
        type_name: "AgentObservation",
    })?;

    assert_eq!(value["graph"]["nodes"][0]["id"], "node-a");
    assert_eq!(value["latest_run"]["status"], "Succeeded");
    assert_eq!(value["event_cursor"]["next_sequence"], 2);
    Ok(())
}

#[test]
fn agent_session_event_and_error_fixtures_validate() -> Result<(), seaglass_config_nickel::NickelError> {
    let event_source = fixture_source(AGENT_EVENT_JSON)?;
    let event: serde_json::Value = seaglass_config_nickel::evaluate_with_contract(seaglass_config_nickel::ContractSource {
        source: &event_source,
        contract: AGENT_SESSION_CONTRACT,
        type_name: "AgentEvent",
    })?;
    assert_eq!(event["kind"], "Observed");

    let session_event_source = fixture_source(AGENT_SESSION_EVENT_JSON)?;
    let session_event: serde_json::Value = seaglass_config_nickel::evaluate_with_contract(seaglass_config_nickel::ContractSource {
        source: &session_event_source,
        contract: AGENT_SESSION_CONTRACT,
        type_name: "AgentSessionEvent",
    })?;
    assert_eq!(session_event["sequence"], 2);

    let error_source = fixture_source(AGENT_ERROR_JSON)?;
    let error: serde_json::Value = seaglass_config_nickel::evaluate_with_contract(seaglass_config_nickel::ContractSource {
        source: &error_source,
        contract: AGENT_SESSION_CONTRACT,
        type_name: "AgentError",
    })?;
    assert_eq!(error["kind"], "PermissionDenied");
    Ok(())
}

#[test]
fn mcp_resource_tool_call_and_error_fixtures_validate() -> Result<(), seaglass_config_nickel::NickelError> {
    let resource_source = fixture_source(MCP_RESOURCE_RESPONSE_JSON)?;
    let resource: serde_json::Value = seaglass_config_nickel::evaluate_with_contract(seaglass_config_nickel::ContractSource {
        source: &resource_source,
        contract: MCP_CONTRACT,
        type_name: "McpResourceResponse",
    })?;
    assert_eq!(resource["uri"], "seaglass://session/observe");

    let call_source = fixture_source(MCP_TOOL_CALL_JSON)?;
    let call: serde_json::Value = seaglass_config_nickel::evaluate_with_contract(seaglass_config_nickel::ContractSource {
        source: &call_source,
        contract: MCP_CONTRACT,
        type_name: "McpToolCall",
    })?;
    assert_eq!(call["name"], "ui.observe");

    let error_source = fixture_source(MCP_ERROR_JSON)?;
    let error: serde_json::Value = seaglass_config_nickel::evaluate_with_contract(seaglass_config_nickel::ContractSource {
        source: &error_source,
        contract: MCP_CONTRACT,
        type_name: "McpAgentError",
    })?;
    assert_eq!(error["kind"], "PermissionDenied");
    Ok(())
}

#[test]
fn receipt_domain_artifact_plan_is_explicit_and_scoped() -> Result<(), String> {
    let plan = seaglass_config_nickel::derivation::domain_artifact_plan(RECEIPT_DOMAIN_ID).map_err(|error| error.to_string())?;
    assert_eq!(plan.owner_domain, "execution receipt domain");
    assert_eq!(plan.generated_contract_path, RECEIPT_CONTRACT_PATH);
    assert!(plan.fixture_paths.contains(&EXECUTION_RECEIPT_FIXTURE_PATH));
    assert!(plan.generation_command.contains(RECEIPT_DOMAIN_ID));
    assert!(plan.validation_command.contains(RECEIPT_DOMAIN_ID));

    let family = seaglass_config_nickel::derivation::validate_domain_artifact_plan(plan).map_err(|error| error.to_string())?;
    assert_eq!(family.id, RECEIPT_DOMAIN_ID);

    let artifacts = seaglass_config_nickel::derivation::generated_contract_artifacts_for_domain(RECEIPT_DOMAIN_ID)
        .map_err(|error| error.to_string())?;
    assert_eq!(
        artifacts.len(),
        EXPECTED_SELECTED_DOMAIN_ARTIFACT_COUNT,
        "selected receipt generation must avoid unrelated artifacts"
    );
    assert!(artifacts
        .iter()
        .any(|(path, content)| path == RECEIPT_CONTRACT_PATH && content == RECEIPT_CONTRACT));
    assert!(!artifacts
        .iter()
        .any(|(path, _content)| path == AGENT_SESSION_CONTRACT_PATH));
    Ok(())
}

#[test]
fn selected_domain_artifact_guard_records_reviewed_receipt_exceptions() -> Result<(), String> {
    let plans = seaglass_config_nickel::derivation::selected_domain_artifact_plans();
    assert_eq!(plans.len(), EXPECTED_SELECTED_DOMAIN_ARTIFACT_COUNT);
    for plan in plans {
        seaglass_config_nickel::derivation::validate_domain_artifact_plan(plan).map_err(|error| error.to_string())?;
        assert!(plan.allowed_exceptions.contains(&RECEIPT_DEFAULT_EXCEPTION));
    }
    Ok(())
}

#[test]
fn dyn_field_exception_inventory_names_reviewed_dynamic_fields() -> Result<(), String> {
    seaglass_config_nickel::derivation::validate_dyn_field_exception_inventory()?;
    let inventory = seaglass_config_nickel::derivation::dyn_field_exception_inventory();

    assert!(inventory
        .iter()
        .any(|exception| exception.family_id == MCP_FAMILY_ID
            && exception.type_name == "McpToolCall"
            && exception.field_name == "arguments"));
    assert!(inventory
        .iter()
        .any(|exception| exception.family_id == RECEIPT_FAMILY_ID
            && exception.type_name == "ExecutionReceipt"
            && exception.field_name == "plan"));
    assert!(inventory
        .iter()
        .all(|exception| !exception.rationale.is_empty()));
    assert!(inventory
        .iter()
        .all(|exception| !exception.next_tightening_gate.is_empty()));
    Ok(())
}
