#![cfg(not(target_arch = "wasm32"))]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

mod support;

use seaglass_registry_model::{
    ProviderEndpointDispatcher, ProviderEndpointHost, ProviderEndpointRegistry,
};

struct MockSinkHashes<'a> {
    input_hash: &'a str,
    output_hash: &'a str,
    params_hash: &'a str,
}

fn port_config(
    script: &support::TempScript,
    max_rows: u64,
    capabilities: Vec<seaglass_registry_model::ProviderCapability>,
) -> seaglass_registry_model::ProcessPortHostConfig {
    seaglass_registry_model::ProcessPortHostConfig {
        schema_version: seaglass_registry_model::PROCESS_PORT_HOST_CONFIG_SCHEMA_VERSION
            .to_string(),
        executable: script.path.to_string_lossy().to_string(),
        args: Vec::new(),
        timeout_ms: 5_000,
        max_response_bytes: 65_536,
        max_rows,
        max_payload_bytes: 1024 * 1024,
        allowed_capabilities: capabilities,
        handoff_dir: None,
        inline_payload_threshold_bytes: None,
        session_mode: None,
        sandbox: None,
        preferred_format: None,
        handoff_transport: None,
        executable_blake3: None,
    }
}

fn mock_sink_script(hashes: MockSinkHashes<'_>) -> String {
    format!(
        r#"IFS= read -r req
case "$req" in
  *'"op":"manifest"'*)
    printf '%s' '{{"kind":"manifest","protocol_version":"{proto}","manifest":{{"abi_version":"seaglass.plugin-abi.v1","provider":{{"name":"mock-validator","version":"0.1.0","display_name":"Mock Validator","description":"Dry-run process port test double","adapter":"process","capabilities":["sink_write","process_spawn"]}},"operations":[],"source_endpoints":[],"sink_endpoints":[{{"name":"dry_run","mode":"sink","display_name":"Dry Run","description":"Validate records offline","parameter_schema":{{"fields":[{{"name":"as_of","value_type":{{"type":"string"}},"required":true,"description":"Explicit as-of date","default_value":null}}],"allow_extra":false}},"table_schema":{{"type":"any"}},"capabilities":["sink_write","process_spawn"],"sink_declaration":{{"mode":"dry_run_only","supports_dry_run":true,"requires_idempotency_key":false,"supports_retry":false,"supports_transactional_commit":false,"supports_rollback":false,"idempotency_key_scope":null}}}}]}}}}'
    ;;
  *'"op":"invoke_sink"'*)
    printf '%s' '{{"kind":"invoke_sink","protocol_version":"{proto}","receipt":{{"provider":"mock-validator","provider_version":"0.1.0","abi_version":"seaglass.plugin-abi.v1","operation":"dry_run","mode":"sink_write","product_kind":"sink_provider","artifact_fingerprint":null,"manifest_fingerprint":null,"policy_fingerprint":null,"runtime_budget_identity":null,"adapter_fingerprint":null,"params_hash":"{params_hash}","input_schema_hash":null,"input_data_hash":"{input_hash}","plan_hash":null,"runner_hash":null,"output_schema_hash":null,"output_data_hash":"{output_hash}","capabilities_used":["sink_write","process_spawn"],"cache_decision":"not_eligible","cache_denial_reason":"authority_bearing_capability_requires_explicit_policy","endpoint_ref":"redacted:MockValidator:verdict","credential_ref_hash":null,"idempotency_key":null,"transaction_ref":null,"status":"succeeded","diagnostics":[]}}}}'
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

fn mock_source_script(payload_bytes: &[u8], data_hash: &str) -> String {
    debug_assert!(!payload_bytes.is_empty());
    debug_assert!(!data_hash.is_empty());
    let b64 = seaglass_registry_model::encode_standard_base64(payload_bytes);
    let schema_hash = seaglass_registry_model::process_port_blake3_hex(b"id:int64,name:string");
    let params_hash = seaglass_registry_model::process_port_blake3_hex(b"{}");
    format!(
        r#"IFS= read -r req
case "$req" in
  *'"op":"manifest"'*)
    printf '%s' '{{"kind":"manifest","protocol_version":"{proto}","manifest":{{"abi_version":"seaglass.plugin-abi.v1","provider":{{"name":"mock-source","version":"0.1.0","display_name":"Mock Source","description":"Source process port test double","adapter":"process","capabilities":["source_read","process_spawn"]}},"operations":[],"source_endpoints":[{{"name":"read_rows","mode":"source","display_name":"Read Rows","description":"Emit rows offline","parameter_schema":{{"fields":[],"allow_extra":false}},"table_schema":{{"type":"any"}},"capabilities":["source_read","process_spawn"],"sink_declaration":null}}],"sink_endpoints":[]}}}}'
    ;;
  *'"op":"invoke_source"'*)
    printf '%s' '{{"kind":"invoke_source","protocol_version":"{proto}","output":{{"format":"parquet","bytes_base64":"{b64}","row_count":2,"byte_count":{byte_count},"schema_hash":"{schema_hash}","data_hash":"{data_hash}"}},"output_schema":{{"fields":[{{"name":"id","data_type":{{"type":"int64"}},"nullable":false}},{{"name":"name","data_type":{{"type":"utf8"}},"nullable":false}}]}},"receipt":{{"provider":"mock-source","provider_version":"0.1.0","abi_version":"seaglass.plugin-abi.v1","operation":"read_rows","mode":"source_read","product_kind":"source_provider","artifact_fingerprint":null,"manifest_fingerprint":null,"policy_fingerprint":null,"runtime_budget_identity":null,"adapter_fingerprint":null,"params_hash":"{params_hash}","input_schema_hash":null,"input_data_hash":null,"plan_hash":null,"runner_hash":null,"output_schema_hash":"{schema_hash}","output_data_hash":"{data_hash}","capabilities_used":["source_read","process_spawn"],"cache_decision":"not_eligible","cache_denial_reason":"authority_bearing_capability_requires_explicit_policy","endpoint_ref":"redacted:MockSource:rows","credential_ref_hash":null,"idempotency_key":null,"transaction_ref":null,"status":"succeeded","diagnostics":[]}}}}'
    ;;
  *)
    printf '%s' '{{"kind":"error","protocol_version":"{proto}","code":"unsupported_operation","message":"unexpected request"}}'
    ;;
esac"#,
        proto = seaglass_registry_model::PROCESS_PORT_PROTOCOL_VERSION,
        b64 = b64,
        byte_count = payload_bytes.len(),
        schema_hash = schema_hash,
        data_hash = data_hash,
        params_hash = params_hash,
    )
}

fn assert_composite_isolation(
    composite: &seaglass_plugin_host::multi_process_port::MultiProcessPortHost,
) {
    assert_eq!(composite.manifests().len(), 2);
    assert!(composite
        .resolve_source_endpoint("mock-source", "read_rows")
        .is_some());
    assert!(composite
        .resolve_sink_endpoint("mock-validator", "dry_run")
        .is_some());
    assert!(composite
        .resolve_source_endpoint("mock-validator", "read_rows")
        .is_none());

    let source_policy = composite.endpoint_policy_for_provider("mock-source");
    assert!(source_policy
        .allowed_capabilities
        .contains(&seaglass_registry_model::ProviderCapability::SourceRead));
    assert!(!source_policy
        .allowed_capabilities
        .contains(&seaglass_registry_model::ProviderCapability::SinkWrite));
    assert_eq!(source_policy.limits.max_rows, 100);

    let sink_policy = composite.endpoint_policy_for_provider("mock-validator");
    assert!(sink_policy
        .allowed_capabilities
        .contains(&seaglass_registry_model::ProviderCapability::SinkWrite));
    assert!(!sink_policy
        .allowed_capabilities
        .contains(&seaglass_registry_model::ProviderCapability::SourceRead));
    assert_eq!(sink_policy.limits.max_rows, 1_000);
}

struct CompositeDispatchExpectation<'a> {
    source_hash: &'a str,
    sink_bytes: &'a [u8],
    sink_input_hash: &'a str,
    sink_output_hash: &'a str,
}

fn assert_composite_dispatch(
    composite: &seaglass_plugin_host::multi_process_port::MultiProcessPortHost,
    expected: CompositeDispatchExpectation<'_>,
) -> Result<(), Box<dyn std::error::Error>> {
    let src_resp = composite.source(seaglass_registry_model::SourceRequest {
        provider: "mock-source".to_string(),
        endpoint: "read_rows".to_string(),
        params: std::collections::BTreeMap::new(),
        limits: composite.endpoint_policy().limits,
        allowed_capabilities: composite.endpoint_policy().allowed_capabilities,
    })?;
    assert_eq!(src_resp.output.data_hash, expected.source_hash);

    let mut sink_params = std::collections::BTreeMap::new();
    sink_params.insert(
        "as_of".to_string(),
        seaglass_registry_model::AbiValue::String("2026-08-15".to_string()),
    );
    let sink_resp = composite.sink(seaglass_registry_model::SinkRequest {
        provider: "mock-validator".to_string(),
        endpoint: "dry_run".to_string(),
        params: sink_params,
        input: seaglass_registry_model::DataPlanePayload {
            format: seaglass_registry_model::DataPlaneFormat::Parquet,
            bytes: Some(expected.sink_bytes.to_vec()),
            artifact_ref: None,
            row_count: Some(2),
            byte_count: u64::try_from(expected.sink_bytes.len())?,
            schema_hash: seaglass_registry_model::process_port_blake3_hex(b"schema"),
            data_hash: expected.sink_input_hash.to_string(),
        },
        limits: composite.endpoint_policy().limits,
        allowed_capabilities: composite.endpoint_policy().allowed_capabilities,
    })?;
    assert_eq!(
        sink_resp.receipt.output_data_hash.as_deref(),
        Some(expected.sink_output_hash)
    );
    Ok(())
}

#[test]
fn multi_process_port_host_routes_source_and_sink_and_rejects_duplicates(
) -> Result<(), Box<dyn std::error::Error>> {
    let source_bytes = b"PAR1-multi-source".to_vec();
    let source_hash = seaglass_registry_model::process_port_blake3_hex(&source_bytes);
    let source_script = support::TempScript::new(&mock_source_script(&source_bytes, &source_hash))?;

    let sink_bytes = b"PAR1-multi-sink".to_vec();
    let sink_input_hash = seaglass_registry_model::process_port_blake3_hex(&sink_bytes);
    let sink_output_hash = seaglass_registry_model::process_port_blake3_hex(b"multi-verdict");
    let sink_params_hash = seaglass_registry_model::process_port_blake3_hex(
        br#"{"as_of":{"type":"string","value":"2026-08-15"}}"#,
    );
    let sink_script = support::TempScript::new(&mock_sink_script(MockSinkHashes {
        input_hash: &sink_input_hash,
        output_hash: &sink_output_hash,
        params_hash: &sink_params_hash,
    }))?;

    let src_caps = vec![
        seaglass_registry_model::ProviderCapability::SourceRead,
        seaglass_registry_model::ProviderCapability::ProcessSpawn,
    ];
    let sink_caps = vec![
        seaglass_registry_model::ProviderCapability::SinkWrite,
        seaglass_registry_model::ProviderCapability::ProcessSpawn,
    ];
    let composite =
        seaglass_plugin_host::multi_process_port::MultiProcessPortHost::from_configs(vec![
            port_config(&source_script, 100, src_caps.clone()),
            port_config(&sink_script, 1_000, sink_caps),
        ])?;
    assert_composite_isolation(&composite);
    assert_composite_dispatch(
        &composite,
        CompositeDispatchExpectation {
            source_hash: &source_hash,
            sink_bytes: &sink_bytes,
            sink_input_hash: &sink_input_hash,
            sink_output_hash: &sink_output_hash,
        },
    )?;

    let dup_err =
        match seaglass_plugin_host::multi_process_port::MultiProcessPortHost::from_configs(vec![
            port_config(&source_script, 100, src_caps.clone()),
            port_config(&source_script, 100, src_caps),
        ]) {
            Ok(_) => return Err("duplicate provider name must fail closed".into()),
            Err(err) => err,
        };
    assert!(dup_err
        .to_string()
        .contains("duplicate process-port provider name"));
    assert_eq!(support::default_limits().max_rows, 1_000);
    Ok(())
}
