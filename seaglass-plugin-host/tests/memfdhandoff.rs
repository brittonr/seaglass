#![cfg(not(target_arch = "wasm32"))]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

mod support;

#[cfg(target_os = "linux")]
use seaglass_registry_model::ProviderEndpointDispatcher;

#[cfg(target_os = "linux")]
fn mock_memfd_sink_script(payload_hash: &str) -> String {
    debug_assert_eq!(payload_hash.len(), 64);
    let proto = seaglass_registry_model::PROCESS_PORT_PROTOCOL_VERSION;
    let params_hash = seaglass_registry_model::process_port_blake3_hex(b"{}");
    debug_assert_eq!(params_hash.len(), 64);
    format!(
        r#"IFS= read -r req
case "$req" in
  *'"op":"manifest"'*)
    printf '%s\n' '{{"kind":"manifest","protocol_version":"{proto}","manifest":{{"abi_version":"seaglass.plugin-abi.v1","provider":{{"name":"memfd-sink","version":"1.0.0","display_name":"Memfd Sink","description":"Memfd test","adapter":"process","capabilities":["sink_write","process_spawn"]}},"operations":[],"source_endpoints":[],"sink_endpoints":[{{"name":"write","mode":"sink","display_name":"Write","description":"Write","parameter_schema":{{"fields":[],"allow_extra":false}},"table_schema":{{"type":"any"}},"capabilities":["sink_write","process_spawn"],"sink_declaration":{{"mode":"dry_run_only","supports_dry_run":true,"requires_idempotency_key":false,"supports_retry":false,"supports_transactional_commit":false,"supports_rollback":false,"idempotency_key_scope":null}}}}]}}}}'
    ;;
  *'"op":"invoke_sink"'*'"handoff_transport":"memfd_sealed"'*)
    rest=${{req#*'"artifact_ref":"'}}
    ref=${{rest%%'"'*}}
    got=""
    IFS= read -r got < "$ref" 2>/dev/null
    if [ "$got" = "ARROW1-memfd-e2e-payload" ]; then
      printf '%s\n' '{{"kind":"invoke_sink","protocol_version":"{proto}","receipt":{{"provider":"memfd-sink","provider_version":"1.0.0","abi_version":"seaglass.plugin-abi.v1","operation":"write","mode":"sink_write","product_kind":"sink_provider","artifact_fingerprint":null,"manifest_fingerprint":null,"policy_fingerprint":null,"runtime_budget_identity":null,"adapter_fingerprint":null,"params_hash":"{params_hash}","input_schema_hash":null,"input_data_hash":"{payload_hash}","plan_hash":null,"runner_hash":null,"output_schema_hash":null,"output_data_hash":"{payload_hash}","capabilities_used":["sink_write","process_spawn"],"cache_decision":"not_eligible","cache_denial_reason":null,"endpoint_ref":"redacted:MemfdSink:write","credential_ref_hash":null,"idempotency_key":null,"transaction_ref":null,"status":"succeeded","diagnostics":[]}}}}'
    else
      printf '%s\n' '{{"kind":"error","protocol_version":"{proto}","code":"output_validation_failed","message":"memfd content mismatch"}}'
    fi
    ;;
  *)
    printf '%s\n' '{{"kind":"error","protocol_version":"{proto}","code":"invalid_parameters","message":"missing memfd_sealed"}}'
    ;;
esac"#
    )
}

#[cfg(target_os = "linux")]
#[test]
fn linux_sealed_outbound_handoff_works_under_read_only_sandbox(
) -> Result<(), Box<dyn std::error::Error>> {
    let payload_bytes = b"ARROW1-memfd-e2e-payload".to_vec();
    let payload_hash = seaglass_registry_model::process_port_blake3_hex(&payload_bytes);
    let script = support::TempScript::new(&mock_memfd_sink_script(&payload_hash))?;
    let caps = vec![
        seaglass_registry_model::ProviderCapability::SinkWrite,
        seaglass_registry_model::ProviderCapability::ProcessSpawn,
    ];
    let cfg = seaglass_registry_model::ProcessPortHostConfig {
        schema_version: seaglass_registry_model::PROCESS_PORT_HOST_CONFIG_SCHEMA_VERSION
            .to_string(),
        executable: script.path.to_string_lossy().to_string(),
        args: Vec::new(),
        timeout_ms: 5_000,
        max_response_bytes: 65_536,
        max_rows: 1_000,
        max_payload_bytes: 1024 * 1024,
        allowed_capabilities: caps.clone(),
        handoff_dir: None,
        inline_payload_threshold_bytes: Some(0),
        session_mode: Some(seaglass_registry_model::ProcessPortSessionMode::SingleShot),
        sandbox: Some(seaglass_registry_model::ProcessPortSandboxPolicy::ReadOnlyHandoff),
        preferred_format: Some(seaglass_registry_model::DataPlaneFormat::ArrowIpc),
        handoff_transport: Some(seaglass_registry_model::ProcessPortHandoffTransport::MemfdSealed),
        executable_blake3: None,
    };
    let host = seaglass_plugin_host::process_port::ProcessPortHost::from_config(cfg)?;
    assert_eq!(
        host.handoff_transport(),
        seaglass_registry_model::ProcessPortHandoffTransport::MemfdSealed
    );
    let resp = host.sink(seaglass_registry_model::SinkRequest {
        provider: "memfd-sink".to_string(),
        endpoint: "write".to_string(),
        params: std::collections::BTreeMap::new(),
        input: seaglass_registry_model::DataPlanePayload {
            format: seaglass_registry_model::DataPlaneFormat::ArrowIpc,
            bytes: Some(payload_bytes.clone()),
            artifact_ref: None,
            row_count: Some(1),
            byte_count: u64::try_from(payload_bytes.len())?,
            schema_hash: seaglass_registry_model::process_port_blake3_hex(b"id:int64"),
            data_hash: payload_hash.clone(),
        },
        limits: support::default_limits(),
        allowed_capabilities: caps,
    })?;
    assert_eq!(
        resp.receipt.status,
        seaglass_registry_model::ExecutionReceiptStatus::Succeeded
    );
    assert_eq!(
        resp.receipt.input_data_hash.as_deref(),
        Some(payload_hash.as_str())
    );
    Ok(())
}
