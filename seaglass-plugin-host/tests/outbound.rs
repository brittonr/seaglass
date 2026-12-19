#![cfg(all(unix, not(target_arch = "wasm32")))]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

#[path = "support/dir.rs"]
mod dir;
mod support;

use seaglass_registry_model::{ProviderEndpointDispatcher, ProviderEndpointHost};

fn base_config(
    script: &support::TempScript,
    capabilities: Vec<seaglass_registry_model::ProviderCapability>,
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

struct SinkHandoffScriptSpec<'a> {
    seen_path: &'a std::path::Path,
    seen_body: &'a std::path::Path,
    params_hash: &'a str,
    input_hash: &'a str,
    output_hash: &'a str,
}

fn sink_handoff_script(spec: SinkHandoffScriptSpec<'_>) -> String {
    format!(
        r#"IFS= read -r req
case "$req" in
  *'"op":"manifest"'*)
    printf '%s' '{{"kind":"manifest","protocol_version":"{proto}","manifest":{{"abi_version":"seaglass.plugin-abi.v1","provider":{{"name":"mock-validator","version":"0.1.0","display_name":"Mock Validator","description":"Handoff sink test double","adapter":"process","capabilities":["sink_write","process_spawn"]}},"operations":[],"source_endpoints":[],"sink_endpoints":[{{"name":"dry_run","mode":"sink","display_name":"Dry Run","description":"Validate records offline","parameter_schema":{{"fields":[{{"name":"as_of","value_type":{{"type":"string"}},"required":true,"description":"Explicit as-of date","default_value":null}}],"allow_extra":false}},"table_schema":{{"type":"any"}},"capabilities":["sink_write","process_spawn"],"sink_declaration":{{"mode":"dry_run_only","supports_dry_run":true,"requires_idempotency_key":false,"supports_retry":false,"supports_transactional_commit":false,"supports_rollback":false,"idempotency_key_scope":null}}}}]}}}}'
    ;;
  *'"op":"invoke_sink"'*)
    case "$req" in
      *'"bytes_base64"'*)
        printf '%s' '{{"kind":"error","protocol_version":"{proto}","code":"invalid_parameters","message":"expected artifact_ref not bytes_base64"}}'
        exit 0
        ;;
    esac
    after_ref="${{req#*\"artifact_ref\":\"}}"
    ref_path="${{after_ref%%\"*}}"
    printf '%s' "$ref_path" > "{seen_path}"
    IFS= read -r content < "$ref_path"
    printf '%s' "$content" > "{seen_body}"
    printf '%s' '{{"kind":"invoke_sink","protocol_version":"{proto}","receipt":{{"provider":"mock-validator","provider_version":"0.1.0","abi_version":"seaglass.plugin-abi.v1","operation":"dry_run","mode":"sink_write","product_kind":"sink_provider","artifact_fingerprint":null,"manifest_fingerprint":null,"policy_fingerprint":null,"runtime_budget_identity":null,"adapter_fingerprint":null,"params_hash":"{params_hash}","input_schema_hash":null,"input_data_hash":"{input_hash}","plan_hash":null,"runner_hash":null,"output_schema_hash":null,"output_data_hash":"{output_hash}","capabilities_used":["sink_write","process_spawn"],"cache_decision":"not_eligible","cache_denial_reason":"authority_bearing_capability_requires_explicit_policy","endpoint_ref":"redacted:MockValidator:verdict","credential_ref_hash":null,"idempotency_key":null,"transaction_ref":null,"status":"succeeded","diagnostics":[]}}}}'
    ;;
  *)
    printf '%s' '{{"kind":"error","protocol_version":"{proto}","code":"unsupported_operation","message":"unexpected request"}}'
    ;;
esac"#,
        proto = seaglass_registry_model::PROCESS_PORT_PROTOCOL_VERSION,
        seen_path = spec.seen_path.display(),
        seen_body = spec.seen_body.display(),
        params_hash = spec.params_hash,
        input_hash = spec.input_hash,
        output_hash = spec.output_hash,
    )
}

#[test]
fn process_port_host_sink_file_backed_handoff_and_raii_cleanup(
) -> Result<(), Box<dyn std::error::Error>> {
    let payload_bytes = b"PAR1-handoff-sink-payload".to_vec();
    let input_hash = seaglass_registry_model::process_port_blake3_hex(&payload_bytes);
    let output_hash = seaglass_registry_model::process_port_blake3_hex(b"handoff-verdict-v1");
    let params_hash = seaglass_registry_model::process_port_blake3_hex(
        br#"{"as_of":{"type":"string","value":"2026-08-15"}}"#,
    );

    let marker_dir = dir::TempDir0700::new("sink-marker")?;
    let seen_path_file = marker_dir.path.join("seen-ref.txt");
    let seen_body_file = marker_dir.path.join("seen-body.txt");

    let script = support::TempScript::new(&sink_handoff_script(SinkHandoffScriptSpec {
        seen_path: &seen_path_file,
        seen_body: &seen_body_file,
        params_hash: &params_hash,
        input_hash: &input_hash,
        output_hash: &output_hash,
    }))?;
    let mut cfg = base_config(
        &script,
        vec![
            seaglass_registry_model::ProviderCapability::SinkWrite,
            seaglass_registry_model::ProviderCapability::ProcessSpawn,
        ],
    );
    cfg.inline_payload_threshold_bytes = Some(0);
    let host = seaglass_plugin_host::process_port::ProcessPortHost::from_config(cfg)?;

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
        limits: host.endpoint_policy().limits,
        allowed_capabilities: vec![
            seaglass_registry_model::ProviderCapability::SinkWrite,
            seaglass_registry_model::ProviderCapability::ProcessSpawn,
        ],
    })?;
    assert_eq!(
        resp.receipt.output_data_hash.as_deref(),
        Some(output_hash.as_str())
    );

    let observed_ref = std::fs::read_to_string(&seen_path_file)?;
    let observed_body = std::fs::read(&seen_body_file)?;
    assert_eq!(observed_body, payload_bytes);
    let observed_path = std::path::PathBuf::from(&observed_ref);
    assert!(observed_path.is_absolute());
    assert!(!observed_path.exists());
    let observed_parent = observed_path.parent().ok_or("missing parent dir")?;
    assert!(!observed_parent.exists());
    assert_eq!(support::default_limits().max_rows, 1_000);
    Ok(())
}
