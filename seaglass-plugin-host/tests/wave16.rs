#![cfg(not(target_arch = "wasm32"))]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

mod support;

use seaglass_registry_model::ProviderEndpointStreamHost;

struct TransformStreamSpec<'a> {
    in0: &'a [u8],
    in1: &'a [u8],
    out0: &'a [u8],
    out1: &'a [u8],
    tamper_output_digest: bool,
    drift_schema: bool,
    bad_provenance: bool,
}

fn mock_chunked_transform_script(spec: TransformStreamSpec<'_>) -> String {
    debug_assert!(!spec.in0.is_empty());
    debug_assert!(!spec.out1.is_empty());
    let proto = seaglass_registry_model::PROCESS_PORT_PROTOCOL_VERSION;
    let hi0 = seaglass_registry_model::process_port_blake3_hex(spec.in0);
    let hi1 = seaglass_registry_model::process_port_blake3_hex(spec.in1);
    let ri0 = seaglass_registry_model::stream_rolling_blake3_step(None, 0, &hi0);
    let ri1 = seaglass_registry_model::stream_rolling_blake3_step(Some(&ri0), 1, &hi1);
    let ho0 = seaglass_registry_model::process_port_blake3_hex(spec.out0);
    let ho1 = seaglass_registry_model::process_port_blake3_hex(spec.out1);
    let ro0 = seaglass_registry_model::stream_rolling_blake3_step(None, 0, &ho0);
    let ro1 = if spec.tamper_output_digest {
        "0".repeat(64)
    } else {
        seaglass_registry_model::stream_rolling_blake3_step(Some(&ro0), 1, &ho1)
    };
    let b64_0 = seaglass_registry_model::encode_standard_base64(spec.out0);
    let b64_1 = seaglass_registry_model::encode_standard_base64(spec.out1);
    let len0 = spec.out0.len();
    let len1 = spec.out1.len();
    let schema_hash = seaglass_registry_model::process_port_blake3_hex(b"id:int64,net:float64");
    let params_hash = seaglass_registry_model::process_port_blake3_hex(b"{}");
    let schema0 = r#"{"fields":[{"name":"id","data_type":{"type":"int64"},"nullable":false},{"name":"net","data_type":{"type":"float64"},"nullable":false}]}"#;
    let schema1 = if spec.drift_schema {
        r#"{"fields":[{"name":"id","data_type":{"type":"utf8"},"nullable":false}]}"#
    } else {
        schema0
    };
    let edges = if spec.bad_provenance {
        r#"[{"source_column":"/etc/passwd","target_column":"net","derivation_op":"copy"}]"#
    } else {
        r#"[{"source_column":"gross","target_column":"net","derivation_op":"formula_net","rule_id":"CALC-1"}]"#
    };
    format!(
        r#"while IFS= read -r req; do
case "$req" in
  *'"op":"manifest"'*)
    printf '%s\n' '{{"kind":"manifest","protocol_version":"{proto}","manifest":{{"abi_version":"seaglass.plugin-abi.v1","provider":{{"name":"stream-xform","version":"1.0.0","display_name":"Stream Xform","description":"Chunked transform","adapter":"process","capabilities":["transform_execute","process_spawn","chunked_streaming"]}},"operations":[],"source_endpoints":[],"sink_endpoints":[],"transform_endpoints":[{{"name":"derive","mode":"transform","display_name":"Derive","description":"Derive","parameter_schema":{{"fields":[],"allow_extra":false}},"table_schema":{{"type":"any"}},"capabilities":["transform_execute","process_spawn","chunked_streaming"],"sink_declaration":null}}]}}}}'
    ;;
  *'"op":"invoke_transform_batch"'*'"batch_index":0'*)
    printf '%s\n' '{{"kind":"invoke_transform_batch","protocol_version":"{proto}","batch_index":0,"is_final":false,"rolling_input_data_hash":"{ri0}","rolling_output_data_hash":"{ro0}","output":{{"format":"arrow_ipc","bytes_base64":"{b64_0}","row_count":2,"byte_count":{len0},"schema_hash":"{schema_hash}","data_hash":"{ho0}","batch_index":0,"is_final":false}},"output_schema":{schema0}}}'
    ;;
  *'"op":"invoke_transform_batch"'*'"batch_index":1'*)
    printf '%s\n' '{{"kind":"invoke_transform_batch","protocol_version":"{proto}","batch_index":1,"is_final":true,"rolling_input_data_hash":"{ri1}","rolling_output_data_hash":"{ro1}","output":{{"format":"arrow_ipc","bytes_base64":"{b64_1}","row_count":3,"byte_count":{len1},"schema_hash":"{schema_hash}","data_hash":"{ho1}","batch_index":1,"is_final":true}},"output_schema":{schema1},"receipt":{{"provider":"stream-xform","provider_version":"1.0.0","abi_version":"seaglass.plugin-abi.v1","operation":"derive","mode":"transform_execute","product_kind":null,"artifact_fingerprint":null,"manifest_fingerprint":null,"policy_fingerprint":null,"runtime_budget_identity":null,"adapter_fingerprint":null,"params_hash":"{params_hash}","input_schema_hash":null,"input_data_hash":"{ri1}","plan_hash":null,"runner_hash":null,"output_schema_hash":"{schema_hash}","output_data_hash":"{ro1}","capabilities_used":["transform_execute","process_spawn","chunked_streaming"],"cache_decision":"not_eligible","cache_denial_reason":null,"endpoint_ref":"redacted:StreamXform:derive","credential_ref_hash":null,"idempotency_key":null,"transaction_ref":null,"status":"succeeded","diagnostics":[],"provenance_edges":{edges}}}}}'
    ;;
  *)
    printf '%s\n' '{{"kind":"error","protocol_version":"{proto}","code":"invalid_parameters","message":"unexpected"}}'
    ;;
esac
done"#
    )
}

fn persistent_transform_config(
    script: &support::TempScript,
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
            seaglass_registry_model::ProviderCapability::ChunkedStreaming,
        ],
        handoff_dir: None,
        inline_payload_threshold_bytes: None,
        session_mode: Some(seaglass_registry_model::ProcessPortSessionMode::PersistentNdjson),
        sandbox: None,
        preferred_format: Some(seaglass_registry_model::DataPlaneFormat::ArrowIpc),
        handoff_transport: None,
        executable_blake3: None,
    }
}

fn data_plane_batch(
    raw: &[u8],
    rows: u64,
) -> Result<seaglass_registry_model::DataPlanePayload, std::num::TryFromIntError> {
    let hash = seaglass_registry_model::process_port_blake3_hex(raw);
    let byte_count = u64::try_from(raw.len())?;
    Ok(seaglass_registry_model::DataPlanePayload {
        format: seaglass_registry_model::DataPlaneFormat::ArrowIpc,
        bytes: Some(raw.to_vec()),
        artifact_ref: None,
        row_count: Some(rows),
        byte_count,
        schema_hash: hash.clone(),
        data_hash: hash,
    })
}

fn run_two_batch_transform(
    host: &seaglass_plugin_host::process_port::ProcessPortHost,
    in0: &[u8],
    in1: &[u8],
) -> Result<
    (
        seaglass_registry_model::TransformStreamSummary,
        Vec<seaglass_registry_model::TransformBatch>,
    ),
    Box<dyn std::error::Error>,
> {
    debug_assert!(!in0.is_empty());
    debug_assert!(!in1.is_empty());
    let p0 = data_plane_batch(in0, 2)?;
    let p1 = data_plane_batch(in1, 3)?;
    let mut outputs = Vec::new();
    let summary = host.transform_stream(
        seaglass_registry_model::TransformStreamRequest {
            provider: "stream-xform".to_string(),
            endpoint: "derive".to_string(),
            params: std::collections::BTreeMap::new(),
            limits: support::default_limits(),
            allowed_capabilities: vec![
                seaglass_registry_model::ProviderCapability::TransformExecute,
                seaglass_registry_model::ProviderCapability::ProcessSpawn,
                seaglass_registry_model::ProviderCapability::ChunkedStreaming,
            ],
        },
        &mut |idx| match idx {
            0 => Ok(Some((p0.clone(), false))),
            1 => Ok(Some((p1.clone(), true))),
            _ => Ok(None),
        },
        &mut |batch| {
            outputs.push(batch);
            Ok(())
        },
    )?;
    Ok((summary, outputs))
}

#[test]
fn chunked_transform_batch_verifies_rolling_merkle_and_provenance(
) -> Result<(), Box<dyn std::error::Error>> {
    let in0 = b"ARROW1-in-0";
    let in1 = b"ARROW1-in-1";
    let out0 = b"ARROW1-out-0";
    let out1 = b"ARROW1-out-1";
    let script = support::TempScript::new(&mock_chunked_transform_script(TransformStreamSpec {
        in0,
        in1,
        out0,
        out1,
        tamper_output_digest: false,
        drift_schema: false,
        bad_provenance: false,
    }))?;
    let host = seaglass_plugin_host::process_port::ProcessPortHost::from_config(
        persistent_transform_config(&script),
    )?;
    let (summary, batches) = run_two_batch_transform(&host, in0, in1)?;
    assert_eq!(summary.batch_count, 2);
    assert_eq!(batches.len(), 2);
    assert_eq!(batches[0].output.bytes.as_deref(), Some(&out0[..]));
    assert_eq!(batches[1].output.bytes.as_deref(), Some(&out1[..]));
    assert_eq!(summary.receipt.provenance_edges.len(), 1);
    assert_eq!(summary.receipt.provenance_edges[0].source_column, "gross");
    assert_eq!(summary.receipt.provenance_edges[0].target_column, "net");
    assert_eq!(
        summary.receipt.provenance_edges[0].rule_id.as_deref(),
        Some("CALC-1")
    );
    Ok(())
}

#[test]
fn chunked_transform_batch_rejects_tamper_schema_drift_and_bad_provenance(
) -> Result<(), Box<dyn std::error::Error>> {
    let in0 = b"ARROW1-in-0";
    let in1 = b"ARROW1-in-1";
    let out0 = b"ARROW1-out-0";
    let out1 = b"ARROW1-out-1";
    let cases = [
        (true, false, false),
        (false, true, false),
        (false, false, true),
    ];
    assert_eq!(cases.len(), 3);

    for (tamper_output_digest, drift_schema, bad_provenance) in cases {
        let script =
            support::TempScript::new(&mock_chunked_transform_script(TransformStreamSpec {
                in0,
                in1,
                out0,
                out1,
                tamper_output_digest,
                drift_schema,
                bad_provenance,
            }))?;
        let host = seaglass_plugin_host::process_port::ProcessPortHost::from_config(
            persistent_transform_config(&script),
        )?;
        let result = run_two_batch_transform(&host, in0, in1);
        assert!(
            result.is_err(),
            "expected tamper={tamper_output_digest} drift={drift_schema} bad_prov={bad_provenance} to fail"
        );
    }
    Ok(())
}
