#![cfg(not(target_arch = "wasm32"))]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

mod support;

use seaglass_registry_model::{ProviderEndpointDispatcher, ProviderEndpointHost};

struct ScriptBudget {
    timeout_ms: u64,
    max_response_bytes: u64,
    max_rows: u64,
}

struct MockSinkHashes<'a> {
    input_hash: &'a str,
    output_hash: &'a str,
    params_hash: &'a str,
}

fn sink_config(
    script: &support::TempScript,
    budget: ScriptBudget,
) -> seaglass_registry_model::ProcessPortHostConfig {
    seaglass_registry_model::ProcessPortHostConfig {
        schema_version: seaglass_registry_model::PROCESS_PORT_HOST_CONFIG_SCHEMA_VERSION
            .to_string(),
        executable: script.path.to_string_lossy().to_string(),
        args: Vec::new(),
        timeout_ms: budget.timeout_ms,
        max_response_bytes: budget.max_response_bytes,
        max_rows: budget.max_rows,
        max_payload_bytes: 1024 * 1024,
        allowed_capabilities: vec![
            seaglass_registry_model::ProviderCapability::SinkWrite,
            seaglass_registry_model::ProviderCapability::ProcessSpawn,
        ],
        handoff_dir: None,
        inline_payload_threshold_bytes: None,
        session_mode: None,
        sandbox: None,
        preferred_format: None,
        handoff_transport: None,
        executable_blake3: None,
    }
}

fn mock_port_script(hashes: MockSinkHashes<'_>) -> String {
    format!(
        r#"IFS= read -r req
case "$req" in
  *'"op":"manifest"'*)
    printf '%s' '{{"kind":"manifest","protocol_version":"{proto}","manifest":{{"abi_version":"seaglass.plugin-abi.v1","provider":{{"name":"mock-validator","version":"0.1.0","display_name":"Mock Validator","description":"Dry-run process port test double","adapter":"process","capabilities":["sink_write","process_spawn"]}},"operations":[],"source_endpoints":[],"sink_endpoints":[{{"name":"dry_run","mode":"sink","display_name":"Dry Run","description":"Validate records offline","parameter_schema":{{"fields":[{{"name":"as_of","value_type":{{"type":"string"}},"required":true,"description":"Explicit as-of date","default_value":null}}],"allow_extra":false}},"table_schema":{{"type":"any"}},"capabilities":["sink_write","process_spawn"],"sink_declaration":{{"mode":"dry_run_only","supports_dry_run":true,"requires_idempotency_key":false,"supports_retry":false,"supports_transactional_commit":false,"supports_rollback":false,"idempotency_key_scope":null}}}}]}}}}'
    ;;
  *'"op":"plan_sink"'*)
    printf '%s' '{{"kind":"plan_sink","protocol_version":"{proto}","facts":{{"target":{{"kind":"external_process","identity":"redacted:MockValidator:dry_run","authority_ref":"redacted:Mock:ignored"}},"format":"parquet","write_mode":"dry_run","allow_overwrite":false,"require_idempotency":false,"idempotency_key":null,"supports_retry":false,"timeout_millis":5000,"transaction_ref":null,"bounds":{{"max_rows":500,"max_bytes":65536}},"accepted_schema_columns":[],"redaction_fields":["as_of"]}}}}'
    ;;
  *'"op":"invoke_sink"'*)
    printf '%s' '{{"kind":"invoke_sink","protocol_version":"{proto}","receipt":{{"provider":"mock-validator","provider_version":"0.1.0","abi_version":"seaglass.plugin-abi.v1","operation":"dry_run","mode":"sink_write","product_kind":"sink_provider","artifact_fingerprint":null,"manifest_fingerprint":null,"policy_fingerprint":null,"runtime_budget_identity":null,"adapter_fingerprint":null,"params_hash":"{params_hash}","input_schema_hash":null,"input_data_hash":"{input_hash}","plan_hash":null,"runner_hash":null,"output_schema_hash":null,"output_data_hash":"{output_hash}","capabilities_used":["sink_write","process_spawn"],"cache_decision":"not_eligible","cache_denial_reason":"authority_bearing_capability_requires_explicit_policy","endpoint_ref":"redacted:MockValidator:verdict","credential_ref_hash":null,"idempotency_key":null,"transaction_ref":null,"status":"succeeded","diagnostics":[{{"severity":"info","code":"dry_run_summary","message":"evaluated=2 passed=1 failed=1 unknown=0","path":null}}]}}}}'
    ;;
  *)
    printf '%s' '{{"kind":"error","protocol_version":"{proto}","code":"unsupported_operation","message":"unexpected request"}}'
    ;;
esac"#,
        proto = seaglass_registry_model::PROCESS_PORT_PROTOCOL_VERSION,
        params_hash = hashes.params_hash,
        input_hash = hashes.input_hash,
        output_hash = hashes.output_hash,
    )
}

fn assert_dry_run_sink_invocation(
    host: &seaglass_plugin_host::process_port::ProcessPortHost,
    payload_bytes: &[u8],
    hashes: MockSinkHashes<'_>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut params = std::collections::BTreeMap::new();
    params.insert(
        "as_of".to_string(),
        seaglass_registry_model::AbiValue::String("2026-08-15".to_string()),
    );
    let response = host.sink(seaglass_registry_model::SinkRequest {
        provider: "mock-validator".to_string(),
        endpoint: "dry_run".to_string(),
        params,
        input: seaglass_registry_model::DataPlanePayload {
            format: seaglass_registry_model::DataPlaneFormat::Parquet,
            bytes: Some(payload_bytes.to_vec()),
            artifact_ref: None,
            row_count: Some(2),
            byte_count: u64::try_from(payload_bytes.len())?,
            schema_hash: seaglass_registry_model::process_port_blake3_hex(b"schema"),
            data_hash: hashes.input_hash.to_string(),
        },
        limits: support::default_limits(),
        allowed_capabilities: vec![
            seaglass_registry_model::ProviderCapability::SinkWrite,
            seaglass_registry_model::ProviderCapability::ProcessSpawn,
        ],
    })?;
    assert_eq!(
        response.receipt.input_data_hash.as_deref(),
        Some(hashes.input_hash)
    );
    assert_eq!(
        response.receipt.output_data_hash.as_deref(),
        Some(hashes.output_hash)
    );
    assert_eq!(response.receipt.diagnostics.len(), 1);
    Ok(())
}

#[test]
fn process_port_host_enforces_plan_bounds_and_executes_dry_run_sink(
) -> Result<(), Box<dyn std::error::Error>> {
    let payload_bytes = b"PAR1-mock-parquet".to_vec();
    let input_hash = seaglass_registry_model::process_port_blake3_hex(&payload_bytes);
    let output_hash = seaglass_registry_model::process_port_blake3_hex(b"verdict-set-v1");
    let params_hash = seaglass_registry_model::process_port_blake3_hex(
        br#"{"as_of":{"type":"string","value":"2026-08-15"}}"#,
    );

    let script = support::TempScript::new(&mock_port_script(MockSinkHashes {
        input_hash: &input_hash,
        output_hash: &output_hash,
        params_hash: &params_hash,
    }))?;
    let budget = ScriptBudget {
        timeout_ms: 5_000,
        max_response_bytes: 65_536,
        max_rows: 1_000,
    };
    let host = seaglass_plugin_host::process_port::ProcessPortHost::from_config(sink_config(
        &script, budget,
    ))?;
    assert_eq!(host.manifest().provider.name, "mock-validator");

    let mut spec_params = std::collections::BTreeMap::new();
    spec_params.insert("as_of".to_string(), "2026-08-15".to_string());
    let endpoint = seaglass_registry_model::ProviderEndpointSpec::new(
        seaglass_registry_model::ProviderEndpointRequest {
            provider: "mock-validator".to_string(),
            endpoint: "dry_run".to_string(),
            params: spec_params,
        },
    )?;

    let facts = host.sink_facts(&endpoint, 250, 32_768)?;
    assert_eq!(
        facts.target.kind,
        seaglass_registry_model::SharedSinkTargetKind::ExternalProcess
    );
    assert_eq!(
        facts.format,
        seaglass_registry_model::SharedSinkFormat::Parquet
    );
    assert_eq!(
        facts.write_mode,
        seaglass_registry_model::SharedSinkWriteMode::DryRun
    );
    assert_eq!(facts.bounds.max_rows, Some(250));
    assert_eq!(facts.bounds.max_bytes, Some(32_768));
    assert_eq!(
        facts.target.authority_ref.as_deref(),
        Some(host.authority_handle())
    );

    assert_dry_run_sink_invocation(
        &host,
        &payload_bytes,
        MockSinkHashes {
            input_hash: &input_hash,
            output_hash: &output_hash,
            params_hash: &params_hash,
        },
    )
}

#[test]
fn process_port_host_rejects_oversized_response_and_timeout(
) -> Result<(), Box<dyn std::error::Error>> {
    let oversized_script = support::TempScript::new("printf '%0200d' 0")?;
    let oversized = sink_config(
        &oversized_script,
        ScriptBudget {
            timeout_ms: 2_000,
            max_response_bytes: 64,
            max_rows: 1_000,
        },
    );
    let err = match seaglass_plugin_host::process_port::ProcessPortHost::from_config(oversized) {
        Ok(_) => return Err("oversized stdout must fail".into()),
        Err(err) => err,
    };
    assert!(err.to_string().contains("max_response_bytes"));

    let timeout_script = support::TempScript::new("while :; do :; done")?;
    let timed_out = sink_config(
        &timeout_script,
        ScriptBudget {
            timeout_ms: 80,
            max_response_bytes: 4096,
            max_rows: 1_000,
        },
    );
    let err = match seaglass_plugin_host::process_port::ProcessPortHost::from_config(timed_out) {
        Ok(_) => return Err("infinite loop must time out".into()),
        Err(err) => err,
    };
    assert!(err.to_string().contains("timed out"));
    Ok(())
}
