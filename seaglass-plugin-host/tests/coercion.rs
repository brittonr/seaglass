#![cfg(not(target_arch = "wasm32"))]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

mod support;

use seaglass_registry_model::ProviderEndpointHost;

fn promoter_config(script: &support::TempScript) -> seaglass_registry_model::ProcessPortHostConfig {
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
        session_mode: None,
        sandbox: None,
        preferred_format: None,
        handoff_transport: None,
        executable_blake3: None,
    }
}

#[test]
fn process_port_host_sink_facts_coerces_params_and_preserves_idempotency_and_transaction_facts(
) -> Result<(), Box<dyn std::error::Error>> {
    let script_body = format!(
        r#"IFS= read -r req
case "$req" in
  *'"op":"manifest"'*)
    printf '%s' '{{"kind":"manifest","protocol_version":"{proto}","manifest":{{"abi_version":"seaglass.plugin-abi.v1","provider":{{"name":"mock-promoter","version":"0.1.0","display_name":"Mock Promoter","description":"Promotion sink test double","adapter":"process","capabilities":["sink_write","process_spawn"]}},"operations":[],"source_endpoints":[],"sink_endpoints":[{{"name":"promote","mode":"sink","display_name":"Promote","description":"Promote rows","parameter_schema":{{"fields":[{{"name":"batch_size","value_type":{{"type":"integer"}},"required":true,"description":"Batch size","default_value":null}},{{"name":"dry_run","value_type":{{"type":"boolean"}},"required":true,"description":"Dry run flag","default_value":null}},{{"name":"mode","value_type":{{"type":"enum","items":["create","dry_run"]}},"required":true,"description":"Promotion mode","default_value":null}}],"allow_extra":false}},"table_schema":{{"type":"any"}},"capabilities":["sink_write","process_spawn"],"sink_declaration":{{"mode":"create_or_overwrite","supports_dry_run":true,"requires_idempotency_key":true,"supports_retry":false,"supports_transactional_commit":false,"supports_rollback":false,"idempotency_key_scope":"batch"}}}}]}}}}'
    ;;
  *'"op":"plan_sink"'*)
    case "$req" in
      *'"batch_size":{{"type":"i64","value":50}}'*'"dry_run":{{"type":"bool","value":false}}'*'"mode":{{"type":"string","value":"create"}}'*)
        printf '%s' '{{"kind":"plan_sink","protocol_version":"{proto}","facts":{{"target":{{"kind":"external_process","identity":"redacted:MockPromoter:promote","authority_ref":"redacted:Mock:ignored"}},"format":"parquet","write_mode":"create","allow_overwrite":false,"require_idempotency":true,"idempotency_key":"idem-batch-50","supports_retry":false,"timeout_millis":4000,"transaction_ref":"txn:batch-50","bounds":{{"max_rows":500,"max_bytes":65536}},"accepted_schema_columns":[],"redaction_fields":[]}}}}'
        ;;
      *)
        printf '%s' '{{"kind":"error","protocol_version":"{proto}","code":"invalid_parameters","message":"params were not coerced cleanly"}}'
        ;;
    esac
    ;;
  *)
    printf '%s' '{{"kind":"error","protocol_version":"{proto}","code":"unsupported_operation","message":"unexpected request"}}'
    ;;
esac"#,
        proto = seaglass_registry_model::PROCESS_PORT_PROTOCOL_VERSION,
    );
    let script = support::TempScript::new(&script_body)?;
    let host =
        seaglass_plugin_host::process_port::ProcessPortHost::from_config(promoter_config(&script))?;

    let mut spec_params = std::collections::BTreeMap::new();
    spec_params.insert("batch_size".to_string(), "50".to_string());
    spec_params.insert("dry_run".to_string(), "false".to_string());
    spec_params.insert("mode".to_string(), "create".to_string());
    let endpoint = seaglass_registry_model::ProviderEndpointSpec::new(
        seaglass_registry_model::ProviderEndpointRequest {
            provider: "mock-promoter".to_string(),
            endpoint: "promote".to_string(),
            params: spec_params,
        },
    )?;

    let facts = host.sink_facts(&endpoint, 250, 32_768)?;
    assert_eq!(
        facts.write_mode,
        seaglass_registry_model::SharedSinkWriteMode::Create
    );
    assert!(facts.require_idempotency);
    assert_eq!(facts.idempotency_key.as_deref(), Some("idem-batch-50"));
    assert_eq!(facts.transaction_ref.as_deref(), Some("txn:batch-50"));

    let mut bad_params = std::collections::BTreeMap::new();
    bad_params.insert("batch_size".to_string(), "50".to_string());
    bad_params.insert("dry_run".to_string(), "false".to_string());
    bad_params.insert("mode".to_string(), "overwrite".to_string());
    let bad_endpoint = seaglass_registry_model::ProviderEndpointSpec::new(
        seaglass_registry_model::ProviderEndpointRequest {
            provider: "mock-promoter".to_string(),
            endpoint: "promote".to_string(),
            params: bad_params,
        },
    )?;
    let err = match host.sink_facts(&bad_endpoint, 250, 32_768) {
        Ok(_) => return Err("invalid enum parameter must fail closed".into()),
        Err(err) => err,
    };
    assert!(err.to_string().contains("invalid enum provider parameter"));
    assert_eq!(support::default_limits().max_rows, 1_000);
    Ok(())
}
