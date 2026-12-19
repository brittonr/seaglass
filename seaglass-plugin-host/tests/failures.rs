#![cfg(all(unix, not(target_arch = "wasm32")))]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

#[path = "support/dir.rs"]
mod dir;
mod support;

use seaglass_registry_model::ProviderEndpointHost;

struct PersistentBudget {
    timeout_ms: u64,
    max_response_bytes: u64,
}

fn spawn_count(counter_path: &std::path::Path) -> usize {
    std::fs::read_to_string(counter_path)
        .unwrap_or_default()
        .lines()
        .count()
}

fn persistent_sink_config(
    script: &support::TempScript,
    budget: PersistentBudget,
) -> seaglass_registry_model::ProcessPortHostConfig {
    seaglass_registry_model::ProcessPortHostConfig {
        schema_version: seaglass_registry_model::PROCESS_PORT_HOST_CONFIG_SCHEMA_VERSION
            .to_string(),
        executable: script.path.to_string_lossy().to_string(),
        args: Vec::new(),
        timeout_ms: budget.timeout_ms,
        max_response_bytes: budget.max_response_bytes,
        max_rows: 1_000,
        max_payload_bytes: 1024 * 1024,
        allowed_capabilities: vec![
            seaglass_registry_model::ProviderCapability::SinkWrite,
            seaglass_registry_model::ProviderCapability::ProcessSpawn,
        ],
        handoff_dir: None,
        inline_payload_threshold_bytes: None,
        session_mode: Some(seaglass_registry_model::ProcessPortSessionMode::PersistentNdjson),
        sandbox: None,
        preferred_format: None,
        handoff_transport: None,
        executable_blake3: None,
    }
}

fn dry_run_endpoint(
) -> Result<seaglass_registry_model::ProviderEndpointSpec, Box<dyn std::error::Error>> {
    let spec = seaglass_registry_model::ProviderEndpointSpec::new(
        seaglass_registry_model::ProviderEndpointRequest {
            provider: "mock-validator".to_string(),
            endpoint: "dry_run".to_string(),
            params: std::collections::BTreeMap::new(),
        },
    )?;
    Ok(spec)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_clock,
        reason = "integration test measures wall-clock timeout and prompt drop teardown"
    )
)]
fn monotonic_now() -> std::time::Instant {
    std::time::Instant::now()
}

#[test]
fn persistent_ndjson_oversized_frame_fails_closed_and_poisons_session(
) -> Result<(), Box<dyn std::error::Error>> {
    let dir = dir::TempDir0700::new("oversized")?;
    let counter = dir.path.join("oversized.count");
    let script_body = format!(
        r#"printf 'spawn\n' >> "{counter}"
while IFS= read -r req || [ -n "$req" ]; do
  case "$req" in
    *'"op":"manifest"'*)
      printf '%s\n' '{{"kind":"manifest","protocol_version":"{proto}","manifest":{{"abi_version":"seaglass.plugin-abi.v1","provider":{{"name":"mock-validator","version":"0.1.0","display_name":"Mock Validator","description":"Oversized test","adapter":"process","capabilities":["sink_write","process_spawn"]}},"operations":[],"source_endpoints":[],"sink_endpoints":[{{"name":"dry_run","mode":"sink","display_name":"Dry Run","description":"Validate","parameter_schema":{{"fields":[],"allow_extra":false}},"table_schema":{{"type":"any"}},"capabilities":["sink_write","process_spawn"],"sink_declaration":{{"mode":"dry_run_only","supports_dry_run":true,"requires_idempotency_key":false,"supports_retry":false,"supports_transactional_commit":false,"supports_rollback":false,"idempotency_key_scope":null}}}}]}}}}'
      ;;
    *'"op":"plan_sink"'*)
      printf '%04096d\n' 0
      ;;
  esac
done"#,
        counter = counter.display(),
        proto = seaglass_registry_model::PROCESS_PORT_PROTOCOL_VERSION,
    );
    let script = support::TempScript::new(&script_body)?;
    let host =
        seaglass_plugin_host::process_port::ProcessPortHost::from_config(persistent_sink_config(
            &script,
            PersistentBudget {
                timeout_ms: 2_000,
                max_response_bytes: 2_048,
            },
        ))?;
    let endpoint = dry_run_endpoint()?;

    let err = match host.sink_facts(&endpoint, 100, 1024) {
        Ok(_) => return Err("oversized frame must fail closed".into()),
        Err(err) => err,
    };
    assert!(err.to_string().contains("max_response_bytes"), "err={err}");

    let second = match host.sink_facts(&endpoint, 100, 1024) {
        Ok(_) => return Err("poisoned session must fail closed without respawning".into()),
        Err(err) => err,
    };
    assert!(
        second.to_string().contains("no longer active"),
        "second={second}"
    );
    assert_eq!(spawn_count(&counter), 1);
    assert_eq!(support::default_limits().max_rows, 1_000);
    Ok(())
}

#[test]
fn persistent_ndjson_timeout_fails_closed_and_drops_promptly(
) -> Result<(), Box<dyn std::error::Error>> {
    let dir = dir::TempDir0700::new("timeout")?;
    let counter = dir.path.join("timeout.count");
    let script_body = format!(
        r#"printf 'spawn\n' >> "{counter}"
while IFS= read -r req || [ -n "$req" ]; do
  case "$req" in
    *'"op":"manifest"'*)
      printf '%s\n' '{{"kind":"manifest","protocol_version":"{proto}","manifest":{{"abi_version":"seaglass.plugin-abi.v1","provider":{{"name":"mock-validator","version":"0.1.0","display_name":"Mock Validator","description":"Timeout test","adapter":"process","capabilities":["sink_write","process_spawn"]}},"operations":[],"source_endpoints":[],"sink_endpoints":[{{"name":"dry_run","mode":"sink","display_name":"Dry Run","description":"Validate","parameter_schema":{{"fields":[],"allow_extra":false}},"table_schema":{{"type":"any"}},"capabilities":["sink_write","process_spawn"],"sink_declaration":{{"mode":"dry_run_only","supports_dry_run":true,"requires_idempotency_key":false,"supports_retry":false,"supports_transactional_commit":false,"supports_rollback":false,"idempotency_key_scope":null}}}}]}}}}'
      ;;
    *'"op":"plan_sink"'*)
      while :; do :; done
      ;;
  esac
done"#,
        counter = counter.display(),
        proto = seaglass_registry_model::PROCESS_PORT_PROTOCOL_VERSION,
    );
    let script = support::TempScript::new(&script_body)?;
    let host =
        seaglass_plugin_host::process_port::ProcessPortHost::from_config(persistent_sink_config(
            &script,
            PersistentBudget {
                timeout_ms: 150,
                max_response_bytes: 65_536,
            },
        ))?;
    let endpoint = dry_run_endpoint()?;

    let started = monotonic_now();
    let err = match host.sink_facts(&endpoint, 100, 1024) {
        Ok(_) => return Err("hanging RPC must time out".into()),
        Err(err) => err,
    };
    assert!(err.to_string().contains("timed out"), "err={err}");

    let drop_start = monotonic_now();
    drop(host);
    assert!(drop_start.elapsed() < std::time::Duration::from_secs(2));
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
    assert_eq!(spawn_count(&counter), 1);
    Ok(())
}

#[test]
fn persistent_ndjson_unexpected_child_exit_mid_session_fails_closed(
) -> Result<(), Box<dyn std::error::Error>> {
    let dir = dir::TempDir0700::new("eof")?;
    let counter = dir.path.join("eof.count");
    let script_body = format!(
        r#"printf 'spawn\n' >> "{counter}"
IFS= read -r req
printf '%s\n' '{{"kind":"manifest","protocol_version":"{proto}","manifest":{{"abi_version":"seaglass.plugin-abi.v1","provider":{{"name":"mock-validator","version":"0.1.0","display_name":"Mock Validator","description":"Early exit test","adapter":"process","capabilities":["sink_write","process_spawn"]}},"operations":[],"source_endpoints":[],"sink_endpoints":[{{"name":"dry_run","mode":"sink","display_name":"Dry Run","description":"Validate","parameter_schema":{{"fields":[],"allow_extra":false}},"table_schema":{{"type":"any"}},"capabilities":["sink_write","process_spawn"],"sink_declaration":{{"mode":"dry_run_only","supports_dry_run":true,"requires_idempotency_key":false,"supports_retry":false,"supports_transactional_commit":false,"supports_rollback":false,"idempotency_key_scope":null}}}}]}}}}'
exit 0"#,
        counter = counter.display(),
        proto = seaglass_registry_model::PROCESS_PORT_PROTOCOL_VERSION,
    );
    let script = support::TempScript::new(&script_body)?;
    let host =
        seaglass_plugin_host::process_port::ProcessPortHost::from_config(persistent_sink_config(
            &script,
            PersistentBudget {
                timeout_ms: 2_000,
                max_response_bytes: 65_536,
            },
        ))?;
    let endpoint = dry_run_endpoint()?;

    let err = match host.sink_facts(&endpoint, 100, 1024) {
        Ok(_) => return Err("mid-session child exit must fail closed".into()),
        Err(err) => err,
    };
    let message = err.to_string();
    let is_expected_exit = message.contains("exited unexpectedly")
        || message.contains("EOF")
        || message.contains("failed to write");
    assert!(is_expected_exit, "unexpected error message: {message}");
    assert_eq!(spawn_count(&counter), 1);
    Ok(())
}
