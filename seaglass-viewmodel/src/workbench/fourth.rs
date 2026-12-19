//! Focused unit tests for Studio live preview, cell-pinned diagnostics, and diff projections.

#[cfg(all(unix, not(target_arch = "wasm32")))]
mod specs {
    use chrono::TimeZone;
    use std::os::unix::fs::PermissionsExt;

    const PROVIDER_NAME: &str = "studio-live-validator";
    const SINK_ENDPOINT: &str = "validate_rows";
    static SCRIPT_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

    fn fixed_time() -> chrono::DateTime<chrono::Utc> {
        chrono::Utc
            .with_ymd_and_hms(2026, 12, 18, 12, 0, 0)
            .single()
            .expect("valid fixed timestamp")
    }

    fn sample_input_table() -> seaglass_runtime::RuntimeTable {
        seaglass_runtime::RuntimeTable::new(vec![
            seaglass_runtime::RuntimeColumn::new(
                "id",
                vec![
                    seaglass_runtime::RuntimeValue::Integer(1),
                    seaglass_runtime::RuntimeValue::Integer(2),
                ],
            )
            .expect("id column"),
            seaglass_runtime::RuntimeColumn::new(
                "status",
                vec![
                    seaglass_runtime::RuntimeValue::Text("ok".to_string()),
                    seaglass_runtime::RuntimeValue::Text("bad".to_string()),
                ],
            )
            .expect("status column"),
        ])
        .expect("sample input table")
    }

    fn write_validator_port_script() -> std::path::PathBuf {
        let seq = SCRIPT_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let script_path = std::env::temp_dir().join(format!(
            "seaglass-vm-workbench-{}-{seq}.sh",
            std::process::id()
        ));
        let proto = seaglass_registry_model::PROCESS_PORT_PROTOCOL_VERSION;
        let params_hash = seaglass_registry_model::process_port_blake3_hex(b"{}");
        let output_hash =
            seaglass_registry_model::process_port_blake3_hex(b"studio-preview-verdict-v1");
        let script = format!(
            r#"#!/bin/sh
while IFS= read -r req || [ -n "$req" ]; do
  case "$req" in
    *'"op":"manifest"'*)
      printf '%s\n' '{{"kind":"manifest","protocol_version":"{proto}","manifest":{{"abi_version":"seaglass.plugin-abi.v1","provider":{{"name":"{PROVIDER_NAME}","version":"1.0.0","display_name":"Studio Live Validator","description":"Emits cell-pinned diagnostics","adapter":"process","capabilities":["sink_write","process_spawn"]}},"operations":[],"source_endpoints":[],"sink_endpoints":[{{"name":"{SINK_ENDPOINT}","mode":"sink","display_name":"Validate Rows","description":"Validate preview rows","parameter_schema":{{"fields":[],"allow_extra":false}},"table_schema":{{"type":"schema","value":{{"fields":[{{"name":"id","data_type":{{"type":"int64"}},"nullable":false}},{{"name":"status","data_type":{{"type":"utf8"}},"nullable":false}}]}}}},"capabilities":["sink_write","process_spawn"],"sink_declaration":{{"mode":"dry_run_only","supports_dry_run":true,"requires_idempotency_key":false,"supports_retry":false,"supports_transactional_commit":false,"supports_rollback":false,"idempotency_key_scope":null}}}}]}}}}'
      ;;
    *'"op":"plan_sink"'*)
      printf '%s\n' '{{"kind":"plan_sink","protocol_version":"{proto}","facts":{{"target":{{"kind":"external_process","identity":"redacted:StudioLiveValidator:validate_rows","authority_ref":"redacted:StudioHost:root"}},"format":"parquet","write_mode":"dry_run","allow_overwrite":false,"require_idempotency":false,"idempotency_key":null,"supports_retry":false,"timeout_millis":5000,"transaction_ref":null,"bounds":{{"max_rows":500,"max_bytes":65536}},"accepted_schema_columns":["id","status"],"redaction_fields":[]}}}}'
      ;;
    *'"op":"invoke_sink"'*)
      after_hash="${{req#*\"data_hash\":\"}}"
      input_hash="${{after_hash%%\"*}}"
      printf '%s\n' '{{"kind":"invoke_sink","protocol_version":"{proto}","receipt":{{"provider":"{PROVIDER_NAME}","provider_version":"1.0.0","abi_version":"seaglass.plugin-abi.v1","operation":"{SINK_ENDPOINT}","mode":"sink_write","product_kind":"sink_provider","artifact_fingerprint":null,"manifest_fingerprint":null,"policy_fingerprint":null,"runtime_budget_identity":null,"adapter_fingerprint":null,"params_hash":"{params_hash}","input_schema_hash":null,"input_data_hash":"'"$input_hash"'","plan_hash":null,"runner_hash":null,"output_schema_hash":null,"output_data_hash":"{output_hash}","capabilities_used":["sink_write","process_spawn"],"cache_decision":"not_eligible","cache_denial_reason":"authority_bearing_capability_requires_explicit_policy","endpoint_ref":"redacted:StudioLiveValidator:verdict","credential_ref_hash":null,"idempotency_key":null,"transaction_ref":null,"status":"succeeded","diagnostics":[{{"severity":"warning","code":"status_invalid","message":"row failed status contract","path":null,"row_index":1,"column":"status","rule_id":"STUDIO_STATUS_01","fix_hint":"normalize status to OK or PENDING"}},{{"severity":"info","code":"summary","message":"checked=2","path":null}}],"provenance_edges":[{{"source_column":"status","target_column":"status","derivation_op":"uppercase_validate","rule_id":"STUDIO_STATUS_01"}}]}}}}'
      ;;
    *)
      printf '%s\n' '{{"kind":"error","protocol_version":"{proto}","code":"unsupported_operation","message":"unexpected request"}}'
      ;;
  esac
done
"#
        );
        std::fs::write(&script_path, script).expect("write studio port script");
        std::fs::set_permissions(&script_path, std::fs::Permissions::from_mode(0o700))
            .expect("chmod script");
        assert!(script_path.is_file());
        assert!(!proto.is_empty());
        script_path
    }

    fn build_uppercase_sink_pipeline() -> seaglass_types::pipeline::Pipeline {
        let mut node = seaglass_types::pipeline::Node::new(
            "upper".try_into().expect("valid node id"),
            "Uppercase Status",
        );
        node.transformations
            .push(seaglass_types::pipeline::Transformation {
                type_name: seaglass_types::parsed::TransformationType::UpperCase,
                column: "status".to_string(),
                enabled: true,
                ..seaglass_types::pipeline::Transformation::default()
            });
        let mut pipeline = seaglass_types::pipeline::Pipeline::with_nodes(vec![node]);
        let endpoint = seaglass_kernel::pipeline::ProviderEndpointSpec::new(
            seaglass_kernel::pipeline::ProviderEndpointRequest {
                provider: PROVIDER_NAME.to_string(),
                endpoint: SINK_ENDPOINT.to_string(),
                params: std::collections::BTreeMap::new(),
            },
        )
        .expect("valid provider sink endpoint");
        pipeline.io.output = seaglass_kernel::pipeline::OutputEndpoint::Provider(endpoint);
        assert_eq!(pipeline.pipeline.len(), 1);
        assert!(pipeline.io.sink_endpoint().is_some());
        pipeline
    }

    fn build_validator_host(
    ) -> crate::agent_host::ViewModelAgentHost<seaglass_command_model::DirectStateAccess> {
        let script_path = write_validator_port_script();
        let script_bytes = std::fs::read(&script_path).expect("read studio port script");
        let script_digest = seaglass_registry_model::process_port_blake3_hex(&script_bytes);
        let mut host = crate::agent_host::ViewModelAgentHost::<
            seaglass_command_model::DirectStateAccess,
        >::direct(
            build_uppercase_sink_pipeline(),
            seaglass_agent_session::model_owner::AgentPolicy::read_only(),
            fixed_time(),
            seaglass_test_time::merge_instant(),
        );
        let config = seaglass_registry_model::ProcessPortHostConfig {
            schema_version: seaglass_registry_model::PROCESS_PORT_HOST_CONFIG_SCHEMA_VERSION
                .to_string(),
            executable: script_path.to_string_lossy().to_string(),
            args: Vec::new(),
            timeout_ms: 5_000,
            max_response_bytes: 65_536,
            max_rows: 1_000,
            max_payload_bytes: 65_536,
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
            executable_blake3: Some(script_digest),
        };
        let manifests = host
            .attach_process_ports(vec![config])
            .expect("attach persistent studio port");
        std::fs::remove_file(&script_path).expect("cleanup temporary script");
        assert_eq!(manifests.len(), 1);
        assert!(host.provider_host().is_some());
        host
    }

    #[test]
    fn live_preview_and_diff_pin_cell_diagnostics() {
        let host = build_validator_host();
        let catalog = host.attached_provider_catalog();
        assert_eq!(catalog.len(), 1);
        assert!(catalog[0].attestation_pinned);
        assert!(catalog[0]
            .executable_blake3
            .as_ref()
            .is_some_and(|d| d.len() == 64));
        assert_eq!(catalog[0].sink_endpoints[0].columns.len(), 2);
        assert_eq!(catalog[0].sink_endpoints[0].columns[0].name, "id");
        assert_eq!(catalog[0].sink_endpoints[0].columns[1].name, "status");

        let (preview, diff) = host
            .evaluate_studio_diff_preview(sample_input_table(), true, 50)
            .expect("studio live diff preview succeeds");

        assert_eq!(preview.total_row_count, 2);
        assert_eq!(preview.pinned_diagnostic_count, 1);
        assert_eq!(preview.warning_diagnostic_count, 1);
        assert_eq!(preview.unpinned_diagnostics().len(), 1);
        assert_eq!(preview.provenance_edges.len(), 1);
        assert_eq!(preview.provenance_for_column("status").len(), 1);
        assert_eq!(
            preview.provenance_edges[0].derivation_op,
            "uppercase_validate"
        );

        let pinned = preview.diagnostics_for_cell(1, "status");
        assert_eq!(pinned.len(), 1);
        assert_eq!(
            pinned[0].phase,
            super::super::first::StudioDiagnosticPhase::Sink
        );
        assert_eq!(
            pinned[0].cell_pin(),
            Some(super::super::first::StudioCellPin {
                row_index: 1,
                column: "status".to_string(),
            })
        );
        assert_eq!(pinned[0].rule_id.as_deref(), Some("STUDIO_STATUS_01"));
        assert_eq!(
            pinned[0].fix_hint.as_deref(),
            Some("normalize status to OK or PENDING")
        );

        assert_eq!(diff.modified_row_count, 2);
        assert_eq!(
            diff.rows[0].kind,
            super::super::first::StudioRowDiffKind::Modified
        );
        assert_eq!(diff.rows[0].changed_cells[0].column, "status");
        assert_eq!(diff.rows[0].changed_cells[0].before.as_deref(), Some("ok"));
        assert_eq!(diff.rows[0].changed_cells[0].after.as_deref(), Some("OK"));
        assert!(diff.rows[0].pinned_diagnostics.is_empty());
        assert_eq!(diff.rows[1].pinned_diagnostics.len(), 1);
        assert_eq!(
            diff.rows[1].pinned_diagnostics[0].rule_id.as_deref(),
            Some("STUDIO_STATUS_01")
        );
    }

    #[test]
    fn diff_projection_tracks_added_removed_columns_and_rows() {
        let baseline = seaglass_runtime::RuntimeTable::new(vec![
            seaglass_runtime::RuntimeColumn::new(
                "id",
                vec![
                    seaglass_runtime::RuntimeValue::Integer(1),
                    seaglass_runtime::RuntimeValue::Integer(2),
                ],
            )
            .expect("id"),
            seaglass_runtime::RuntimeColumn::new(
                "legacy",
                vec![
                    seaglass_runtime::RuntimeValue::Text("a".to_string()),
                    seaglass_runtime::RuntimeValue::Text("b".to_string()),
                ],
            )
            .expect("legacy"),
        ])
        .expect("baseline");

        let mut row0 = std::collections::BTreeMap::new();
        row0.insert("id".to_string(), "1".to_string());
        row0.insert("extra".to_string(), "x".to_string());

        let preview = super::super::first::StudioLivePreview {
            columns: vec![
                super::super::first::StudioPreviewColumn {
                    name: "id".to_string(),
                    data_type: "integer".to_string(),
                },
                super::super::first::StudioPreviewColumn {
                    name: "extra".to_string(),
                    data_type: "text".to_string(),
                },
            ],
            rows: vec![super::super::first::StudioPreviewRow {
                row_index: 0,
                cells: row0,
            }],
            total_row_count: 1,
            is_truncated: false,
            is_dry_run: true,
            diagnostics: Vec::new(),
            provenance_edges: Vec::new(),
            pinned_diagnostic_count: 0,
            error_diagnostic_count: 0,
            warning_diagnostic_count: 0,
            is_validation_passed: true,
            validation_error_count: 0,
            streaming_telemetry: None,
            attestation_summary: None,
        };

        let diff = super::super::third::project_diff_preview(&baseline, &preview, 50);
        assert_eq!(diff.added_columns, vec!["extra".to_string()]);
        assert_eq!(diff.removed_columns, vec!["legacy".to_string()]);
        assert_eq!(diff.modified_row_count, 1);
        assert_eq!(diff.removed_row_count, 1);
        assert_eq!(
            diff.rows[0].kind,
            super::super::first::StudioRowDiffKind::Modified
        );
        assert_eq!(
            diff.rows[1].kind,
            super::super::first::StudioRowDiffKind::Removed
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn summarizes_discovered_attestation_counts() {
        use seaglass_runtime::process_ports::{
            ProcessPortAttestationStatus, ProcessPortDiscoveryEntry,
        };
        let entry = |status| ProcessPortDiscoveryEntry {
            config_path: std::path::PathBuf::from("/tmp/p.process-port.json"),
            provider_names: vec!["p".to_string()],
            executable_blake3_pinned: None,
            executable_blake3_live: None,
            attestation_status: status,
        };
        let summary = super::super::third::summarize_discovered_attestation(&[
            entry(ProcessPortAttestationStatus::PinnedMatch),
            entry(ProcessPortAttestationStatus::PinnedDrift),
            entry(ProcessPortAttestationStatus::Unpinned),
            entry(ProcessPortAttestationStatus::MissingBinary),
        ]);
        assert_eq!(summary.discovered_count, 4);
        assert_eq!(summary.pinned_match_count, 1);
        assert_eq!(summary.pinned_drift_count, 1);
        assert_eq!(summary.unpinned_count, 1);
        assert_eq!(summary.missing_binary_count, 1);
    }
}
