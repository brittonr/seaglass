#![cfg(all(unix, not(target_arch = "wasm32")))]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

#[path = "support/dir.rs"]
mod dir;
mod support;

use std::os::unix::fs::PermissionsExt;

use seaglass_registry_model::ProviderEndpointDispatcher;

struct PersistentHandoffSpec<'a> {
    counter_path: &'a std::path::Path,
    seen_path: &'a std::path::Path,
    seen_body: &'a std::path::Path,
    input_hash: &'a str,
    output_hash: &'a str,
    params_hash: &'a str,
}

fn spawn_count(counter_path: &std::path::Path) -> usize {
    std::fs::read_to_string(counter_path)
        .unwrap_or_default()
        .lines()
        .count()
}

fn mock_persistent_handoff_sink_script(spec: PersistentHandoffSpec<'_>) -> String {
    format!(
        r#"printf 'spawn\n' >> "{counter}"
while IFS= read -r req || [ -n "$req" ]; do
  case "$req" in
    *'"op":"manifest"'*)
      printf '%s\n' '{{"kind":"manifest","protocol_version":"{proto}","manifest":{{"abi_version":"seaglass.plugin-abi.v1","provider":{{"name":"mock-validator","version":"0.1.0","display_name":"Mock Validator","description":"Persistent handoff sink","adapter":"process","capabilities":["sink_write","process_spawn"]}},"operations":[],"source_endpoints":[],"sink_endpoints":[{{"name":"dry_run","mode":"sink","display_name":"Dry Run","description":"Validate","parameter_schema":{{"fields":[{{"name":"as_of","value_type":{{"type":"string"}},"required":true,"description":"Date","default_value":null}}],"allow_extra":false}},"table_schema":{{"type":"any"}},"capabilities":["sink_write","process_spawn"],"sink_declaration":{{"mode":"dry_run_only","supports_dry_run":true,"requires_idempotency_key":false,"supports_retry":false,"supports_transactional_commit":false,"supports_rollback":false,"idempotency_key_scope":null}}}}]}}}}'
      ;;
    *'"op":"invoke_sink"'*)
      case "$req" in
        *'"bytes_base64"'*)
          printf '%s\n' '{{"kind":"error","protocol_version":"{proto}","code":"invalid_parameters","message":"expected artifact_ref"}}'
          continue
          ;;
      esac
      after_ref="${{req#*\"artifact_ref\":\"}}"
      ref_path="${{after_ref%%\"*}}"
      printf '%s' "$ref_path" > "{seen_path}"
      IFS= read -r content < "$ref_path"
      printf '%s' "$content" > "{seen_body}"
      printf '%s\n' '{{"kind":"invoke_sink","protocol_version":"{proto}","receipt":{{"provider":"mock-validator","provider_version":"0.1.0","abi_version":"seaglass.plugin-abi.v1","operation":"dry_run","mode":"sink_write","product_kind":"sink_provider","artifact_fingerprint":null,"manifest_fingerprint":null,"policy_fingerprint":null,"runtime_budget_identity":null,"adapter_fingerprint":null,"params_hash":"{params_hash}","input_schema_hash":null,"input_data_hash":"{input_hash}","plan_hash":null,"runner_hash":null,"output_schema_hash":null,"output_data_hash":"{output_hash}","capabilities_used":["sink_write","process_spawn"],"cache_decision":"not_eligible","cache_denial_reason":"authority_bearing_capability_requires_explicit_policy","endpoint_ref":"redacted:MockValidator:verdict","credential_ref_hash":null,"idempotency_key":null,"transaction_ref":null,"status":"succeeded","diagnostics":[]}}}}'
      ;;
  esac
done"#,
        counter = spec.counter_path.display(),
        proto = seaglass_registry_model::PROCESS_PORT_PROTOCOL_VERSION,
        seen_path = spec.seen_path.display(),
        seen_body = spec.seen_body.display(),
        params_hash = spec.params_hash,
        input_hash = spec.input_hash,
        output_hash = spec.output_hash,
    )
}

fn persistent_sink_handoff_config(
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
            seaglass_registry_model::ProviderCapability::SinkWrite,
            seaglass_registry_model::ProviderCapability::ProcessSpawn,
        ],
        handoff_dir: None,
        inline_payload_threshold_bytes: Some(0),
        session_mode: Some(seaglass_registry_model::ProcessPortSessionMode::PersistentNdjson),
        sandbox: None,
        preferred_format: None,
        handoff_transport: None,
        executable_blake3: None,
    }
}

#[test]
fn persistent_ndjson_supports_0600_blake3_outbound_sink_handoff(
) -> Result<(), Box<dyn std::error::Error>> {
    let payload_bytes = b"PAR1-persistent-handoff-bytes".to_vec();
    let input_hash = seaglass_registry_model::process_port_blake3_hex(&payload_bytes);
    let output_hash =
        seaglass_registry_model::process_port_blake3_hex(b"persistent-handoff-verdict");
    let params_hash = seaglass_registry_model::process_port_blake3_hex(
        br#"{"as_of":{"type":"string","value":"2026-08-15"}}"#,
    );
    let dir = dir::TempDir0700::new("handoff-out")?;
    let sink_counter = dir.path.join("sink-handoff.count");
    let seen_path_file = dir.path.join("seen-ref.txt");
    let seen_body_file = dir.path.join("seen-body.txt");

    let sink_script = support::TempScript::new(&mock_persistent_handoff_sink_script(
        PersistentHandoffSpec {
            counter_path: &sink_counter,
            seen_path: &seen_path_file,
            seen_body: &seen_body_file,
            input_hash: &input_hash,
            output_hash: &output_hash,
            params_hash: &params_hash,
        },
    ))?;
    let host = seaglass_plugin_host::process_port::ProcessPortHost::from_config(
        persistent_sink_handoff_config(&sink_script),
    )?;

    let mut params = std::collections::BTreeMap::new();
    params.insert(
        "as_of".to_string(),
        seaglass_registry_model::AbiValue::String("2026-08-15".to_string()),
    );
    let resp = host.sink(seaglass_registry_model::SinkRequest {
        provider: "mock-validator".to_string(),
        endpoint: "dry_run".to_string(),
        params,
        input: seaglass_registry_model::DataPlanePayload {
            format: seaglass_registry_model::DataPlaneFormat::Parquet,
            bytes: Some(payload_bytes.clone()),
            artifact_ref: None,
            row_count: Some(1),
            byte_count: u64::try_from(payload_bytes.len())?,
            schema_hash: seaglass_registry_model::process_port_blake3_hex(b"schema"),
            data_hash: input_hash,
        },
        limits: support::default_limits(),
        allowed_capabilities: vec![
            seaglass_registry_model::ProviderCapability::SinkWrite,
            seaglass_registry_model::ProviderCapability::ProcessSpawn,
        ],
    })?;
    assert_eq!(
        resp.receipt.output_data_hash.as_deref(),
        Some(output_hash.as_str())
    );
    assert_eq!(spawn_count(&sink_counter), 1);

    let observed_ref = std::fs::read_to_string(&seen_path_file)?;
    let observed_body = std::fs::read(&seen_body_file)?;
    assert_eq!(observed_body, payload_bytes);
    let observed_path = std::path::PathBuf::from(&observed_ref);
    assert!(!observed_path.exists());
    assert!(!observed_path.parent().ok_or("missing parent")?.exists());
    Ok(())
}

#[test]
fn persistent_ndjson_supports_0600_blake3_inbound_source_handoff(
) -> Result<(), Box<dyn std::error::Error>> {
    let payload_bytes = b"PAR1-persistent-handoff-bytes".to_vec();
    let input_hash = seaglass_registry_model::process_port_blake3_hex(&payload_bytes);
    let dir = dir::TempDir0700::new("handoff-in-meta")?;
    let inbound_dir = dir::TempDir0700::new("src-handoff")?;
    let inbound_file = inbound_dir.path.join("rows.parquet");
    std::fs::write(&inbound_file, &payload_bytes)?;
    std::fs::set_permissions(&inbound_file, std::fs::Permissions::from_mode(0o600))?;

    let src_counter = dir.path.join("src-handoff.count");
    let src_script_body = format!(
        r#"printf 'spawn\n' >> "{counter}"
while IFS= read -r req || [ -n "$req" ]; do
  case "$req" in
    *'"op":"manifest"'*)
      printf '%s\n' '{{"kind":"manifest","protocol_version":"{proto}","manifest":{{"abi_version":"seaglass.plugin-abi.v1","provider":{{"name":"mock-source","version":"0.1.0","display_name":"Mock Source","description":"Persistent handoff source","adapter":"process","capabilities":["source_read","process_spawn"]}},"operations":[],"source_endpoints":[{{"name":"read_rows","mode":"source","display_name":"Read Rows","description":"Read","parameter_schema":{{"fields":[],"allow_extra":false}},"table_schema":{{"type":"any"}},"capabilities":["source_read","process_spawn"],"sink_declaration":null}}],"sink_endpoints":[]}}}}'
      ;;
    *'"op":"invoke_source"'*)
      printf '%s\n' '{{"kind":"invoke_source","protocol_version":"{proto}","output":{{"format":"parquet","artifact_ref":"{artifact_ref}","row_count":1,"byte_count":{byte_count},"schema_hash":"{schema_hash}","data_hash":"{data_hash}"}},"output_schema":{{"fields":[{{"name":"id","data_type":{{"type":"int64"}},"nullable":false}}]}},"receipt":{{"provider":"mock-source","provider_version":"0.1.0","abi_version":"seaglass.plugin-abi.v1","operation":"read_rows","mode":"source_read","product_kind":"source_provider","artifact_fingerprint":null,"manifest_fingerprint":null,"policy_fingerprint":null,"runtime_budget_identity":null,"adapter_fingerprint":null,"params_hash":"{params_hash}","input_schema_hash":null,"input_data_hash":null,"plan_hash":null,"runner_hash":null,"output_schema_hash":"{schema_hash}","output_data_hash":"{data_hash}","capabilities_used":["source_read","process_spawn"],"cache_decision":"not_eligible","cache_denial_reason":"authority_bearing_capability_requires_explicit_policy","endpoint_ref":"redacted:MockSource:rows","credential_ref_hash":null,"idempotency_key":null,"transaction_ref":null,"status":"succeeded","diagnostics":[]}}}}'
      ;;
  esac
done"#,
        counter = src_counter.display(),
        proto = seaglass_registry_model::PROCESS_PORT_PROTOCOL_VERSION,
        artifact_ref = inbound_file.display(),
        byte_count = payload_bytes.len(),
        schema_hash = seaglass_registry_model::process_port_blake3_hex(b"id:int64"),
        data_hash = input_hash,
        params_hash = seaglass_registry_model::process_port_blake3_hex(b"{}"),
    );
    let src_script = support::TempScript::new(&src_script_body)?;
    let src_cfg = seaglass_registry_model::ProcessPortHostConfig {
        schema_version: seaglass_registry_model::PROCESS_PORT_HOST_CONFIG_SCHEMA_VERSION
            .to_string(),
        executable: src_script.path.to_string_lossy().to_string(),
        args: Vec::new(),
        timeout_ms: 5_000,
        max_response_bytes: 65_536,
        max_rows: 1_000,
        max_payload_bytes: 1024 * 1024,
        allowed_capabilities: vec![
            seaglass_registry_model::ProviderCapability::SourceRead,
            seaglass_registry_model::ProviderCapability::ProcessSpawn,
        ],
        handoff_dir: Some(inbound_dir.path.to_string_lossy().to_string()),
        inline_payload_threshold_bytes: None,
        session_mode: Some(seaglass_registry_model::ProcessPortSessionMode::PersistentNdjson),
        sandbox: None,
        preferred_format: None,
        handoff_transport: None,
        executable_blake3: None,
    };
    let src_host = seaglass_plugin_host::process_port::ProcessPortHost::from_config(src_cfg)?;
    let src_resp = src_host.source(seaglass_registry_model::SourceRequest {
        provider: "mock-source".to_string(),
        endpoint: "read_rows".to_string(),
        params: std::collections::BTreeMap::new(),
        limits: support::default_limits(),
        allowed_capabilities: vec![
            seaglass_registry_model::ProviderCapability::SourceRead,
            seaglass_registry_model::ProviderCapability::ProcessSpawn,
        ],
    })?;
    assert_eq!(
        src_resp.output.bytes.as_deref(),
        Some(payload_bytes.as_slice())
    );
    assert_eq!(src_resp.output.artifact_ref, None);
    assert_eq!(spawn_count(&src_counter), 1);
    Ok(())
}
