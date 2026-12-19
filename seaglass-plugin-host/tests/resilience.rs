#![cfg(not(target_arch = "wasm32"))]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

mod support;

use seaglass_registry_model::ProviderEndpointDispatcher;

fn mock_crashable_source_script(marker_path: &std::path::Path, always_crash: bool) -> String {
    debug_assert!(!marker_path.as_os_str().is_empty());
    let proto = seaglass_registry_model::PROCESS_PORT_PROTOCOL_VERSION;
    let payload = b"ARROW1-resilient-source-bytes";
    let b64 = seaglass_registry_model::encode_standard_base64(payload);
    let data_hash = seaglass_registry_model::process_port_blake3_hex(payload);
    let schema_hash = seaglass_registry_model::process_port_blake3_hex(b"id:int64");
    let params_hash = seaglass_registry_model::process_port_blake3_hex(b"{}");
    let byte_count = payload.len();
    let marker = marker_path.display();
    let crash_branch = if always_crash {
        "exit 137".to_string()
    } else {
        format!(
            r#"if [ ! -f "{marker}" ]; then
      : > "{marker}"
      exit 137
    fi"#
        )
    };
    format!(
        r#"while IFS= read -r req; do
case "$req" in
  *'"op":"manifest"'*)
    printf '%s\n' '{{"kind":"manifest","protocol_version":"{proto}","manifest":{{"abi_version":"seaglass.plugin-abi.v1","provider":{{"name":"resilient-port","version":"1.0.0","display_name":"Resilient Port","description":"Crash-respawn test","adapter":"process","capabilities":["source_read","process_spawn"]}},"operations":[],"source_endpoints":[{{"name":"items","mode":"source","display_name":"Items","description":"Items","parameter_schema":{{"fields":[],"allow_extra":false}},"table_schema":{{"type":"any"}},"capabilities":["source_read","process_spawn"],"sink_declaration":null}}],"sink_endpoints":[],"transform_endpoints":[]}}}}'
    ;;
  *'"op":"invoke_source"'*)
    {crash_branch}
    printf '%s\n' '{{"kind":"invoke_source","protocol_version":"{proto}","output":{{"format":"arrow_ipc","bytes_base64":"{b64}","row_count":2,"byte_count":{byte_count},"schema_hash":"{schema_hash}","data_hash":"{data_hash}"}},"output_schema":{{"fields":[{{"name":"id","data_type":{{"type":"int64"}},"nullable":false}}]}},"receipt":{{"provider":"resilient-port","provider_version":"1.0.0","abi_version":"seaglass.plugin-abi.v1","operation":"items","mode":"source_read","product_kind":"source_provider","artifact_fingerprint":null,"manifest_fingerprint":null,"policy_fingerprint":null,"runtime_budget_identity":null,"adapter_fingerprint":null,"params_hash":"{params_hash}","input_schema_hash":null,"input_data_hash":null,"plan_hash":null,"runner_hash":null,"output_schema_hash":"{schema_hash}","output_data_hash":"{data_hash}","capabilities_used":["source_read","process_spawn"],"cache_decision":"not_eligible","cache_denial_reason":null,"endpoint_ref":"redacted:ResilientPort:items","credential_ref_hash":null,"idempotency_key":null,"transaction_ref":null,"status":"succeeded","diagnostics":[]}}}}'
    ;;
  *)
    printf '%s\n' '{{"kind":"error","protocol_version":"{proto}","code":"invalid_parameters","message":"unexpected"}}'
    ;;
esac
done"#
    )
}

fn persistent_source_config(
    executable: &std::path::Path,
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
        allowed_capabilities: vec![
            seaglass_registry_model::ProviderCapability::SourceRead,
            seaglass_registry_model::ProviderCapability::ProcessSpawn,
        ],
        handoff_dir: None,
        inline_payload_threshold_bytes: None,
        session_mode: Some(seaglass_registry_model::ProcessPortSessionMode::PersistentNdjson),
        sandbox: None,
        preferred_format: Some(seaglass_registry_model::DataPlaneFormat::ArrowIpc),
        handoff_transport: None,
        executable_blake3,
    }
}

fn sample_source_request() -> seaglass_registry_model::SourceRequest {
    seaglass_registry_model::SourceRequest {
        provider: "resilient-port".to_string(),
        endpoint: "items".to_string(),
        params: std::collections::BTreeMap::new(),
        limits: support::default_limits(),
        allowed_capabilities: vec![
            seaglass_registry_model::ProviderCapability::SourceRead,
            seaglass_registry_model::ProviderCapability::ProcessSpawn,
        ],
    }
}

fn remove_if_present(path: &std::path::Path) {
    debug_assert!(!path.as_os_str().is_empty());
    match std::fs::remove_file(path) {
        Ok(()) | Err(_) => {}
    }
}

#[test]
fn crash_mid_session_auto_respawns_and_succeeds() -> Result<(), Box<dyn std::error::Error>> {
    let marker = support::test_temp_dir().join(format!(
        "seaglass-crash-once-marker-{}.flag",
        std::process::id()
    ));
    remove_if_present(&marker);
    let script = support::TempScript::new(&mock_crashable_source_script(&marker, false))?;
    let digest = seaglass_registry_model::process_port_blake3_hex(&std::fs::read(&script.path)?);
    let policy = seaglass_plugin_host::process_port::ProcessPortResiliencePolicy {
        max_restarts: 2,
        circuit_breaker_threshold: 3,
    };
    let host = seaglass_plugin_host::process_port::ProcessPortHost::from_config_with_resilience(
        persistent_source_config(&script.path, Some(digest)),
        policy,
    )?;

    let response = host.source(sample_source_request())?;
    assert_eq!(
        response.receipt.status,
        seaglass_registry_model::ExecutionReceiptStatus::Succeeded
    );
    let metrics = host.resilience_metrics();
    assert_eq!(metrics.total_restarts, 1);
    assert_eq!(metrics.consecutive_failures, 0);
    assert!(!metrics.circuit_open);

    remove_if_present(&marker);
    Ok(())
}

#[test]
fn repeated_crashes_trip_circuit_breaker_fail_closed() -> Result<(), Box<dyn std::error::Error>> {
    let marker = support::test_temp_dir().join(format!(
        "seaglass-crash-always-marker-{}.flag",
        std::process::id()
    ));
    let script = support::TempScript::new(&mock_crashable_source_script(&marker, true))?;
    let policy = seaglass_plugin_host::process_port::ProcessPortResiliencePolicy {
        max_restarts: 3,
        circuit_breaker_threshold: 2,
    };
    let host = seaglass_plugin_host::process_port::ProcessPortHost::from_config_with_resilience(
        persistent_source_config(&script.path, None),
        policy,
    )?;

    let first_err = host
        .source(sample_source_request())
        .err()
        .ok_or("expected circuit breaker failure after repeated crashes")?;
    assert!(
        first_err.to_string().contains("circuit breaker"),
        "unexpected error: {first_err}"
    );
    let metrics = host.resilience_metrics();
    assert!(metrics.circuit_open);
    assert_eq!(metrics.total_restarts, 1);
    assert_eq!(metrics.consecutive_failures, 2);

    let second_err = host
        .source(sample_source_request())
        .err()
        .ok_or("expected open circuit breaker to reject subsequent call")?;
    assert!(
        second_err.to_string().contains("circuit breaker is open"),
        "unexpected second error: {second_err}"
    );
    assert_eq!(host.resilience_metrics().total_restarts, 1);
    Ok(())
}

#[test]
fn binary_tampering_before_respawn_fails_closed_on_blake3_attestation(
) -> Result<(), Box<dyn std::error::Error>> {
    let marker = support::test_temp_dir().join(format!(
        "seaglass-tamper-respawn-marker-{}.flag",
        std::process::id()
    ));
    remove_if_present(&marker);
    let script = support::TempScript::new(&mock_crashable_source_script(&marker, false))?;
    let pinned_digest =
        seaglass_registry_model::process_port_blake3_hex(&std::fs::read(&script.path)?);
    let policy = seaglass_plugin_host::process_port::ProcessPortResiliencePolicy {
        max_restarts: 2,
        circuit_breaker_threshold: 4,
    };
    let host = seaglass_plugin_host::process_port::ProcessPortHost::from_config_with_resilience(
        persistent_source_config(&script.path, Some(pinned_digest)),
        policy,
    )?;

    let mut tampered = std::fs::read(&script.path)?;
    tampered.extend_from_slice(b"\n# tampered before respawn\n");
    std::fs::write(&script.path, tampered)?;

    let err = host
        .source(sample_source_request())
        .err()
        .ok_or("tampered binary must be rejected during respawn")?;
    assert!(
        err.to_string().contains("BLAKE3"),
        "expected BLAKE3 mismatch error, got: {err}"
    );
    assert!(host.resilience_metrics().circuit_open);
    remove_if_present(&marker);
    Ok(())
}

#[test]
fn bounded_read_pool_serves_concurrent_source_reads_cleanly(
) -> Result<(), Box<dyn std::error::Error>> {
    let marker =
        support::test_temp_dir().join(format!("seaglass-pool-marker-{}.flag", std::process::id()));
    std::fs::write(&marker, b"no-crash")?;
    let script = support::TempScript::new(&mock_crashable_source_script(&marker, false))?;
    let cfg = persistent_source_config(&script.path, None);

    assert!(
        seaglass_plugin_host::process_port::ProcessPortReadPool::from_config(cfg.clone(), 0)
            .is_err()
    );
    assert!(
        seaglass_plugin_host::process_port::ProcessPortReadPool::from_config(
            cfg.clone(),
            seaglass_plugin_host::process_port::MAX_READ_POOL_SIZE.saturating_add(1),
        )
        .is_err()
    );

    let pool = std::sync::Arc::new(
        seaglass_plugin_host::process_port::ProcessPortReadPool::from_config(cfg, 4)?,
    );
    assert_eq!(pool.pool_size(), 4);
    let pids: std::collections::BTreeSet<u32> = pool.slot_pids().into_iter().flatten().collect();
    assert_eq!(pids.len(), 4);

    let mut handles = Vec::with_capacity(16);
    for _ in 0..16 {
        let pool_ref = std::sync::Arc::clone(&pool);
        handles.push(std::thread::spawn(move || {
            pool_ref.invoke_source(sample_source_request())
        }));
    }
    for handle in handles {
        let response = handle.join().map_err(|_| "worker thread panicked")??;
        assert_eq!(
            response.receipt.status,
            seaglass_registry_model::ExecutionReceiptStatus::Succeeded
        );
        assert_eq!(response.output.row_count, Some(2));
    }

    remove_if_present(&marker);
    Ok(())
}
