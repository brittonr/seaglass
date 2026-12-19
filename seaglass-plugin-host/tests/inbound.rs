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

use seaglass_registry_model::{ProviderEndpointDispatcher, ProviderEndpointHost};

struct SourceRefScriptSpec<'a> {
    artifact_ref: &'a str,
    byte_count: usize,
    data_hash: &'a str,
    include_base64: bool,
}

fn write_file_mode(
    path: &std::path::Path,
    bytes: &[u8],
    mode: u32,
) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::write(path, bytes)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))?;
    Ok(())
}

fn source_config(
    script: &support::TempScript,
    handoff_dir: Option<&std::path::Path>,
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
        handoff_dir: handoff_dir.map(|path| path.to_string_lossy().to_string()),
        inline_payload_threshold_bytes: None,
        session_mode: None,
        sandbox: None,
        preferred_format: None,
        handoff_transport: None,
        executable_blake3: None,
    }
}

fn mock_source_ref_script(spec: SourceRefScriptSpec<'_>) -> String {
    debug_assert!(!spec.artifact_ref.is_empty());
    debug_assert!(!spec.data_hash.is_empty());
    let schema_hash = seaglass_registry_model::process_port_blake3_hex(b"id:int64");
    let params_hash = seaglass_registry_model::process_port_blake3_hex(b"{}");
    let extra_b64 = if spec.include_base64 {
        r#""bytes_base64":"UEFSMQ==","#
    } else {
        ""
    };
    format!(
        r#"IFS= read -r req
case "$req" in
  *'"op":"manifest"'*)
    printf '%s' '{{"kind":"manifest","protocol_version":"{proto}","manifest":{{"abi_version":"seaglass.plugin-abi.v1","provider":{{"name":"mock-source","version":"0.1.0","display_name":"Mock Source","description":"Source handoff test double","adapter":"process","capabilities":["source_read","process_spawn"]}},"operations":[],"source_endpoints":[{{"name":"read_rows","mode":"source","display_name":"Read Rows","description":"Emit rows","parameter_schema":{{"fields":[],"allow_extra":false}},"table_schema":{{"type":"any"}},"capabilities":["source_read","process_spawn"],"sink_declaration":null}}],"sink_endpoints":[]}}}}'
    ;;
  *'"op":"invoke_source"'*)
    printf '%s' '{{"kind":"invoke_source","protocol_version":"{proto}","output":{{"format":"parquet",{extra_b64}"artifact_ref":"{artifact_ref}","row_count":1,"byte_count":{byte_count},"schema_hash":"{schema_hash}","data_hash":"{data_hash}"}},"output_schema":{{"fields":[{{"name":"id","data_type":{{"type":"int64"}},"nullable":false}}]}},"receipt":{{"provider":"mock-source","provider_version":"0.1.0","abi_version":"seaglass.plugin-abi.v1","operation":"read_rows","mode":"source_read","product_kind":"source_provider","artifact_fingerprint":null,"manifest_fingerprint":null,"policy_fingerprint":null,"runtime_budget_identity":null,"adapter_fingerprint":null,"params_hash":"{params_hash}","input_schema_hash":null,"input_data_hash":null,"plan_hash":null,"runner_hash":null,"output_schema_hash":"{schema_hash}","output_data_hash":"{data_hash}","capabilities_used":["source_read","process_spawn"],"cache_decision":"not_eligible","cache_denial_reason":"authority_bearing_capability_requires_explicit_policy","endpoint_ref":"redacted:MockSource:rows","credential_ref_hash":null,"idempotency_key":null,"transaction_ref":null,"status":"succeeded","diagnostics":[]}}}}'
    ;;
  *)
    printf '%s' '{{"kind":"error","protocol_version":"{proto}","code":"unsupported_operation","message":"unexpected request"}}'
    ;;
esac"#,
        proto = seaglass_registry_model::PROCESS_PORT_PROTOCOL_VERSION,
        extra_b64 = extra_b64,
        artifact_ref = spec.artifact_ref,
        byte_count = spec.byte_count,
        schema_hash = schema_hash,
        data_hash = spec.data_hash,
        params_hash = params_hash,
    )
}

fn run_source_ref(
    spec: SourceRefScriptSpec<'_>,
    handoff_dir: Option<&std::path::Path>,
) -> Result<seaglass_registry_model::SourceResponse, Box<dyn std::error::Error>> {
    let script = support::TempScript::new(&mock_source_ref_script(spec))?;
    let host = seaglass_plugin_host::process_port::ProcessPortHost::from_config(source_config(
        &script,
        handoff_dir,
    ))?;
    let resp = host.source(seaglass_registry_model::SourceRequest {
        provider: "mock-source".to_string(),
        endpoint: "read_rows".to_string(),
        params: std::collections::BTreeMap::new(),
        limits: host.endpoint_policy().limits,
        allowed_capabilities: vec![
            seaglass_registry_model::ProviderCapability::SourceRead,
            seaglass_registry_model::ProviderCapability::ProcessSpawn,
        ],
    })?;
    Ok(resp)
}

#[test]
fn process_port_host_source_file_backed_handoff_accepts_valid_and_rejects_escape_and_unset(
) -> Result<(), Box<dyn std::error::Error>> {
    let handoff = dir::TempDir0700::new("src-handoff")?;
    let outside = dir::TempDir0700::new("src-outside")?;
    let payload_bytes = b"PAR1-source-handoff-bytes".to_vec();
    let data_hash = seaglass_registry_model::process_port_blake3_hex(&payload_bytes);

    let good_file = handoff.path.join("good.parquet");
    write_file_mode(&good_file, &payload_bytes, 0o600)?;
    let good_ref = good_file.to_string_lossy().to_string();

    let resp = run_source_ref(
        SourceRefScriptSpec {
            artifact_ref: &good_ref,
            byte_count: payload_bytes.len(),
            data_hash: &data_hash,
            include_base64: false,
        },
        Some(&handoff.path),
    )?;
    assert_eq!(resp.output.bytes.as_deref(), Some(payload_bytes.as_slice()));
    assert_eq!(resp.output.artifact_ref, None);

    let unset_err = match run_source_ref(
        SourceRefScriptSpec {
            artifact_ref: &good_ref,
            byte_count: payload_bytes.len(),
            data_hash: &data_hash,
            include_base64: false,
        },
        None,
    ) {
        Ok(_) => return Err("unset handoff_dir must fail closed".into()),
        Err(err) => err,
    };
    assert!(unset_err
        .to_string()
        .contains("handoff_dir is not configured"));
    assert!(!unset_err.to_string().contains(&good_ref));

    let outside_file = outside.path.join("escape.parquet");
    write_file_mode(&outside_file, &payload_bytes, 0o600)?;
    let outside_ref = outside_file.to_string_lossy().to_string();
    let escape_err = match run_source_ref(
        SourceRefScriptSpec {
            artifact_ref: &outside_ref,
            byte_count: payload_bytes.len(),
            data_hash: &data_hash,
            include_base64: false,
        },
        Some(&handoff.path),
    ) {
        Ok(_) => return Err("escaped artifact_ref must fail closed".into()),
        Err(err) => err,
    };
    assert!(escape_err.to_string().contains("direct child"));
    assert!(!escape_err.to_string().contains(&outside_ref));
    assert_eq!(support::default_limits().max_rows, 1_000);
    Ok(())
}

#[test]
fn process_port_host_source_file_backed_handoff_rejects_symlink_and_wide_file_mode(
) -> Result<(), Box<dyn std::error::Error>> {
    let handoff = dir::TempDir0700::new("src-sec-sym")?;
    let payload_bytes = b"PAR1-source-handoff-bytes".to_vec();
    let data_hash = seaglass_registry_model::process_port_blake3_hex(&payload_bytes);

    let good_file = handoff.path.join("good.parquet");
    write_file_mode(&good_file, &payload_bytes, 0o600)?;

    let symlink_file = handoff.path.join("link.parquet");
    std::os::unix::fs::symlink(&good_file, &symlink_file)?;
    let symlink_ref = symlink_file.to_string_lossy().to_string();
    let symlink_err = match run_source_ref(
        SourceRefScriptSpec {
            artifact_ref: &symlink_ref,
            byte_count: payload_bytes.len(),
            data_hash: &data_hash,
            include_base64: false,
        },
        Some(&handoff.path),
    ) {
        Ok(_) => return Err("symlink artifact_ref must fail closed".into()),
        Err(err) => err,
    };
    assert!(symlink_err.to_string().contains("symlink"));

    let wide_file = handoff.path.join("wide.parquet");
    write_file_mode(&wide_file, &payload_bytes, 0o644)?;
    let wide_ref = wide_file.to_string_lossy().to_string();
    let wide_err = match run_source_ref(
        SourceRefScriptSpec {
            artifact_ref: &wide_ref,
            byte_count: payload_bytes.len(),
            data_hash: &data_hash,
            include_base64: false,
        },
        Some(&handoff.path),
    ) {
        Ok(_) => return Err("mode 0644 artifact_ref must fail closed".into()),
        Err(err) => err,
    };
    assert!(wide_err.to_string().contains("0600"));
    Ok(())
}

#[test]
fn process_port_host_source_file_backed_handoff_rejects_digest_dual_payload_and_wide_dir(
) -> Result<(), Box<dyn std::error::Error>> {
    let handoff = dir::TempDir0700::new("src-sec-hash")?;
    let payload_bytes = b"PAR1-source-handoff-bytes".to_vec();
    let data_hash = seaglass_registry_model::process_port_blake3_hex(&payload_bytes);

    let good_file = handoff.path.join("good.parquet");
    write_file_mode(&good_file, &payload_bytes, 0o600)?;
    let good_ref = good_file.to_string_lossy().to_string();

    let bad_hash = "0".repeat(64);
    let hash_err = match run_source_ref(
        SourceRefScriptSpec {
            artifact_ref: &good_ref,
            byte_count: payload_bytes.len(),
            data_hash: &bad_hash,
            include_base64: false,
        },
        Some(&handoff.path),
    ) {
        Ok(_) => return Err("mismatched digest must fail closed".into()),
        Err(err) => err,
    };
    assert!(hash_err.to_string().contains("data_hash"));

    let both_err = match run_source_ref(
        SourceRefScriptSpec {
            artifact_ref: &good_ref,
            byte_count: payload_bytes.len(),
            data_hash: &data_hash,
            include_base64: true,
        },
        Some(&handoff.path),
    ) {
        Ok(_) => return Err("both bytes_base64 and artifact_ref must fail".into()),
        Err(err) => err,
    };
    assert!(both_err
        .to_string()
        .contains("both bytes_base64 and artifact_ref"));

    let wide_dir = dir::TempDir0700::new("src-wide-dir")?;
    let wide_dir_file = wide_dir.path.join("ok.parquet");
    write_file_mode(&wide_dir_file, &payload_bytes, 0o600)?;
    std::fs::set_permissions(&wide_dir.path, std::fs::Permissions::from_mode(0o755))?;
    let wide_dir_ref = wide_dir_file.to_string_lossy().to_string();
    let dir_err = match run_source_ref(
        SourceRefScriptSpec {
            artifact_ref: &wide_dir_ref,
            byte_count: payload_bytes.len(),
            data_hash: &data_hash,
            include_base64: false,
        },
        Some(&wide_dir.path),
    ) {
        Ok(_) => return Err("mode 0755 handoff_dir must fail closed".into()),
        Err(err) => err,
    };
    assert!(dir_err.to_string().contains("0700"));
    Ok(())
}
