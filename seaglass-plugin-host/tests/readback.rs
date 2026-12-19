#![cfg(not(target_arch = "wasm32"))]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

mod support;

use seaglass_registry_model::{ProviderEndpointDispatcher, ProviderEndpointHost};

struct MockSourceSpec<'a> {
    provider_name: &'a str,
    payload_bytes: &'a [u8],
    data_hash: &'a str,
    format_name: &'a str,
}

fn source_config(script: &support::TempScript) -> seaglass_registry_model::ProcessPortHostConfig {
    seaglass_registry_model::ProcessPortHostConfig {
        schema_version: seaglass_registry_model::PROCESS_PORT_HOST_CONFIG_SCHEMA_VERSION
            .to_string(),
        executable: script.path.to_string_lossy().to_string(),
        args: Vec::new(),
        timeout_ms: 5_000,
        max_response_bytes: 65_536,
        max_rows: 100,
        max_payload_bytes: 1024 * 1024,
        allowed_capabilities: vec![
            seaglass_registry_model::ProviderCapability::SourceRead,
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

fn mock_source_port_script(spec: MockSourceSpec<'_>) -> String {
    debug_assert!(!spec.provider_name.is_empty());
    debug_assert!(!spec.data_hash.is_empty());
    let b64 = seaglass_registry_model::encode_standard_base64(spec.payload_bytes);
    let schema_hash = seaglass_registry_model::process_port_blake3_hex(b"id:int64,name:string");
    let params_hash = seaglass_registry_model::process_port_blake3_hex(
        br#"{"limit":{"type":"i64","value":10},"strict":{"type":"bool","value":true}}"#,
    );
    format!(
        r#"IFS= read -r req
case "$req" in
  *'"op":"manifest"'*)
    printf '%s' '{{"kind":"manifest","protocol_version":"{proto}","manifest":{{"abi_version":"seaglass.plugin-abi.v1","provider":{{"name":"{provider}","version":"0.1.0","display_name":"Mock Source","description":"Source process port test double","adapter":"process","capabilities":["source_read","process_spawn"]}},"operations":[],"source_endpoints":[{{"name":"read_rows","mode":"source","display_name":"Read Rows","description":"Emit rows offline","parameter_schema":{{"fields":[{{"name":"limit","value_type":{{"type":"integer"}},"required":false,"description":"Row limit","default_value":null}},{{"name":"strict","value_type":{{"type":"boolean"}},"required":false,"description":"Strict mode","default_value":null}}],"allow_extra":false}},"table_schema":{{"type":"any"}},"capabilities":["source_read","process_spawn"],"sink_declaration":null}}],"sink_endpoints":[]}}}}'
    ;;
  *'"op":"invoke_source"'*)
    printf '%s' '{{"kind":"invoke_source","protocol_version":"{proto}","output":{{"format":"{format_name}","bytes_base64":"{b64}","row_count":2,"byte_count":{byte_count},"schema_hash":"{schema_hash}","data_hash":"{data_hash}"}},"output_schema":{{"fields":[{{"name":"id","data_type":{{"type":"int64"}},"nullable":false}},{{"name":"name","data_type":{{"type":"utf8"}},"nullable":false}}]}},"receipt":{{"provider":"{provider}","provider_version":"0.1.0","abi_version":"seaglass.plugin-abi.v1","operation":"read_rows","mode":"source_read","product_kind":"source_provider","artifact_fingerprint":null,"manifest_fingerprint":null,"policy_fingerprint":null,"runtime_budget_identity":null,"adapter_fingerprint":null,"params_hash":"{params_hash}","input_schema_hash":null,"input_data_hash":null,"plan_hash":null,"runner_hash":null,"output_schema_hash":"{schema_hash}","output_data_hash":"{data_hash}","capabilities_used":["source_read","process_spawn"],"cache_decision":"not_eligible","cache_denial_reason":"authority_bearing_capability_requires_explicit_policy","endpoint_ref":"redacted:MockSource:rows","credential_ref_hash":null,"idempotency_key":null,"transaction_ref":null,"status":"succeeded","diagnostics":[{{"severity":"info","code":"source_summary","message":"rows=2","path":null}}]}}}}'
    ;;
  *)
    printf '%s' '{{"kind":"error","protocol_version":"{proto}","code":"unsupported_operation","message":"unexpected request"}}'
    ;;
esac"#,
        proto = seaglass_registry_model::PROCESS_PORT_PROTOCOL_VERSION,
        provider = spec.provider_name,
        format_name = spec.format_name,
        b64 = b64,
        byte_count = spec.payload_bytes.len(),
        schema_hash = schema_hash,
        data_hash = spec.data_hash,
        params_hash = params_hash,
    )
}

fn invoke_mock_source(
    spec: MockSourceSpec<'_>,
) -> Result<seaglass_registry_model::SourceResponse, Box<dyn std::error::Error>> {
    debug_assert!(!spec.provider_name.is_empty());
    let script = support::TempScript::new(&mock_source_port_script(spec))?;
    let host =
        seaglass_plugin_host::process_port::ProcessPortHost::from_config(source_config(&script))?;
    let mut params = std::collections::BTreeMap::new();
    params.insert(
        "limit".to_string(),
        seaglass_registry_model::AbiValue::I64(10),
    );
    params.insert(
        "strict".to_string(),
        seaglass_registry_model::AbiValue::Bool(true),
    );
    let response = host.source(seaglass_registry_model::SourceRequest {
        provider: "mock-source".to_string(),
        endpoint: "read_rows".to_string(),
        params,
        limits: host.endpoint_policy().limits,
        allowed_capabilities: vec![
            seaglass_registry_model::ProviderCapability::SourceRead,
            seaglass_registry_model::ProviderCapability::ProcessSpawn,
        ],
    })?;
    debug_assert!(!response.output.data_hash.is_empty());
    Ok(response)
}

#[test]
fn process_port_host_executes_invoke_source_and_verifies_digest_and_format(
) -> Result<(), Box<dyn std::error::Error>> {
    let payload_bytes = b"PAR1-mock-source-bytes".to_vec();
    let data_hash = seaglass_registry_model::process_port_blake3_hex(&payload_bytes);

    let response = invoke_mock_source(MockSourceSpec {
        provider_name: "mock-source",
        payload_bytes: &payload_bytes,
        data_hash: &data_hash,
        format_name: "parquet",
    })?;
    assert_eq!(
        response.output.format,
        seaglass_registry_model::DataPlaneFormat::Parquet
    );
    assert_eq!(
        response.output.bytes.as_deref(),
        Some(payload_bytes.as_slice())
    );
    assert_eq!(response.output.data_hash, data_hash);
    assert_eq!(response.output_schema.fields.len(), 2);
    assert_eq!(
        response.receipt.output_data_hash.as_deref(),
        Some(data_hash.as_str())
    );

    let bad_hash = "0".repeat(64);
    let tampered_err = match invoke_mock_source(MockSourceSpec {
        provider_name: "mock-source",
        payload_bytes: &payload_bytes,
        data_hash: &bad_hash,
        format_name: "parquet",
    }) {
        Ok(_) => return Err("tampered data_hash must fail closed".into()),
        Err(err) => err,
    };
    assert!(tampered_err.to_string().contains("data_hash"));

    let arrow_resp = invoke_mock_source(MockSourceSpec {
        provider_name: "mock-source",
        payload_bytes: &payload_bytes,
        data_hash: &data_hash,
        format_name: "arrow_ipc",
    })?;
    assert_eq!(
        arrow_resp.output.format,
        seaglass_registry_model::DataPlaneFormat::ArrowIpc
    );

    let wrong_fmt_err = match invoke_mock_source(MockSourceSpec {
        provider_name: "mock-source",
        payload_bytes: &payload_bytes,
        data_hash: &data_hash,
        format_name: "csv",
    }) {
        Ok(_) => return Err("unsupported format must fail closed".into()),
        Err(err) => err,
    };
    assert_ne!(wrong_fmt_err.to_string(), "");
    assert_eq!(support::default_limits().max_rows, 1_000);
    Ok(())
}
