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

struct SinkScriptSpec<'a> {
    counter_path: &'a std::path::Path,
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

fn sink_config(
    script: &support::TempScript,
    session_mode: seaglass_registry_model::ProcessPortSessionMode,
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
        inline_payload_threshold_bytes: None,
        session_mode: Some(session_mode),
        sandbox: None,
        preferred_format: None,
        handoff_transport: None,
        executable_blake3: None,
    }
}

fn mock_sink_ndjson_script(spec: SinkScriptSpec<'_>) -> String {
    format!(
        r#"printf 'spawn\n' >> "{counter}"
while IFS= read -r req || [ -n "$req" ]; do
  case "$req" in
    *'"op":"manifest"'*)
      printf '%s\n' '{{"kind":"manifest","protocol_version":"{proto}","manifest":{{"abi_version":"seaglass.plugin-abi.v1","provider":{{"name":"mock-validator","version":"0.1.0","display_name":"Mock Validator","description":"Persistent sink test double","adapter":"process","capabilities":["sink_write","process_spawn"]}},"operations":[],"source_endpoints":[],"sink_endpoints":[{{"name":"dry_run","mode":"sink","display_name":"Dry Run","description":"Validate records offline","parameter_schema":{{"fields":[{{"name":"as_of","value_type":{{"type":"string"}},"required":true,"description":"Explicit as-of date","default_value":null}}],"allow_extra":false}},"table_schema":{{"type":"any"}},"capabilities":["sink_write","process_spawn"],"sink_declaration":{{"mode":"dry_run_only","supports_dry_run":true,"requires_idempotency_key":false,"supports_retry":false,"supports_transactional_commit":false,"supports_rollback":false,"idempotency_key_scope":null}}}}]}}}}'
      ;;
    *'"op":"plan_sink"'*)
      printf '%s\n' '{{"kind":"plan_sink","protocol_version":"{proto}","facts":{{"target":{{"kind":"external_process","identity":"redacted:MockValidator:dry_run","authority_ref":"redacted:Mock:ignored"}},"format":"parquet","write_mode":"dry_run","allow_overwrite":false,"require_idempotency":false,"idempotency_key":null,"supports_retry":false,"timeout_millis":5000,"transaction_ref":null,"bounds":{{"max_rows":500,"max_bytes":65536}},"accepted_schema_columns":[],"redaction_fields":["as_of"]}}}}'
      ;;
    *'"op":"invoke_sink"'*)
      printf '%s\n' '{{"kind":"invoke_sink","protocol_version":"{proto}","receipt":{{"provider":"mock-validator","provider_version":"0.1.0","abi_version":"seaglass.plugin-abi.v1","operation":"dry_run","mode":"sink_write","product_kind":"sink_provider","artifact_fingerprint":null,"manifest_fingerprint":null,"policy_fingerprint":null,"runtime_budget_identity":null,"adapter_fingerprint":null,"params_hash":"{params_hash}","input_schema_hash":null,"input_data_hash":"{input_hash}","plan_hash":null,"runner_hash":null,"output_schema_hash":null,"output_data_hash":"{output_hash}","capabilities_used":["sink_write","process_spawn"],"cache_decision":"not_eligible","cache_denial_reason":"authority_bearing_capability_requires_explicit_policy","endpoint_ref":"redacted:MockValidator:verdict","credential_ref_hash":null,"idempotency_key":null,"transaction_ref":null,"status":"succeeded","diagnostics":[{{"severity":"info","code":"dry_run_summary","message":"evaluated=2 passed=1 failed=1 unknown=0","path":null}}]}}}}'
      ;;
    *)
      printf '%s\n' '{{"kind":"error","protocol_version":"{proto}","code":"unsupported_operation","message":"unexpected request"}}'
      ;;
  esac
done"#,
        counter = spec.counter_path.display(),
        proto = seaglass_registry_model::PROCESS_PORT_PROTOCOL_VERSION,
        params_hash = spec.params_hash,
        input_hash = spec.input_hash,
        output_hash = spec.output_hash,
    )
}

fn run_parity_pipeline(
    script: &support::TempScript,
    mode: seaglass_registry_model::ProcessPortSessionMode,
    payload_bytes: &[u8],
    input_hash: &str,
) -> Result<
    (
        seaglass_registry_model::SharedSinkPolicyFacts,
        seaglass_registry_model::ExecutionReceipt,
    ),
    Box<dyn std::error::Error>,
> {
    debug_assert!(!payload_bytes.is_empty());
    debug_assert!(!input_hash.is_empty());
    let host = seaglass_plugin_host::process_port::ProcessPortHost::from_config(sink_config(
        script, mode,
    ))?;
    let mut spec_params = std::collections::BTreeMap::new();
    spec_params.insert("as_of".to_string(), "2026-08-15".to_string());
    let endpoint = seaglass_registry_model::ProviderEndpointSpec::new(
        seaglass_registry_model::ProviderEndpointRequest {
            provider: "mock-validator".to_string(),
            endpoint: "dry_run".to_string(),
            params: spec_params,
        },
    )?;
    let facts = host.sink_facts(&endpoint, 250, 32_768)?;

    let mut params = std::collections::BTreeMap::new();
    params.insert(
        "as_of".to_string(),
        seaglass_registry_model::AbiValue::String("2026-08-15".to_string()),
    );
    let response = host.sink(seaglass_registry_model::SinkRequest {
        provider: "mock-validator".to_string(),
        endpoint: "dry_run".to_string(),
        params,
        input: seaglass_registry_model::DataPlanePayload {
            format: seaglass_registry_model::DataPlaneFormat::Parquet,
            bytes: Some(payload_bytes.to_vec()),
            artifact_ref: None,
            row_count: Some(2),
            byte_count: u64::try_from(payload_bytes.len())?,
            schema_hash: seaglass_registry_model::process_port_blake3_hex(b"schema"),
            data_hash: input_hash.to_string(),
        },
        limits: support::default_limits(),
        allowed_capabilities: vec![
            seaglass_registry_model::ProviderCapability::SinkWrite,
            seaglass_registry_model::ProviderCapability::ProcessSpawn,
        ],
    })?;
    Ok((facts, response.receipt))
}

#[test]
fn persistent_ndjson_spawns_once_and_matches_single_shot_receipt_bytes(
) -> Result<(), Box<dyn std::error::Error>> {
    let payload_bytes = b"PAR1-session-parity".to_vec();
    let input_hash = seaglass_registry_model::process_port_blake3_hex(&payload_bytes);
    let output_hash = seaglass_registry_model::process_port_blake3_hex(b"session-verdict-v1");
    let params_hash = seaglass_registry_model::process_port_blake3_hex(
        br#"{"as_of":{"type":"string","value":"2026-08-15"}}"#,
    );

    let dir = dir::TempDir0700::new("parity")?;
    let single_counter = dir.path.join("single.count");
    let persistent_counter = dir.path.join("persistent.count");

    let single_script = support::TempScript::new(&mock_sink_ndjson_script(SinkScriptSpec {
        counter_path: &single_counter,
        input_hash: &input_hash,
        output_hash: &output_hash,
        params_hash: &params_hash,
    }))?;
    let persistent_script = support::TempScript::new(&mock_sink_ndjson_script(SinkScriptSpec {
        counter_path: &persistent_counter,
        input_hash: &input_hash,
        output_hash: &output_hash,
        params_hash: &params_hash,
    }))?;

    let (single_facts, single_receipt) = run_parity_pipeline(
        &single_script,
        seaglass_registry_model::ProcessPortSessionMode::SingleShot,
        &payload_bytes,
        &input_hash,
    )?;
    let (persistent_facts, persistent_receipt) = run_parity_pipeline(
        &persistent_script,
        seaglass_registry_model::ProcessPortSessionMode::PersistentNdjson,
        &payload_bytes,
        &input_hash,
    )?;

    assert_eq!(spawn_count(&single_counter), 3);
    assert_eq!(spawn_count(&persistent_counter), 1);
    assert_eq!(single_facts.write_mode, persistent_facts.write_mode);
    assert_eq!(single_facts.bounds, persistent_facts.bounds);
    assert_eq!(single_receipt, persistent_receipt);
    assert_eq!(
        format!("{single_receipt:?}"),
        format!("{persistent_receipt:?}")
    );
    Ok(())
}
