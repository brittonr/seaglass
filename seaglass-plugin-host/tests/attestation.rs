#![cfg(not(target_arch = "wasm32"))]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

mod support;

use seaglass_registry_model::ProviderEndpointDispatcher;

fn mock_attested_source_script(marker: &str) -> String {
    debug_assert!(!marker.is_empty());
    let proto = seaglass_registry_model::PROCESS_PORT_PROTOCOL_VERSION;
    let payload = marker.as_bytes();
    let digest = seaglass_registry_model::process_port_blake3_hex(payload);
    let b64 = seaglass_registry_model::encode_standard_base64(payload);
    let len = payload.len();
    let params_hash = seaglass_registry_model::process_port_blake3_hex(b"{}");
    format!(
        r#"while IFS= read -r req || [ -n "$req" ]; do
case "$req" in
  *'"op":"manifest"'*)
    printf '%s\n' '{{"kind":"manifest","protocol_version":"{proto}","manifest":{{"abi_version":"seaglass.plugin-abi.v1","provider":{{"name":"pinned-src","version":"1.0.0","display_name":"Pinned Src","description":"Pinned source","adapter":"process","capabilities":["source_read","process_spawn"]}},"operations":[],"source_endpoints":[{{"name":"rows","mode":"source","display_name":"Rows","description":"Rows","parameter_schema":{{"fields":[],"allow_extra":false}},"table_schema":{{"type":"any"}},"capabilities":["source_read","process_spawn"],"sink_declaration":null}}],"sink_endpoints":[]}}}}'
    ;;
  *'"op":"invoke_source"'*)
    printf '%s\n' '{{"kind":"invoke_source","protocol_version":"{proto}","output":{{"format":"arrow_ipc","bytes_base64":"{b64}","row_count":1,"byte_count":{len},"schema_hash":"{digest}","data_hash":"{digest}"}},"output_schema":{{"fields":[{{"name":"id","data_type":{{"type":"int64"}},"nullable":false}}]}},"receipt":{{"provider":"pinned-src","provider_version":"1.0.0","abi_version":"seaglass.plugin-abi.v1","operation":"rows","mode":"source_read","product_kind":"source_provider","artifact_fingerprint":null,"manifest_fingerprint":null,"policy_fingerprint":null,"runtime_budget_identity":null,"adapter_fingerprint":null,"params_hash":"{params_hash}","input_schema_hash":null,"input_data_hash":null,"plan_hash":null,"runner_hash":null,"output_schema_hash":"{digest}","output_data_hash":"{digest}","capabilities_used":["source_read","process_spawn"],"cache_decision":"not_eligible","cache_denial_reason":null,"endpoint_ref":"redacted:PinnedSrc:rows","credential_ref_hash":null,"idempotency_key":null,"transaction_ref":null,"status":"succeeded","diagnostics":[]}}}}'
    ;;
  *)
    printf '%s\n' '{{"kind":"error","protocol_version":"{proto}","code":"invalid_parameters","message":"unexpected"}}'
    ;;
esac
done"#
    )
}

fn attested_config(
    script: &support::TempScript,
    mode: seaglass_registry_model::ProcessPortSessionMode,
    pin: Option<String>,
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
            seaglass_registry_model::ProviderCapability::SourceRead,
            seaglass_registry_model::ProviderCapability::ProcessSpawn,
        ],
        handoff_dir: None,
        inline_payload_threshold_bytes: None,
        session_mode: Some(mode),
        sandbox: None,
        preferred_format: Some(seaglass_registry_model::DataPlaneFormat::ArrowIpc),
        handoff_transport: None,
        executable_blake3: pin,
    }
}

fn source_request() -> seaglass_registry_model::SourceRequest {
    seaglass_registry_model::SourceRequest {
        provider: "pinned-src".to_string(),
        endpoint: "rows".to_string(),
        params: std::collections::BTreeMap::new(),
        limits: support::default_limits(),
        allowed_capabilities: vec![
            seaglass_registry_model::ProviderCapability::SourceRead,
            seaglass_registry_model::ProviderCapability::ProcessSpawn,
        ],
    }
}

#[test]
fn executable_blake3_allows_pinned_spawn_and_rejects_tampered_binary(
) -> Result<(), Box<dyn std::error::Error>> {
    let script = support::TempScript::new(&mock_attested_source_script("ARROW1-attested"))?;
    let mut file = std::fs::File::open(&script.path)?;
    let expected_digest = seaglass_registry_model::process_port_blake3_reader(&mut file)?;

    for mode in [
        seaglass_registry_model::ProcessPortSessionMode::SingleShot,
        seaglass_registry_model::ProcessPortSessionMode::PersistentNdjson,
    ] {
        let host = seaglass_plugin_host::process_port::ProcessPortHost::from_config(
            attested_config(&script, mode, Some(expected_digest.clone())),
        )?;
        assert_eq!(host.executable_blake3(), Some(expected_digest.as_str()));
        let resp = host.source(source_request())?;
        assert_eq!(resp.output.bytes.as_deref(), Some(&b"ARROW1-attested"[..]));

        let wrong_digest = "0".repeat(64);
        assert_ne!(wrong_digest, expected_digest);
        let err = seaglass_plugin_host::process_port::ProcessPortHost::from_config(
            attested_config(&script, mode, Some(wrong_digest)),
        )
        .err()
        .ok_or("expected wrong executable_blake3 pin to fail closed")?;
        assert!(
            err.to_string().contains("BLAKE3 digest mismatch"),
            "unexpected error: {err}"
        );
    }

    // Tamper the script on disk after single-shot handshake and verify subsequent spawn fails closed.
    let single_host =
        seaglass_plugin_host::process_port::ProcessPortHost::from_config(attested_config(
            &script,
            seaglass_registry_model::ProcessPortSessionMode::SingleShot,
            Some(expected_digest),
        ))?;
    let mut tampered = std::fs::read(&script.path)?;
    tampered.extend_from_slice(b"\n# tampered\n");
    std::fs::write(&script.path, tampered)?;
    let tamper_err = single_host
        .source(source_request())
        .err()
        .ok_or("expected post-handshake binary tampering to fail closed")?;
    assert!(
        tamper_err.to_string().contains("BLAKE3 digest mismatch"),
        "unexpected tamper error: {tamper_err}"
    );
    Ok(())
}
