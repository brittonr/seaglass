#![cfg(not(target_arch = "wasm32"))]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

#[path = "support/dir.rs"]
mod dir;
mod support;

use seaglass_registry_model::{
    ProviderEndpointDispatcher, ProviderEndpointHost, ProviderEndpointRegistry,
};

struct TransformScriptSpec<'a> {
    provider: &'a str,
    format_wire: &'a str,
    input_hash: &'a str,
    output_bytes: &'a [u8],
    is_persistent: bool,
}

fn mock_transform_script(spec: TransformScriptSpec<'_>) -> String {
    debug_assert!(!spec.provider.is_empty());
    let output_hash = seaglass_registry_model::process_port_blake3_hex(spec.output_bytes);
    let output_b64 = seaglass_registry_model::encode_standard_base64(spec.output_bytes);
    let schema_hash = seaglass_registry_model::process_port_blake3_hex(b"id:int64,score:utf8");
    let params_hash = seaglass_registry_model::process_port_blake3_hex(
        br#"{"ruleset":{"type":"string","value":"strict"}}"#,
    );
    let proto = seaglass_registry_model::PROCESS_PORT_PROTOCOL_VERSION;
    let body = format!(
        r#"case "$req" in
  *'"op":"manifest"'*)
    printf '%s\n' '{{"kind":"manifest","protocol_version":"{proto}","manifest":{{"abi_version":"seaglass.plugin-abi.v1","provider":{{"name":"{provider}","version":"1.0.0","display_name":"Mock Transform","description":"Test transform port","adapter":"process","capabilities":["transform_execute","process_spawn"]}},"operations":[],"source_endpoints":[],"sink_endpoints":[],"transform_endpoints":[{{"name":"enrich","mode":"transform","display_name":"Enrich","description":"Enrich rows","parameter_schema":{{"fields":[{{"name":"ruleset","value_type":{{"type":"string"}},"required":true,"description":"Ruleset","default_value":null}}],"allow_extra":false}},"table_schema":{{"type":"any"}},"capabilities":["transform_execute","process_spawn"],"sink_declaration":null}}]}}}}'
    ;;
  *'"op":"invoke_transform"'*)
    printf '%s\n' '{{"kind":"invoke_transform","protocol_version":"{proto}","output":{{"format":"{format_wire}","bytes_base64":"{output_b64}","row_count":2,"byte_count":{byte_len},"schema_hash":"{schema_hash}","data_hash":"{output_hash}"}},"output_schema":{{"fields":[{{"name":"id","data_type":{{"type":"int64"}},"nullable":false}},{{"name":"score","data_type":{{"type":"utf8"}},"nullable":false}}]}},"receipt":{{"provider":"{provider}","provider_version":"1.0.0","abi_version":"seaglass.plugin-abi.v1","operation":"enrich","mode":"transform_execute","product_kind":"materialized_data_provider","artifact_fingerprint":null,"manifest_fingerprint":null,"policy_fingerprint":null,"runtime_budget_identity":null,"adapter_fingerprint":null,"params_hash":"{params_hash}","input_schema_hash":null,"input_data_hash":"{input_hash}","plan_hash":null,"runner_hash":null,"output_schema_hash":"{schema_hash}","output_data_hash":"{output_hash}","capabilities_used":["transform_execute","process_spawn"],"cache_decision":"not_eligible","cache_denial_reason":null,"endpoint_ref":"redacted:MockTransform:enrich","credential_ref_hash":null,"idempotency_key":null,"transaction_ref":null,"status":"succeeded","diagnostics":[{{"severity":"warning","code":"cell_rule","message":"invalid code","path":null,"row_index":1,"column":"score","rule_id":"R-01","fix_hint":"use A-Z"}}]}}}}'
    ;;
  *)
    printf '%s\n' '{{"kind":"error","protocol_version":"{proto}","code":"unsupported_operation","message":"unexpected"}}'
    ;;
esac"#,
        provider = spec.provider,
        format_wire = spec.format_wire,
        input_hash = spec.input_hash,
        byte_len = spec.output_bytes.len(),
    );
    debug_assert!(!body.is_empty());
    if spec.is_persistent {
        format!("while IFS= read -r req; do\n{body}\ndone")
    } else {
        format!("IFS= read -r req\n{body}")
    }
}

fn assert_transform_response(
    response: &seaglass_registry_model::TransformResponse,
    output_bytes: &[u8],
    expected_out_hash: &str,
) {
    assert_eq!(
        response.output.format,
        seaglass_registry_model::DataPlaneFormat::ArrowIpc
    );
    assert_eq!(response.output.bytes.as_deref(), Some(output_bytes));
    assert_eq!(response.output.data_hash, expected_out_hash);
    assert_eq!(response.receipt.diagnostics.len(), 1);
    assert_eq!(response.receipt.diagnostics[0].row_index, Some(1));
    assert_eq!(
        response.receipt.diagnostics[0].column.as_deref(),
        Some("score")
    );
    assert_eq!(
        response.receipt.diagnostics[0].rule_id.as_deref(),
        Some("R-01")
    );
    assert_eq!(
        response.receipt.diagnostics[0].fix_hint.as_deref(),
        Some("use A-Z")
    );
}

fn transform_host_config(
    script: &support::TempScript,
    handoff: &dir::TempDir0700,
    mode: seaglass_registry_model::ProcessPortSessionMode,
) -> seaglass_registry_model::ProcessPortHostConfig {
    seaglass_registry_model::ProcessPortHostConfig {
        schema_version: seaglass_registry_model::PROCESS_PORT_HOST_CONFIG_SCHEMA_VERSION
            .to_string(),
        executable: script.path.to_string_lossy().to_string(),
        args: Vec::new(),
        timeout_ms: 5_000,
        max_response_bytes: 65_536,
        max_rows: 1_000,
        max_payload_bytes: 1024 * 1024,
        allowed_capabilities: vec![
            seaglass_registry_model::ProviderCapability::TransformExecute,
            seaglass_registry_model::ProviderCapability::ProcessSpawn,
        ],
        handoff_dir: Some(handoff.path.to_string_lossy().to_string()),
        inline_payload_threshold_bytes: Some(4),
        session_mode: Some(mode),
        sandbox: None,
        preferred_format: Some(seaglass_registry_model::DataPlaneFormat::ArrowIpc),
        handoff_transport: None,
        executable_blake3: None,
    }
}

fn verify_transform_mode(
    mode: seaglass_registry_model::ProcessPortSessionMode,
    is_persistent: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let input_bytes = b"ARROW1-mock-input-bytes".to_vec();
    let input_hash = seaglass_registry_model::process_port_blake3_hex(&input_bytes);
    let output_bytes = b"ARROW1-mock-output-bytes".to_vec();
    let expected_out_hash = seaglass_registry_model::process_port_blake3_hex(&output_bytes);

    let script = support::TempScript::new(&mock_transform_script(TransformScriptSpec {
        provider: "mock-transform",
        format_wire: "arrow_ipc",
        input_hash: &input_hash,
        output_bytes: &output_bytes,
        is_persistent,
    }))?;
    let handoff = dir::TempDir0700::new("transform-handoff")?;
    let config = transform_host_config(&script, &handoff, mode);
    let host =
        seaglass_plugin_host::multi_process_port::MultiProcessPortHost::from_configs(vec![config])?;
    assert_eq!(
        host.preferred_data_plane_format("mock-transform"),
        seaglass_registry_model::DataPlaneFormat::ArrowIpc
    );
    assert!(host
        .resolve_transform_endpoint("mock-transform", "enrich")
        .is_some());

    let mut spec_params = std::collections::BTreeMap::new();
    spec_params.insert("ruleset".to_string(), "strict".to_string());
    let spec = seaglass_registry_model::ProviderEndpointSpec::new(
        seaglass_registry_model::ProviderEndpointRequest {
            provider: "mock-transform".to_string(),
            endpoint: "enrich".to_string(),
            params: spec_params,
        },
    )?;
    let mut abi_params = std::collections::BTreeMap::new();
    abi_params.insert(
        "ruleset".to_string(),
        seaglass_registry_model::AbiValue::String("strict".to_string()),
    );
    host.validate_transform_invocation(&spec, &abi_params)?;

    let response = host.transform(seaglass_registry_model::TransformRequest {
        provider: "mock-transform".to_string(),
        endpoint: "enrich".to_string(),
        params: abi_params,
        input: seaglass_registry_model::DataPlanePayload {
            format: seaglass_registry_model::DataPlaneFormat::ArrowIpc,
            bytes: Some(input_bytes.clone()),
            artifact_ref: None,
            row_count: Some(2),
            byte_count: u64::try_from(input_bytes.len())?,
            schema_hash: seaglass_registry_model::process_port_blake3_hex(b"id:int64"),
            data_hash: input_hash,
        },
        limits: support::default_limits(),
        allowed_capabilities: vec![
            seaglass_registry_model::ProviderCapability::TransformExecute,
            seaglass_registry_model::ProviderCapability::ProcessSpawn,
        ],
    })?;
    assert_transform_response(&response, &output_bytes, &expected_out_hash);
    Ok(())
}

#[test]
fn process_port_host_invoke_transform_supports_arrow_ipc_single_shot_and_persistent(
) -> Result<(), Box<dyn std::error::Error>> {
    verify_transform_mode(
        seaglass_registry_model::ProcessPortSessionMode::SingleShot,
        false,
    )?;
    verify_transform_mode(
        seaglass_registry_model::ProcessPortSessionMode::PersistentNdjson,
        true,
    )?;
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn process_port_read_only_handoff_sandbox_blocks_writes_outside_handoff_dir(
) -> Result<(), Box<dyn std::error::Error>> {
    let handoff = dir::TempDir0700::new("sandbox-handoff")?;
    let outside = dir::TempDir0700::new("sandbox-outside")?;
    let escape_file = outside.path.join("escaped.txt");
    let allowed_file = handoff.path.join("allowed.txt");
    let proto = seaglass_registry_model::PROCESS_PORT_PROTOCOL_VERSION;

    let script_body = format!(
        r#"IFS= read -r req
printf 'ok' > '{allowed}' 2>/dev/null
allowed_rc=$?
printf 'escape' > '{escape}' 2>/dev/null
escape_rc=$?
if [ "$allowed_rc" -eq 0 ] && [ "$escape_rc" -ne 0 ]; then
  printf '%s\n' '{{"kind":"manifest","protocol_version":"{proto}","manifest":{{"abi_version":"seaglass.plugin-abi.v1","provider":{{"name":"sandboxed-port","version":"1.0.0","display_name":"Sandboxed","description":"Sandbox test","adapter":"process","capabilities":["source_read","process_spawn"]}},"operations":[],"source_endpoints":[],"sink_endpoints":[]}}}}'
else
  printf '%s\n' '{{"kind":"error","protocol_version":"{proto}","code":"internal_error","message":"sandbox check failed"}}'
fi"#,
        allowed = allowed_file.display(),
        escape = escape_file.display(),
    );
    let script = support::TempScript::new(&script_body)?;
    let config = seaglass_registry_model::ProcessPortHostConfig {
        schema_version: seaglass_registry_model::PROCESS_PORT_HOST_CONFIG_SCHEMA_VERSION
            .to_string(),
        executable: script.path.to_string_lossy().to_string(),
        args: Vec::new(),
        timeout_ms: 5_000,
        max_response_bytes: 65_536,
        max_rows: 1_000,
        max_payload_bytes: 1024 * 1024,
        allowed_capabilities: vec![
            seaglass_registry_model::ProviderCapability::SourceRead,
            seaglass_registry_model::ProviderCapability::ProcessSpawn,
        ],
        handoff_dir: Some(handoff.path.to_string_lossy().to_string()),
        inline_payload_threshold_bytes: None,
        session_mode: Some(seaglass_registry_model::ProcessPortSessionMode::SingleShot),
        sandbox: Some(seaglass_registry_model::ProcessPortSandboxPolicy::ReadOnlyHandoff),
        preferred_format: None,
        handoff_transport: None,
        executable_blake3: None,
    };

    if seaglass_plugin_host::process_port_sandbox::linux_landlock_abi_version().is_some() {
        let host = seaglass_plugin_host::process_port::ProcessPortHost::from_config(config)?;
        assert_eq!(host.manifest().provider.name, "sandboxed-port");
        assert_eq!(
            host.sandbox_policy(),
            seaglass_registry_model::ProcessPortSandboxPolicy::ReadOnlyHandoff
        );
        assert!(allowed_file.exists());
        assert!(!escape_file.exists());
    }
    Ok(())
}
