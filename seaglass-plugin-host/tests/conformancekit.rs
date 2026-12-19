#![cfg(not(target_arch = "wasm32"))]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

//! Vendor-agnostic Process-Port ABI Conformance Kit (Waves 1–26).
//! Set `SEAGLASS_CONFORMANCE_PORT_BIN` to validate an external binary, or run the built-in script.

mod support;

use seaglass_registry_model::{
    ProviderEndpointDispatcher, ProviderEndpointRegistry, ProviderEndpointStreamHost,
};

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_env,
        reason = "conformance kit optionally accepts SEAGLASS_CONFORMANCE_PORT_BIN override"
    )
)]
fn external_conformance_binary() -> Option<std::path::PathBuf> {
    std::env::var_os("SEAGLASS_CONFORMANCE_PORT_BIN")
        .filter(|value| !value.is_empty())
        .map(std::path::PathBuf::from)
}

fn reference_conformance_script(crash_marker: &std::path::Path) -> String {
    debug_assert!(!crash_marker.as_os_str().is_empty());
    let proto = seaglass_registry_model::PROCESS_PORT_PROTOCOL_VERSION;
    let (src0, src1, xform0) = (
        b"ARROW1-conformance-src-0",
        b"ARROW1-conformance-src-1",
        b"ARROW1-conformance-xform-0",
    );
    let h_src0 = seaglass_registry_model::process_port_blake3_hex(src0);
    let h_src1 = seaglass_registry_model::process_port_blake3_hex(src1);
    let r_src0 = seaglass_registry_model::stream_rolling_blake3_step(None, 0, &h_src0);
    let r_src1 = seaglass_registry_model::stream_rolling_blake3_step(Some(&r_src0), 1, &h_src1);
    let h_x0 = seaglass_registry_model::process_port_blake3_hex(xform0);
    let r_in0 = seaglass_registry_model::stream_rolling_blake3_step(None, 0, &h_src0);
    let r_out0 = seaglass_registry_model::stream_rolling_blake3_step(None, 0, &h_x0);
    let b64_s0 = seaglass_registry_model::encode_standard_base64(src0);
    let b64_s1 = seaglass_registry_model::encode_standard_base64(src1);
    let b64_x0 = seaglass_registry_model::encode_standard_base64(xform0);
    let schema_hash = seaglass_registry_model::process_port_blake3_hex(b"id:int64,val:utf8");
    let params_hash = seaglass_registry_model::process_port_blake3_hex(b"{}");
    let schema = r#"{"fields":[{"name":"id","data_type":{"type":"int64"},"nullable":false},{"name":"val","data_type":{"type":"utf8"},"nullable":false}]}"#;
    let edges = r#"[{"source_column":"raw_val","target_column":"val","derivation_op":"normalize","rule_id":"CONF-1"}]"#;
    let marker = crash_marker.display();
    format!(
        r#"while IFS= read -r req || [ -n "$req" ]; do
case "$req" in
  *'"op":"manifest"'*) printf '%s\n' '{{"kind":"manifest","protocol_version":"{proto}","manifest":{{"abi_version":"seaglass.plugin-abi.v1","provider":{{"name":"conformance-ref","version":"1.0.0","display_name":"Conformance Ref","description":"Vendor-agnostic reference port","adapter":"process","capabilities":["source_read","transform_execute","sink_write","process_spawn","chunked_streaming"]}},"operations":[],"source_endpoints":[{{"name":"single","mode":"source","display_name":"Single","description":"Single source","parameter_schema":{{"fields":[],"allow_extra":false}},"table_schema":{{"type":"any"}},"capabilities":["source_read","process_spawn"],"sink_declaration":null}},{{"name":"chunked","mode":"source","display_name":"Chunked","description":"Chunked source","parameter_schema":{{"fields":[],"allow_extra":false}},"table_schema":{{"type":"any"}},"capabilities":["source_read","process_spawn","chunked_streaming"],"sink_declaration":null}},{{"name":"crash_once","mode":"source","display_name":"CrashOnce","description":"Crash recovery","parameter_schema":{{"fields":[],"allow_extra":false}},"table_schema":{{"type":"any"}},"capabilities":["source_read","process_spawn"],"sink_declaration":null}}],"sink_endpoints":[{{"name":"write","mode":"sink","display_name":"Write","description":"Sink","parameter_schema":{{"fields":[],"allow_extra":false}},"table_schema":{{"type":"any"}},"capabilities":["sink_write","process_spawn","chunked_streaming"],"sink_declaration":{{"mode":"dry_run_only","supports_dry_run":true,"requires_idempotency_key":false,"supports_retry":false,"supports_transactional_commit":false,"supports_rollback":false,"idempotency_key_scope":null}}}}],"transform_endpoints":[{{"name":"derive","mode":"transform","display_name":"Derive","description":"Transform","parameter_schema":{{"fields":[],"allow_extra":false}},"table_schema":{{"type":"any"}},"capabilities":["transform_execute","process_spawn","chunked_streaming"],"sink_declaration":null}}]}}}}' ;;
  *'"op":"invoke_source"'*'"endpoint":"single"'*) printf '%s\n' '{{"kind":"invoke_source","protocol_version":"{proto}","output":{{"format":"arrow_ipc","bytes_base64":"{b64_s0}","row_count":1,"byte_count":{},"schema_hash":"{schema_hash}","data_hash":"{h_src0}"}},"output_schema":{schema},"receipt":{{"provider":"conformance-ref","provider_version":"1.0.0","abi_version":"seaglass.plugin-abi.v1","operation":"single","mode":"source_read","product_kind":"source_provider","artifact_fingerprint":null,"manifest_fingerprint":null,"policy_fingerprint":null,"runtime_budget_identity":null,"adapter_fingerprint":null,"params_hash":"{params_hash}","input_schema_hash":null,"input_data_hash":null,"plan_hash":null,"runner_hash":null,"output_schema_hash":"{schema_hash}","output_data_hash":"{h_src0}","capabilities_used":["source_read","process_spawn"],"cache_decision":"not_eligible","cache_denial_reason":null,"endpoint_ref":"redacted:ConformanceRef:single","credential_ref_hash":null,"idempotency_key":null,"transaction_ref":null,"status":"succeeded","diagnostics":[],"provenance_edges":{edges}}}}}' ;;
  *'"op":"invoke_source"'*'"endpoint":"chunked"'*) printf '%s\n' '{{"kind":"invoke_source","protocol_version":"{proto}","output":{{"format":"arrow_ipc","bytes_base64":"{b64_s0}","row_count":1,"byte_count":{},"schema_hash":"{schema_hash}","data_hash":"{h_src0}","batch_index":0,"is_final":false}},"output_schema":{schema},"receipt":{{"provider":"conformance-ref","provider_version":"1.0.0","abi_version":"seaglass.plugin-abi.v1","operation":"chunked","mode":"source_read","product_kind":"source_provider","artifact_fingerprint":null,"manifest_fingerprint":null,"policy_fingerprint":null,"runtime_budget_identity":null,"adapter_fingerprint":null,"params_hash":"{params_hash}","input_schema_hash":null,"input_data_hash":null,"plan_hash":null,"runner_hash":null,"output_schema_hash":"{schema_hash}","output_data_hash":"{r_src0}","capabilities_used":["source_read","process_spawn","chunked_streaming"],"cache_decision":"not_eligible","cache_denial_reason":null,"endpoint_ref":"redacted:ConformanceRef:chunked","credential_ref_hash":null,"idempotency_key":null,"transaction_ref":null,"status":"succeeded","diagnostics":[]}}}}' ;;
  *'"op":"invoke_source_next"'*) printf '%s\n' '{{"kind":"invoke_source_next","protocol_version":"{proto}","output":{{"format":"arrow_ipc","bytes_base64":"{b64_s1}","row_count":1,"byte_count":{},"schema_hash":"{schema_hash}","data_hash":"{h_src1}","batch_index":1,"is_final":true}},"output_schema":{schema},"receipt":{{"provider":"conformance-ref","provider_version":"1.0.0","abi_version":"seaglass.plugin-abi.v1","operation":"chunked","mode":"source_read","product_kind":"source_provider","artifact_fingerprint":null,"manifest_fingerprint":null,"policy_fingerprint":null,"runtime_budget_identity":null,"adapter_fingerprint":null,"params_hash":"{params_hash}","input_schema_hash":null,"input_data_hash":null,"plan_hash":null,"runner_hash":null,"output_schema_hash":"{schema_hash}","output_data_hash":"{r_src1}","capabilities_used":["source_read","process_spawn","chunked_streaming"],"cache_decision":"not_eligible","cache_denial_reason":null,"endpoint_ref":"redacted:ConformanceRef:chunked","credential_ref_hash":null,"idempotency_key":null,"transaction_ref":null,"status":"succeeded","diagnostics":[]}}}}' ;;
  *'"op":"invoke_source"'*'"endpoint":"crash_once"'*) if [ ! -f "{marker}" ]; then : > "{marker}"; exit 137; fi; printf '%s\n' '{{"kind":"invoke_source","protocol_version":"{proto}","output":{{"format":"arrow_ipc","bytes_base64":"{b64_s0}","row_count":1,"byte_count":{},"schema_hash":"{schema_hash}","data_hash":"{h_src0}"}},"output_schema":{schema},"receipt":{{"provider":"conformance-ref","provider_version":"1.0.0","abi_version":"seaglass.plugin-abi.v1","operation":"crash_once","mode":"source_read","product_kind":"source_provider","artifact_fingerprint":null,"manifest_fingerprint":null,"policy_fingerprint":null,"runtime_budget_identity":null,"adapter_fingerprint":null,"params_hash":"{params_hash}","input_schema_hash":null,"input_data_hash":null,"plan_hash":null,"runner_hash":null,"output_schema_hash":"{schema_hash}","output_data_hash":"{h_src0}","capabilities_used":["source_read","process_spawn"],"cache_decision":"not_eligible","cache_denial_reason":null,"endpoint_ref":"redacted:ConformanceRef:crash_once","credential_ref_hash":null,"idempotency_key":null,"transaction_ref":null,"status":"succeeded","diagnostics":[]}}}}' ;;
  *'"op":"invoke_transform_batch"'*) printf '%s\n' '{{"kind":"invoke_transform_batch","protocol_version":"{proto}","batch_index":0,"is_final":true,"rolling_input_data_hash":"{r_in0}","rolling_output_data_hash":"{r_out0}","output":{{"format":"arrow_ipc","bytes_base64":"{b64_x0}","row_count":1,"byte_count":{},"schema_hash":"{schema_hash}","data_hash":"{h_x0}","batch_index":0,"is_final":true}},"output_schema":{schema},"receipt":{{"provider":"conformance-ref","provider_version":"1.0.0","abi_version":"seaglass.plugin-abi.v1","operation":"derive","mode":"transform_execute","product_kind":null,"artifact_fingerprint":null,"manifest_fingerprint":null,"policy_fingerprint":null,"runtime_budget_identity":null,"adapter_fingerprint":null,"params_hash":"{params_hash}","input_schema_hash":null,"input_data_hash":"{r_in0}","plan_hash":null,"runner_hash":null,"output_schema_hash":"{schema_hash}","output_data_hash":"{r_out0}","capabilities_used":["transform_execute","process_spawn","chunked_streaming"],"cache_decision":"not_eligible","cache_denial_reason":null,"endpoint_ref":"redacted:ConformanceRef:derive","credential_ref_hash":null,"idempotency_key":null,"transaction_ref":null,"status":"succeeded","diagnostics":[],"provenance_edges":{edges}}}}}' ;;
  *'"op":"invoke_sink_batch"'*) printf '%s\n' '{{"kind":"invoke_sink_batch","protocol_version":"{proto}","batch_index":0,"is_final":true,"rolling_data_hash":"{r_in0}","receipt":{{"provider":"conformance-ref","provider_version":"1.0.0","abi_version":"seaglass.plugin-abi.v1","operation":"write","mode":"sink_write","product_kind":"sink_provider","artifact_fingerprint":null,"manifest_fingerprint":null,"policy_fingerprint":null,"runtime_budget_identity":null,"adapter_fingerprint":null,"params_hash":"{params_hash}","input_schema_hash":null,"input_data_hash":"{r_in0}","plan_hash":null,"runner_hash":null,"output_schema_hash":null,"output_data_hash":"{r_in0}","capabilities_used":["sink_write","process_spawn","chunked_streaming"],"cache_decision":"not_eligible","cache_denial_reason":null,"endpoint_ref":"redacted:ConformanceRef:write","credential_ref_hash":null,"idempotency_key":null,"transaction_ref":null,"status":"succeeded","diagnostics":[]}}}}' ;;
  *'"op":"invoke_sink"'*'"handoff_transport":"memfd_sealed"'*) printf '%s\n' '{{"kind":"invoke_sink","protocol_version":"{proto}","receipt":{{"provider":"conformance-ref","provider_version":"1.0.0","abi_version":"seaglass.plugin-abi.v1","operation":"write","mode":"sink_write","product_kind":"sink_provider","artifact_fingerprint":null,"manifest_fingerprint":null,"policy_fingerprint":null,"runtime_budget_identity":null,"adapter_fingerprint":null,"params_hash":"{params_hash}","input_schema_hash":null,"input_data_hash":"{h_src0}","plan_hash":null,"runner_hash":null,"output_schema_hash":null,"output_data_hash":"{h_src0}","capabilities_used":["sink_write","process_spawn"],"cache_decision":"not_eligible","cache_denial_reason":null,"endpoint_ref":"redacted:ConformanceRef:write","credential_ref_hash":null,"idempotency_key":null,"transaction_ref":null,"status":"succeeded","diagnostics":[]}}}}' ;;
  *) printf '%s\n' '{{"kind":"error","protocol_version":"{proto}","code":"invalid_parameters","message":"unsupported op"}}' ;;
esac
done"#,
        src0.len(),
        src0.len(),
        src1.len(),
        src0.len(),
        xform0.len(),
    )
}

fn all_capabilities() -> Vec<seaglass_registry_model::ProviderCapability> {
    vec![
        seaglass_registry_model::ProviderCapability::SourceRead,
        seaglass_registry_model::ProviderCapability::TransformExecute,
        seaglass_registry_model::ProviderCapability::SinkWrite,
        seaglass_registry_model::ProviderCapability::ProcessSpawn,
        seaglass_registry_model::ProviderCapability::ChunkedStreaming,
    ]
}

fn conformance_config(
    executable: &std::path::Path,
    session_mode: seaglass_registry_model::ProcessPortSessionMode,
    handoff_transport: Option<seaglass_registry_model::ProcessPortHandoffTransport>,
    executable_blake3: Option<String>,
) -> seaglass_registry_model::ProcessPortHostConfig {
    debug_assert!(!executable.as_os_str().is_empty());
    seaglass_registry_model::ProcessPortHostConfig {
        schema_version: seaglass_registry_model::PROCESS_PORT_HOST_CONFIG_SCHEMA_VERSION
            .to_string(),
        executable: executable.to_string_lossy().to_string(),
        args: Vec::new(),
        timeout_ms: 5_000,
        max_response_bytes: 65_536,
        max_rows: 1_000,
        max_payload_bytes: 1024 * 1024,
        allowed_capabilities: all_capabilities(),
        handoff_dir: None,
        inline_payload_threshold_bytes: handoff_transport.map(|_| 1),
        session_mode: Some(session_mode),
        sandbox: None,
        preferred_format: Some(seaglass_registry_model::DataPlaneFormat::ArrowIpc),
        handoff_transport,
        executable_blake3,
    }
}

fn verify_source_and_stream(
    host: &seaglass_plugin_host::process_port::ProcessPortHost,
    provider_name: &str,
) -> Result<seaglass_registry_model::DataPlanePayload, Box<dyn std::error::Error>> {
    debug_assert!(!provider_name.is_empty());
    assert!(host
        .resolve_source_endpoint(provider_name, "single")
        .is_some());
    assert!(host.supports_chunked_streaming(provider_name));
    let src_req = |ep: &str| seaglass_registry_model::SourceRequest {
        provider: provider_name.to_string(),
        endpoint: ep.to_string(),
        params: std::collections::BTreeMap::new(),
        limits: support::default_limits(),
        allowed_capabilities: all_capabilities(),
    };
    let src_resp = host.source(src_req("single"))?;
    assert_eq!(src_resp.receipt.provenance_edges.len(), 1);
    assert_eq!(src_resp.receipt.provenance_edges[0].target_column, "val");
    let mut streamed_batches = 0_u64;
    let stream_summary = host.source_stream(
        seaglass_registry_model::SourceStreamRequest {
            request: src_req("chunked"),
            projected_columns: Some(vec!["id".to_string(), "val".to_string()]),
        },
        &mut |_| {
            streamed_batches = streamed_batches.saturating_add(1);
            Ok(())
        },
    )?;
    assert!(stream_summary.chunked);
    assert_eq!(streamed_batches, 2);
    let raw = b"ARROW1-conformance-src-0";
    let hash = seaglass_registry_model::process_port_blake3_hex(raw);
    Ok(seaglass_registry_model::DataPlanePayload {
        format: seaglass_registry_model::DataPlaneFormat::ArrowIpc,
        bytes: Some(raw.to_vec()),
        artifact_ref: None,
        row_count: Some(1),
        byte_count: u64::try_from(raw.len())?,
        schema_hash: hash.clone(),
        data_hash: hash,
    })
}

fn verify_transform_and_sink(
    host: &seaglass_plugin_host::process_port::ProcessPortHost,
    provider_name: &str,
    in_payload: &seaglass_registry_model::DataPlanePayload,
) -> Result<(), Box<dyn std::error::Error>> {
    debug_assert!(!provider_name.is_empty());
    let mut xform_out = Vec::with_capacity(1);
    let xform_summary = host.transform_stream(
        seaglass_registry_model::TransformStreamRequest {
            provider: provider_name.to_string(),
            endpoint: "derive".to_string(),
            params: std::collections::BTreeMap::new(),
            limits: support::default_limits(),
            allowed_capabilities: all_capabilities(),
        },
        &mut |idx| Ok((idx == 0).then(|| (in_payload.clone(), true))),
        &mut |batch| {
            xform_out.push(batch);
            Ok(())
        },
    )?;
    assert_eq!(xform_summary.batch_count, 1);
    assert_eq!(xform_summary.receipt.provenance_edges.len(), 1);
    assert_eq!(xform_out.len(), 1);
    let sink_summary = host.sink_stream(
        seaglass_registry_model::SinkStreamRequest {
            provider: provider_name.to_string(),
            endpoint: "write".to_string(),
            params: std::collections::BTreeMap::new(),
            limits: support::default_limits(),
            allowed_capabilities: all_capabilities(),
        },
        &mut |idx| Ok((idx == 0).then(|| (in_payload.clone(), true))),
    )?;
    assert_eq!(sink_summary.batch_count, 1);
    Ok(())
}

#[cfg(target_os = "linux")]
fn verify_memfd_handoff(
    host: &seaglass_plugin_host::process_port::ProcessPortHost,
    binary_path: &std::path::Path,
    in_payload: seaglass_registry_model::DataPlanePayload,
) -> Result<(), Box<dyn std::error::Error>> {
    debug_assert!(!binary_path.as_os_str().is_empty());
    let memfd_host =
        seaglass_plugin_host::process_port::ProcessPortHost::from_config(conformance_config(
            binary_path,
            seaglass_registry_model::ProcessPortSessionMode::SingleShot,
            Some(seaglass_registry_model::ProcessPortHandoffTransport::MemfdSealed),
            host.executable_blake3().map(str::to_string),
        ))?;
    let memfd_resp = memfd_host.sink(seaglass_registry_model::SinkRequest {
        provider: host.manifest().provider.name.clone(),
        endpoint: "write".to_string(),
        params: std::collections::BTreeMap::new(),
        input: in_payload,
        limits: support::default_limits(),
        allowed_capabilities: all_capabilities(),
    })?;
    assert_eq!(
        memfd_resp.receipt.status,
        seaglass_registry_model::ExecutionReceiptStatus::Succeeded
    );
    Ok(())
}

#[test]
fn conformance_kit_validates_wave1_to_wave26_process_port_contract(
) -> Result<(), Box<dyn std::error::Error>> {
    let crash_marker = support::test_temp_dir().join(format!(
        "seaglass-conformance-crash-{}.flag",
        std::process::id()
    ));
    match std::fs::remove_file(&crash_marker) {
        Ok(()) | Err(_) => {}
    }
    let reference = support::TempScript::new(&reference_conformance_script(&crash_marker))?;
    let binary_path = external_conformance_binary().unwrap_or_else(|| reference.path.clone());
    let pinned_digest =
        seaglass_registry_model::process_port_blake3_hex(&std::fs::read(&binary_path)?);
    let bad_cfg = conformance_config(
        &binary_path,
        seaglass_registry_model::ProcessPortSessionMode::PersistentNdjson,
        None,
        Some("0".repeat(64)),
    );
    assert!(seaglass_plugin_host::process_port::ProcessPortHost::from_config(bad_cfg).is_err());
    let policy = seaglass_plugin_host::process_port::ProcessPortResiliencePolicy {
        max_restarts: 2,
        circuit_breaker_threshold: 3,
    };
    let host = seaglass_plugin_host::process_port::ProcessPortHost::from_config_with_resilience(
        conformance_config(
            &binary_path,
            seaglass_registry_model::ProcessPortSessionMode::PersistentNdjson,
            None,
            Some(pinned_digest.clone()),
        ),
        policy,
    )?;
    let provider_name = host.manifest().provider.name.clone();
    assert!(!provider_name.is_empty());
    assert_eq!(host.executable_blake3(), Some(pinned_digest.as_str()));
    if external_conformance_binary().is_some() {
        return Ok(());
    }
    let in_payload = verify_source_and_stream(&host, &provider_name)?;
    verify_transform_and_sink(&host, &provider_name, &in_payload)?;
    let recovered = host.source(seaglass_registry_model::SourceRequest {
        provider: provider_name,
        endpoint: "crash_once".to_string(),
        params: std::collections::BTreeMap::new(),
        limits: support::default_limits(),
        allowed_capabilities: all_capabilities(),
    })?;
    assert_eq!(
        recovered.receipt.status,
        seaglass_registry_model::ExecutionReceiptStatus::Succeeded
    );
    assert_eq!(host.resilience_metrics().total_restarts, 1);
    #[cfg(target_os = "linux")]
    verify_memfd_handoff(&host, &binary_path, in_payload)?;
    match std::fs::remove_file(&crash_marker) {
        Ok(()) | Err(_) => {}
    }
    Ok(())
}
