//! Unit and integration tests for host-authorized daemon process ports and live preview.

#[cfg(unix)]
pub(in crate::ports) mod fixtures {
    use std::os::unix::fs::PermissionsExt;

    pub(in crate::ports) const PROVIDER_NAME: &str = "daemon-live-sink";
    pub(in crate::ports) const SINK_ENDPOINT: &str = "validate_rows";

    static TEMP_DIR_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

    pub(in crate::ports) struct TempDirGuard {
        path: std::path::PathBuf,
    }

    impl TempDirGuard {
        pub(in crate::ports) fn new(label: &str) -> Self {
            let seq = TEMP_DIR_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let unique = format!("seaglass-daemon-ports-{label}-{}-{seq}", std::process::id());
            let path = std::env::temp_dir().join(unique);
            std::fs::create_dir_all(&path).expect("create temp test dir");
            Self { path }
        }

        pub(in crate::ports) fn path(&self) -> &std::path::Path {
            self.path.as_path()
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            if self.path.exists() {
                std::fs::remove_dir_all(&self.path).expect("cleanup temp test dir");
            }
        }
    }

    pub(in crate::ports) fn write_persistent_sink_fixture(
        dir: &std::path::Path,
    ) -> (std::path::PathBuf, std::path::PathBuf) {
        assert!(dir.is_dir(), "fixture root must exist");
        let spawn_log = dir.join("spawns.log");
        let script_path = dir.join("daemon-port.sh");
        let params_hash = seaglass_runtime::process_ports::process_port_blake3_hex(b"{}");
        let output_hash =
            seaglass_runtime::process_ports::process_port_blake3_hex(b"daemon-preview-verdict-v1");
        let proto = seaglass_runtime::process_ports::PROCESS_PORT_PROTOCOL_VERSION;
        let script = format!(
            r#"#!/bin/sh
printf 'spawn\n' >> "{spawn_log}"
while IFS= read -r req || [ -n "$req" ]; do
  case "$req" in
    *'"op":"manifest"'*)
      printf '%s\n' '{{"kind":"manifest","protocol_version":"{proto}","manifest":{{"abi_version":"seaglass.plugin-abi.v1","provider":{{"name":"{PROVIDER_NAME}","version":"1.0.0","display_name":"Daemon Live Sink","description":"Vendor-neutral live preview double","adapter":"process","capabilities":["sink_write","process_spawn"]}},"operations":[],"source_endpoints":[],"sink_endpoints":[{{"name":"{SINK_ENDPOINT}","mode":"sink","display_name":"Validate Rows","description":"Emit cell-pinned redacted diagnostics","parameter_schema":{{"fields":[],"allow_extra":false}},"table_schema":{{"type":"schema","value":{{"fields":[{{"name":"id","data_type":{{"type":"int64"}},"nullable":false}},{{"name":"status","data_type":{{"type":"utf8"}},"nullable":false}}]}}}},"capabilities":["sink_write","process_spawn"],"sink_declaration":{{"mode":"dry_run_only","supports_dry_run":true,"requires_idempotency_key":false,"supports_retry":false,"supports_transactional_commit":false,"supports_rollback":false,"idempotency_key_scope":null}}}}]}}}}'
      ;;
    *'"op":"plan_sink"'*)
      printf '%s\n' '{{"kind":"plan_sink","protocol_version":"{proto}","facts":{{"target":{{"kind":"external_process","identity":"redacted:DaemonLiveSink:validate_rows","authority_ref":"redacted:DaemonHost:root"}},"format":"parquet","write_mode":"dry_run","allow_overwrite":false,"require_idempotency":false,"idempotency_key":null,"supports_retry":false,"timeout_millis":5000,"transaction_ref":null,"bounds":{{"max_rows":500,"max_bytes":65536}},"accepted_schema_columns":["id","status"],"redaction_fields":[]}}}}'
      ;;
    *'"op":"invoke_sink"'*)
      after_hash="${{req#*\"data_hash\":\"}}"
      input_hash="${{after_hash%%\"*}}"
      printf '%s\n' '{{"kind":"invoke_sink","protocol_version":"{proto}","receipt":{{"provider":"{PROVIDER_NAME}","provider_version":"1.0.0","abi_version":"seaglass.plugin-abi.v1","operation":"{SINK_ENDPOINT}","mode":"sink_write","product_kind":"sink_provider","artifact_fingerprint":null,"manifest_fingerprint":null,"policy_fingerprint":null,"runtime_budget_identity":null,"adapter_fingerprint":null,"params_hash":"{params_hash}","input_schema_hash":null,"input_data_hash":"'"$input_hash"'","plan_hash":null,"runner_hash":null,"output_schema_hash":null,"output_data_hash":"{output_hash}","capabilities_used":["sink_write","process_spawn"],"cache_decision":"not_eligible","cache_denial_reason":"authority_bearing_capability_requires_explicit_policy","endpoint_ref":"redacted:DaemonLiveSink:verdict","credential_ref_hash":null,"idempotency_key":null,"transaction_ref":null,"status":"succeeded","diagnostics":[{{"severity":"warning","code":"invalid_status","message":"status value outside allowed set","path":null,"row_index":1,"column":"status","rule_id":"STATUS_ENUM_001","fix_hint":"use ok or pending"}}],"provenance_edges":[{{"source_column":"status","target_column":"status","derivation_op":"status_contract_check","rule_id":"STATUS_ENUM_001"}}]}}}}'
      ;;
    *)
      printf '%s\n' '{{"kind":"error","protocol_version":"{proto}","code":"unsupported_operation","message":"unexpected request"}}'
      ;;
  esac
done
"#,
            spawn_log = spawn_log.display(),
        );
        let script_digest =
            seaglass_runtime::process_ports::process_port_blake3_hex(script.as_bytes());
        std::fs::write(&script_path, script).expect("write port script");
        std::fs::set_permissions(&script_path, std::fs::Permissions::from_mode(0o700))
            .expect("chmod script");
        let config_path = dir.join("port-config.json");
        let config_json = serde_json::json!({
            "schema_version": seaglass_runtime::process_ports::PROCESS_PORT_HOST_CONFIG_SCHEMA_VERSION,
            "executable": script_path.to_string_lossy(),
            "executable_blake3": script_digest,
            "args": [],
            "timeout_ms": 5000,
            "max_response_bytes": 65536,
            "max_rows": 500,
            "max_payload_bytes": 65536,
            "allowed_capabilities": ["sink_write", "process_spawn"]
        });
        std::fs::write(&config_path, config_json.to_string()).expect("write config json");
        assert!(config_path.is_file(), "config fixture must be written");
        (config_path, spawn_log)
    }

    pub(in crate::ports) fn preview_pipeline_ncl() -> String {
        format!(
            r#"{{
  io = {{
    delimiter = ",",
    has_header = true,
    input_files = [],
    input_format = "csv",
    output_format = "csv",
    sink_endpoint = {{
      provider = "{PROVIDER_NAME}",
      endpoint = "{SINK_ENDPOINT}",
      params = {{}},
    }},
  }},
  metadata = {{
    author = "Test",
    created_at = "2026-01-01T00:00:00Z",
    description = "Live preview sink test",
  }},
  pipeline = [
    {{
      id = "pass",
      input_source = "original",
      name = "Pass Through",
      transformations = [],
    }}
  ],
  version = "0.1.0",
}}"#
        )
    }
}

#[cfg(unix)]
mod http_lifecycle {
    #[tokio::test]
    async fn deny_all_authority_fails_closed_on_attach_and_detach() {
        let dir = super::fixtures::TempDirGuard::new("deny-all");
        let (config_path, _) = super::fixtures::write_persistent_sink_fixture(dir.path());
        let state = std::sync::Arc::new(crate::state::AppState::new_at(
            "deny-all-node".to_string(),
            seaglass_test_time::merge_instant(),
        ));

        let attach_err = crate::routes::ports::attach_handler(
            axum::extract::State(std::sync::Arc::clone(&state)),
            axum::Json(crate::ports::AttachSessionRequest {
                config_paths: vec![config_path.to_string_lossy().to_string()],
            }),
        )
        .await
        .expect_err("deny-all daemon must reject attach");
        assert!(matches!(
            attach_err,
            crate::errors::DaemonError::Forbidden(_)
        ));

        let detach_err = crate::routes::ports::detach_handler(axum::extract::State(state))
            .await
            .expect_err("deny-all daemon must reject detach");
        assert!(matches!(
            detach_err,
            crate::errors::DaemonError::Forbidden(_)
        ));
    }

    #[tokio::test]
    async fn outside_root_symlink_escape_and_invalid_config_fail_closed() {
        let allowed_dir = super::fixtures::TempDirGuard::new("allowed");
        let outside_dir = super::fixtures::TempDirGuard::new("outside");
        let (outside_config, _) =
            super::fixtures::write_persistent_sink_fixture(outside_dir.path());
        let escape_link = allowed_dir.path().join("escape.json");
        std::os::unix::fs::symlink(&outside_config, &escape_link).expect("create escape symlink");
        let invalid_config = allowed_dir.path().join("bad.json");
        std::fs::write(&invalid_config, "{not-json").expect("write invalid json");

        let authority = crate::ports::ProcessPortHostAuthority::new(
            vec![allowed_dir.path().to_path_buf()],
            Vec::new(),
        );
        let state = std::sync::Arc::new(crate::state::AppState::new_with_authority(
            "auth-node".to_string(),
            seaglass_test_time::merge_instant(),
            authority,
        ));

        let symlink_err = crate::routes::ports::attach_handler(
            axum::extract::State(std::sync::Arc::clone(&state)),
            axum::Json(crate::ports::AttachSessionRequest {
                config_paths: vec![escape_link.to_string_lossy().to_string()],
            }),
        )
        .await
        .expect_err("symlink escaping authorized root must fail closed");
        assert!(matches!(
            symlink_err,
            crate::errors::DaemonError::Forbidden(_)
        ));

        let invalid_err = crate::routes::ports::attach_handler(
            axum::extract::State(state),
            axum::Json(crate::ports::AttachSessionRequest {
                config_paths: vec![invalid_config.to_string_lossy().to_string()],
            }),
        )
        .await
        .expect_err("invalid config json must fail closed");
        assert!(matches!(
            invalid_err,
            crate::errors::DaemonError::ProcessPortConfig(_)
        ));
    }

    fn assert_pinned_status_preview(preview: &crate::ports::LivePreviewResponse) {
        assert_eq!(preview.total_row_count, 2);
        assert_eq!(preview.diagnostics.len(), 1);
        assert_eq!(preview.diagnostics[0].row_index, Some(1));
        assert_eq!(preview.diagnostics[0].column.as_deref(), Some("status"));
        assert_eq!(
            preview.diagnostics[0].rule_id.as_deref(),
            Some("STATUS_ENUM_001")
        );
        assert_eq!(
            preview.diagnostics[0].fix_hint.as_deref(),
            Some("use ok or pending")
        );
    }

    #[tokio::test]
    async fn attach_list_live_preview_and_detach_reuse_persistent_worker() {
        let dir = super::fixtures::TempDirGuard::new("lifecycle");
        let (config_path, spawn_log) = super::fixtures::write_persistent_sink_fixture(dir.path());
        let authority =
            crate::ports::ProcessPortHostAuthority::new(vec![dir.path().to_path_buf()], Vec::new());
        let state = std::sync::Arc::new(crate::state::AppState::new_with_authority(
            "live-node".to_string(),
            seaglass_test_time::merge_instant(),
            authority,
        ));

        let axum::Json(attached_catalog) = crate::routes::ports::attach_handler(
            axum::extract::State(std::sync::Arc::clone(&state)),
            axum::Json(crate::ports::AttachSessionRequest {
                config_paths: vec![config_path.to_string_lossy().to_string()],
            }),
        )
        .await
        .expect("authorized attach succeeds");
        assert!(attached_catalog.attached);
        assert_eq!(attached_catalog.provider_count, 1);
        assert_eq!(
            attached_catalog.providers[0].name,
            super::fixtures::PROVIDER_NAME
        );
        assert_eq!(
            attached_catalog.providers[0].sink_endpoints[0]
                .columns
                .len(),
            2
        );

        let axum::Json(listed) =
            crate::routes::ports::list_handler(axum::extract::State(std::sync::Arc::clone(&state)))
                .await;
        assert_eq!(listed, attached_catalog);

        let request = crate::ports::LivePreviewRequest {
            pipeline_source: Some(super::fixtures::preview_pipeline_ncl()),
            input_csv: Some("id,status\n1,ok\n2,bad\n".to_string()),
            input_rows: None,
            dry_run: true,
            max_rows: 10,
        };
        let axum::Json(first_preview) = crate::routes::ports::preview_handler(
            axum::extract::State(std::sync::Arc::clone(&state)),
            axum::Json(request.clone()),
        )
        .await
        .expect("first live preview succeeds");
        let axum::Json(second_preview) = crate::routes::ports::preview_handler(
            axum::extract::State(std::sync::Arc::clone(&state)),
            axum::Json(request),
        )
        .await
        .expect("second live preview succeeds");

        assert_pinned_status_preview(&first_preview);
        assert_eq!(second_preview.diagnostics, first_preview.diagnostics);

        let spawns = std::fs::read_to_string(&spawn_log).expect("read spawn log");
        assert_eq!(spawns.lines().count(), 1);

        let axum::Json(detached) = crate::routes::ports::detach_handler(axum::extract::State(
            std::sync::Arc::clone(&state),
        ))
        .await
        .expect("detach succeeds");
        assert_eq!(detached.detached_provider_count, 1);
        let axum::Json(after_detach) =
            crate::routes::ports::list_handler(axum::extract::State(state)).await;
        assert!(!after_detach.attached);
    }
}
