#![cfg(not(target_arch = "wasm32"))]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

mod support;

use seaglass_registry_model::ProviderEndpointStreamHost;

struct SourceStreamScriptSpec<'a> {
    batch0: &'a [u8],
    batch1: &'a [u8],
    tamper_batch1_digest: bool,
}

fn mock_chunked_source_script(spec: SourceStreamScriptSpec<'_>) -> String {
    debug_assert!(!spec.batch0.is_empty());
    debug_assert!(!spec.batch1.is_empty());
    let proto = seaglass_registry_model::PROCESS_PORT_PROTOCOL_VERSION;
    let h0 = seaglass_registry_model::process_port_blake3_hex(spec.batch0);
    let h1 = seaglass_registry_model::process_port_blake3_hex(spec.batch1);
    let b64_0 = seaglass_registry_model::encode_standard_base64(spec.batch0);
    let b64_1 = seaglass_registry_model::encode_standard_base64(spec.batch1);
    let r0 = seaglass_registry_model::stream_rolling_blake3_step(None, 0, &h0);
    let r1 = if spec.tamper_batch1_digest {
        "0".repeat(64)
    } else {
        seaglass_registry_model::stream_rolling_blake3_step(Some(&r0), 1, &h1)
    };
    let schema_hash = seaglass_registry_model::process_port_blake3_hex(b"id:int64,score:utf8");
    let params_hash = seaglass_registry_model::process_port_blake3_hex(b"{}");
    let len0 = spec.batch0.len();
    let len1 = spec.batch1.len();
    format!(
        r#"while IFS= read -r req; do
case "$req" in
  *'"op":"manifest"'*)
    printf '%s\n' '{{"kind":"manifest","protocol_version":"{proto}","manifest":{{"abi_version":"seaglass.plugin-abi.v1","provider":{{"name":"stream-src","version":"1.0.0","display_name":"Stream Src","description":"Chunked source","adapter":"process","capabilities":["source_read","process_spawn","chunked_streaming"]}},"operations":[],"source_endpoints":[{{"name":"rows","mode":"source","display_name":"Rows","description":"Rows","parameter_schema":{{"fields":[],"allow_extra":false}},"table_schema":{{"type":"any"}},"capabilities":["source_read","process_spawn","chunked_streaming"],"sink_declaration":null}}],"sink_endpoints":[]}}}}'
    ;;
  *'"op":"invoke_source"'*'"projected_columns":["id","score"]'*)
    printf '%s\n' '{{"kind":"invoke_source","protocol_version":"{proto}","output":{{"format":"arrow_ipc","bytes_base64":"{b64_0}","row_count":2,"byte_count":{len0},"schema_hash":"{schema_hash}","data_hash":"{h0}","batch_index":0,"is_final":false}},"output_schema":{{"fields":[{{"name":"id","data_type":{{"type":"int64"}},"nullable":false}},{{"name":"score","data_type":{{"type":"utf8"}},"nullable":false}}]}},"receipt":{{"provider":"stream-src","provider_version":"1.0.0","abi_version":"seaglass.plugin-abi.v1","operation":"rows","mode":"source_read","product_kind":"source_provider","artifact_fingerprint":null,"manifest_fingerprint":null,"policy_fingerprint":null,"runtime_budget_identity":null,"adapter_fingerprint":null,"params_hash":"{params_hash}","input_schema_hash":null,"input_data_hash":null,"plan_hash":null,"runner_hash":null,"output_schema_hash":"{schema_hash}","output_data_hash":"{r0}","capabilities_used":["source_read","process_spawn","chunked_streaming"],"cache_decision":"not_eligible","cache_denial_reason":null,"endpoint_ref":"redacted:StreamSrc:rows","credential_ref_hash":null,"idempotency_key":null,"transaction_ref":null,"status":"succeeded","diagnostics":[]}}}}'
    ;;
  *'"op":"invoke_source_next"'*'"batch_index":1'*)
    printf '%s\n' '{{"kind":"invoke_source_next","protocol_version":"{proto}","output":{{"format":"arrow_ipc","bytes_base64":"{b64_1}","row_count":3,"byte_count":{len1},"schema_hash":"{schema_hash}","data_hash":"{h1}","batch_index":1,"is_final":true}},"output_schema":{{"fields":[{{"name":"id","data_type":{{"type":"int64"}},"nullable":false}},{{"name":"score","data_type":{{"type":"utf8"}},"nullable":false}}]}},"receipt":{{"provider":"stream-src","provider_version":"1.0.0","abi_version":"seaglass.plugin-abi.v1","operation":"rows","mode":"source_read","product_kind":"source_provider","artifact_fingerprint":null,"manifest_fingerprint":null,"policy_fingerprint":null,"runtime_budget_identity":null,"adapter_fingerprint":null,"params_hash":"{params_hash}","input_schema_hash":null,"input_data_hash":null,"plan_hash":null,"runner_hash":null,"output_schema_hash":"{schema_hash}","output_data_hash":"{r1}","capabilities_used":["source_read","process_spawn","chunked_streaming"],"cache_decision":"not_eligible","cache_denial_reason":null,"endpoint_ref":"redacted:StreamSrc:rows","credential_ref_hash":null,"idempotency_key":null,"transaction_ref":null,"status":"succeeded","diagnostics":[]}}}}'
    ;;
  *)
    printf '%s\n' '{{"kind":"error","protocol_version":"{proto}","code":"invalid_parameters","message":"unexpected request"}}'
    ;;
esac
done"#
    )
}

struct SinkRoots<'a> {
    r0: &'a str,
    r1: &'a str,
}

fn mock_chunked_sink_script(roots: SinkRoots<'_>) -> String {
    let r0 = roots.r0;
    let r1 = roots.r1;
    debug_assert_eq!(r0.len(), 64);
    debug_assert_eq!(r1.len(), 64);
    let proto = seaglass_registry_model::PROCESS_PORT_PROTOCOL_VERSION;
    let params_hash = seaglass_registry_model::process_port_blake3_hex(b"{}");
    format!(
        r#"while IFS= read -r req; do
case "$req" in
  *'"op":"manifest"'*)
    printf '%s\n' '{{"kind":"manifest","protocol_version":"{proto}","manifest":{{"abi_version":"seaglass.plugin-abi.v1","provider":{{"name":"stream-sink","version":"1.0.0","display_name":"Stream Sink","description":"Chunked sink","adapter":"process","capabilities":["sink_write","process_spawn","chunked_streaming"]}},"operations":[],"source_endpoints":[],"sink_endpoints":[{{"name":"write","mode":"sink","display_name":"Write","description":"Write","parameter_schema":{{"fields":[],"allow_extra":false}},"table_schema":{{"type":"any"}},"capabilities":["sink_write","process_spawn","chunked_streaming"],"sink_declaration":{{"mode":"dry_run_only","supports_dry_run":true,"requires_idempotency_key":false,"supports_retry":false,"supports_transactional_commit":false,"supports_rollback":false,"idempotency_key_scope":null}}}}]}}}}'
    ;;
  *'"op":"invoke_sink_batch"'*'"batch_index":0'*)
    printf '%s\n' '{{"kind":"invoke_sink_batch","protocol_version":"{proto}","batch_index":0,"is_final":false,"rolling_data_hash":"{r0}"}}'
    ;;
  *'"op":"invoke_sink_batch"'*'"batch_index":1'*)
    printf '%s\n' '{{"kind":"invoke_sink_batch","protocol_version":"{proto}","batch_index":1,"is_final":true,"rolling_data_hash":"{r1}","receipt":{{"provider":"stream-sink","provider_version":"1.0.0","abi_version":"seaglass.plugin-abi.v1","operation":"write","mode":"sink_write","product_kind":"sink_provider","artifact_fingerprint":null,"manifest_fingerprint":null,"policy_fingerprint":null,"runtime_budget_identity":null,"adapter_fingerprint":null,"params_hash":"{params_hash}","input_schema_hash":null,"input_data_hash":"{r1}","plan_hash":null,"runner_hash":null,"output_schema_hash":null,"output_data_hash":"{r1}","capabilities_used":["sink_write","process_spawn","chunked_streaming"],"cache_decision":"not_eligible","cache_denial_reason":null,"endpoint_ref":"redacted:StreamSink:write","credential_ref_hash":null,"idempotency_key":null,"transaction_ref":null,"status":"succeeded","diagnostics":[]}}}}'
    ;;
  *)
    printf '%s\n' '{{"kind":"error","protocol_version":"{proto}","code":"invalid_parameters","message":"unexpected"}}'
    ;;
esac
done"#
    )
}

fn persistent_config(
    script: &support::TempScript,
    caps: Vec<seaglass_registry_model::ProviderCapability>,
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
        allowed_capabilities: caps,
        handoff_dir: None,
        inline_payload_threshold_bytes: None,
        session_mode: Some(seaglass_registry_model::ProcessPortSessionMode::PersistentNdjson),
        sandbox: None,
        preferred_format: Some(seaglass_registry_model::DataPlaneFormat::ArrowIpc),
        handoff_transport: None,
        executable_blake3: None,
    }
}

#[test]
fn chunked_source_streaming_verifies_rolling_merkle_and_projected_columns(
) -> Result<(), Box<dyn std::error::Error>> {
    let b0 = b"ARROW1-batch-zero";
    let b1 = b"ARROW1-batch-one-final";
    let script = support::TempScript::new(&mock_chunked_source_script(SourceStreamScriptSpec {
        batch0: b0,
        batch1: b1,
        tamper_batch1_digest: false,
    }))?;
    let caps = vec![
        seaglass_registry_model::ProviderCapability::SourceRead,
        seaglass_registry_model::ProviderCapability::ProcessSpawn,
        seaglass_registry_model::ProviderCapability::ChunkedStreaming,
    ];
    let host = seaglass_plugin_host::process_port::ProcessPortHost::from_config(
        persistent_config(&script, caps.clone()),
    )?;
    assert!(host.supports_chunked_streaming("stream-src"));
    let mut batches = Vec::new();
    let summary = host.source_stream(
        seaglass_registry_model::SourceStreamRequest {
            request: seaglass_registry_model::SourceRequest {
                provider: "stream-src".to_string(),
                endpoint: "rows".to_string(),
                params: std::collections::BTreeMap::new(),
                limits: support::default_limits(),
                allowed_capabilities: caps,
            },
            projected_columns: Some(vec!["id".to_string(), "score".to_string()]),
        },
        &mut |batch| {
            batches.push(batch);
            Ok(())
        },
    )?;
    assert!(summary.chunked);
    assert_eq!(summary.batch_count, 2);
    assert_eq!(batches.len(), 2);
    assert_eq!(batches[0].output.bytes.as_deref(), Some(&b0[..]));
    assert_eq!(batches[1].output.bytes.as_deref(), Some(&b1[..]));
    let h0 = seaglass_registry_model::process_port_blake3_hex(b0);
    let h1 = seaglass_registry_model::process_port_blake3_hex(b1);
    let r0 = seaglass_registry_model::stream_rolling_blake3_step(None, 0, &h0);
    let r1 = seaglass_registry_model::stream_rolling_blake3_step(Some(&r0), 1, &h1);
    assert_eq!(summary.expected_output_data_hash, r1);
    assert_eq!(
        summary.receipt.output_data_hash.as_deref(),
        Some(r1.as_str())
    );
    Ok(())
}

#[test]
fn chunked_source_streaming_rejects_tampered_rolling_digest(
) -> Result<(), Box<dyn std::error::Error>> {
    let script = support::TempScript::new(&mock_chunked_source_script(SourceStreamScriptSpec {
        batch0: b"ARROW1-b0",
        batch1: b"ARROW1-b1",
        tamper_batch1_digest: true,
    }))?;
    let caps = vec![
        seaglass_registry_model::ProviderCapability::SourceRead,
        seaglass_registry_model::ProviderCapability::ProcessSpawn,
        seaglass_registry_model::ProviderCapability::ChunkedStreaming,
    ];
    let host = seaglass_plugin_host::process_port::ProcessPortHost::from_config(
        persistent_config(&script, caps.clone()),
    )?;
    assert!(host.supports_chunked_streaming("stream-src"));
    let err = host
        .source_stream(
            seaglass_registry_model::SourceStreamRequest {
                request: seaglass_registry_model::SourceRequest {
                    provider: "stream-src".to_string(),
                    endpoint: "rows".to_string(),
                    params: std::collections::BTreeMap::new(),
                    limits: support::default_limits(),
                    allowed_capabilities: caps,
                },
                projected_columns: Some(vec!["id".to_string(), "score".to_string()]),
            },
            &mut |_| Ok(()),
        )
        .expect_err("tampered rolling digest must fail closed");
    assert!(err.to_string().contains("rolling BLAKE3"));
    Ok(())
}

#[test]
fn chunked_sink_streaming_verifies_rolling_merkle() -> Result<(), Box<dyn std::error::Error>> {
    let b0 = b"ARROW1-sink-b0".to_vec();
    let b1 = b"ARROW1-sink-b1".to_vec();
    let h0 = seaglass_registry_model::process_port_blake3_hex(&b0);
    let h1 = seaglass_registry_model::process_port_blake3_hex(&b1);
    let r0 = seaglass_registry_model::stream_rolling_blake3_step(None, 0, &h0);
    let r1 = seaglass_registry_model::stream_rolling_blake3_step(Some(&r0), 1, &h1);
    let script =
        support::TempScript::new(&mock_chunked_sink_script(SinkRoots { r0: &r0, r1: &r1 }))?;
    let caps = vec![
        seaglass_registry_model::ProviderCapability::SinkWrite,
        seaglass_registry_model::ProviderCapability::ProcessSpawn,
        seaglass_registry_model::ProviderCapability::ChunkedStreaming,
    ];
    let host = seaglass_plugin_host::process_port::ProcessPortHost::from_config(
        persistent_config(&script, caps.clone()),
    )?;
    let schema_hash = seaglass_registry_model::process_port_blake3_hex(b"id:int64");
    let payloads = [(b0, h0, false), (b1, h1, true)];
    let summary = host.sink_stream(
        seaglass_registry_model::SinkStreamRequest {
            provider: "stream-sink".to_string(),
            endpoint: "write".to_string(),
            params: std::collections::BTreeMap::new(),
            limits: support::default_limits(),
            allowed_capabilities: caps,
        },
        &mut |idx| {
            let Ok(i) = usize::try_from(idx) else {
                return Ok(None);
            };
            let Some((bytes, hash, is_final)) = payloads.get(i) else {
                return Ok(None);
            };
            let byte_count = u64::try_from(bytes.len()).map_err(|_| {
                seaglass_registry_model::ProviderDispatchError::provider("payload len exceeds u64")
            })?;
            Ok(Some((
                seaglass_registry_model::DataPlanePayload {
                    format: seaglass_registry_model::DataPlaneFormat::ArrowIpc,
                    bytes: Some(bytes.clone()),
                    artifact_ref: None,
                    row_count: Some(2),
                    byte_count,
                    schema_hash: schema_hash.clone(),
                    data_hash: hash.clone(),
                },
                *is_final,
            )))
        },
    )?;
    assert_eq!(summary.batch_count, 2);
    assert_eq!(summary.expected_input_data_hash, r1);
    assert_eq!(
        summary.receipt.input_data_hash.as_deref(),
        Some(r1.as_str())
    );
    Ok(())
}
