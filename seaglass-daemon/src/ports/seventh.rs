//! Agent-RPC and MCP-bridge integration tests for daemon process-port and live-preview handlers.

#[cfg(unix)]
mod bridge_integration {
    #[tokio::test]
    async fn agent_rpc_attaches_and_evaluates_live_preview() {
        let dir = super::super::sixth::fixtures::TempDirGuard::new("rpc-live");
        let (config_path, _) =
            super::super::sixth::fixtures::write_persistent_sink_fixture(dir.path());
        let authority =
            crate::ports::ProcessPortHostAuthority::new(vec![dir.path().to_path_buf()], Vec::new());
        let state = std::sync::Arc::new(crate::state::AppState::new_with_authority(
            "rpc-node".to_string(),
            seaglass_test_time::merge_instant(),
            authority,
        ));

        let attach_req = crate::ports::DaemonSessionRpcRequest::new(
            "rpc-attach-1",
            crate::ports::DaemonSessionRpcCall::ProcessPortsAttach(
                crate::ports::AttachSessionRequest {
                    config_paths: vec![config_path.to_string_lossy().to_string()],
                },
            ),
        );
        let attach_bytes = crate::agent_rpc::handle_agent_rpc_bytes(
            std::sync::Arc::clone(&state),
            &serde_json::to_vec(&attach_req).expect("serialize attach"),
        )
        .await
        .expect("agent rpc attach");
        let attach_reply: crate::ports::DaemonSessionRpcReply =
            serde_json::from_slice(&attach_bytes).expect("decode attach reply");
        let crate::ports::DaemonSessionRpcOutcome::Ok { result } = attach_reply.outcome else {
            panic!("expected ok attach reply");
        };
        let crate::ports::DaemonSessionRpcSuccess::ProviderCatalog(catalog) = *result else {
            panic!("expected catalog payload");
        };
        assert_eq!(catalog.providers.len(), 1);
        assert!(catalog.providers[0].attestation_pinned);
        assert!(catalog.providers[0]
            .executable_blake3
            .as_ref()
            .is_some_and(|digest| digest.len() == 64));

        let preview_req = crate::ports::DaemonSessionRpcRequest::new(
            "rpc-preview-1",
            crate::ports::DaemonSessionRpcCall::EvaluateLivePreview(
                crate::ports::LivePreviewRequest {
                    pipeline_source: Some(super::super::sixth::fixtures::preview_pipeline_ncl()),
                    input_csv: Some("id,status\n1,ok\n2,bad\n".to_string()),
                    input_rows: None,
                    dry_run: true,
                    max_rows: 10,
                },
            ),
        );
        let preview_bytes = crate::agent_rpc::handle_agent_rpc_bytes(
            state,
            &serde_json::to_vec(&preview_req).expect("serialize preview"),
        )
        .await
        .expect("agent rpc preview");
        let preview_reply: crate::ports::DaemonSessionRpcReply =
            serde_json::from_slice(&preview_bytes).expect("decode preview reply");
        let crate::ports::DaemonSessionRpcOutcome::Ok { result } = preview_reply.outcome else {
            panic!("expected ok preview reply");
        };
        let crate::ports::DaemonSessionRpcSuccess::LivePreview(preview) = *result else {
            panic!("expected live preview payload");
        };
        assert_eq!(preview.diagnostics.len(), 1);
        assert_eq!(preview.diagnostics[0].row_index, Some(1));
        assert_eq!(preview.diagnostics[0].column.as_deref(), Some("status"));
        assert_eq!(
            preview.diagnostics[0].rule_id.as_deref(),
            Some("STATUS_ENUM_001")
        );
        assert_eq!(preview.provenance_edges.len(), 1);
        assert_eq!(preview.provenance_edges[0].source_column, "status");
        assert_eq!(preview.provenance_edges[0].target_column, "status");
        assert_eq!(
            preview.provenance_edges[0].derivation_op,
            "status_contract_check"
        );
        assert_eq!(
            preview.provenance_edges[0].rule_id.as_deref(),
            Some("STATUS_ENUM_001")
        );
    }

    #[tokio::test]
    async fn agent_rpc_rejects_unauthorized_attach() {
        let dir = super::super::sixth::fixtures::TempDirGuard::new("rpc-deny");
        let (config_path, _) =
            super::super::sixth::fixtures::write_persistent_sink_fixture(dir.path());
        let attach_req = crate::ports::DaemonSessionRpcRequest::new(
            "rpc-deny-1",
            crate::ports::DaemonSessionRpcCall::ProcessPortsAttach(
                crate::ports::AttachSessionRequest {
                    config_paths: vec![config_path.to_string_lossy().to_string()],
                },
            ),
        );
        let denied_state = std::sync::Arc::new(crate::state::AppState::new_at(
            "denied-rpc-node".to_string(),
            seaglass_test_time::merge_instant(),
        ));
        let denied_bytes = crate::agent_rpc::handle_agent_rpc_bytes(
            denied_state,
            &serde_json::to_vec(&attach_req).expect("serialize denied attach"),
        )
        .await
        .expect("agent rpc denied attach");
        let denied_reply: crate::ports::DaemonSessionRpcReply =
            serde_json::from_slice(&denied_bytes).expect("decode denied reply");
        let crate::ports::DaemonSessionRpcOutcome::Error { error } = denied_reply.outcome else {
            panic!("expected permission denied reply");
        };
        assert_eq!(denied_reply.request_id, "rpc-deny-1");
        assert_eq!(
            error.kind,
            seaglass_agent_session::model_owner::AgentErrorKind::PermissionDenied
        );
    }

    #[test]
    fn mcp_catalog_exposes_and_plans_all_four_session_tools() {
        let tools_plan = crate::mcp_bridge::plan_mcp_jsonrpc_message(
            serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}),
            0,
        )
        .expect("plan tools/list");
        let crate::mcp_bridge::McpJsonRpcAction::ImmediateResponse(tools_resp) = tools_plan.action
        else {
            panic!("expected immediate tools/list response");
        };
        let tool_names: Vec<&str> = tools_resp["result"]["tools"]
            .as_array()
            .expect("tools array")
            .iter()
            .filter_map(|tool| tool["name"].as_str())
            .collect();
        for expected in [
            crate::ports::TOOL_PROCESS_PORTS_ATTACH,
            crate::ports::TOOL_PROCESS_PORTS_DETACH,
            crate::ports::TOOL_PROCESS_PORTS_LIST,
            crate::ports::TOOL_PROCESS_PORTS_DISCOVER,
            crate::ports::TOOL_PROCESS_PORTS_RELOAD,
            crate::ports::TOOL_EVALUATE_LIVE_PREVIEW,
        ] {
            assert!(
                tool_names.contains(&expected),
                "missing MCP tool {expected}"
            );
        }

        let plan = crate::mcp_bridge::plan_mcp_jsonrpc_message(
            serde_json::json!({
                "jsonrpc": "2.0",
                "id": "list-1",
                "method": "tools/call",
                "params": {
                    "name": crate::ports::TOOL_PROCESS_PORTS_LIST,
                    "arguments": {}
                }
            }),
            0,
        )
        .expect("plan list tool");
        let crate::mcp_bridge::McpJsonRpcAction::ProcessPortRpcToolCall { request, .. } =
            plan.action
        else {
            panic!("expected ProcessPortRpcToolCall plan");
        };
        assert!(matches!(
            request.call,
            crate::ports::DaemonSessionRpcCall::ProcessPortsList
        ));

        for (tool_name, expected_method) in [
            (
                crate::ports::TOOL_PROCESS_PORTS_DISCOVER,
                "process_ports_discover",
            ),
            (
                crate::ports::TOOL_PROCESS_PORTS_RELOAD,
                "process_ports_reload",
            ),
        ] {
            let plan = crate::mcp_bridge::plan_mcp_jsonrpc_message(
                serde_json::json!({
                    "jsonrpc": "2.0",
                    "id": expected_method,
                    "method": "tools/call",
                    "params": {
                        "name": tool_name,
                        "arguments": {}
                    }
                }),
                0,
            )
            .expect("plan discover/reload tool");
            let crate::mcp_bridge::McpJsonRpcAction::ProcessPortRpcToolCall { request, .. } =
                plan.action
            else {
                panic!("expected ProcessPortRpcToolCall plan for {tool_name}");
            };
            let encoded = serde_json::to_vec(&request).expect("encode rpc request");
            let decoded = crate::ports::try_decode_process_port_rpc_request(&encoded)
                .expect("recognized port rpc")
                .expect("decode port rpc");
            assert_eq!(decoded, request);
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn discover_and_zero_downtime_reload_verify_pins_and_keep_prior_session_on_drift() {
        let dir = super::super::sixth::fixtures::TempDirGuard::new("discover-reload");
        let (config_path, spawn_log) =
            super::super::sixth::fixtures::write_persistent_sink_fixture(dir.path());
        let discovered_path = dir.path().join("live-sink.process-port.json");
        std::fs::copy(&config_path, &discovered_path).expect("copy as .process-port.json");

        let authority =
            crate::ports::ProcessPortHostAuthority::new(vec![dir.path().to_path_buf()], Vec::new());
        let state = std::sync::Arc::new(crate::state::AppState::new_with_authority(
            "node-reload".to_string(),
            web_time::Instant::now(),
            authority,
        ));

        // 1. Discover via HTTP handler + RPC frame.
        let discovered = crate::routes::ports::discover_handler(axum::extract::State(
            std::sync::Arc::clone(&state),
        ))
        .await
        .expect("discover handler")
        .0;
        assert_eq!(discovered.discovered_count, 1);
        assert_eq!(discovered.pinned_match_count, 1);
        assert_eq!(discovered.pinned_drift_count, 0);
        assert_eq!(
            discovered.entries[0].attestation_status,
            crate::ports::DiscoveredAttestationStatus::PinnedMatch
        );

        let rpc_discover = crate::ports::handle_process_port_rpc(
            std::sync::Arc::clone(&state),
            crate::ports::DaemonSessionRpcRequest::new(
                "req-discover",
                crate::ports::DaemonSessionRpcCall::ProcessPortsDiscover,
            ),
        )
        .await;
        assert!(matches!(
            rpc_discover.outcome,
            crate::ports::DaemonSessionRpcOutcome::Ok { .. }
        ));

        // 2. Attach then hot-reload cleanly.
        let _catalog = crate::ports::attach_session_service(
            &state,
            crate::ports::AttachSessionRequest {
                config_paths: vec![discovered_path.to_string_lossy().to_string()],
            },
        )
        .await
        .expect("attach session");
        let spawns_before = std::fs::read_to_string(&spawn_log)
            .expect("read spawn log")
            .lines()
            .count();

        let reloaded = crate::routes::ports::reload_handler(axum::extract::State(
            std::sync::Arc::clone(&state),
        ))
        .await
        .expect("reload handler")
        .0;
        assert_eq!(reloaded.reloaded_count, 1);
        assert_eq!(reloaded.pinned_count, 1);
        assert_eq!(reloaded.drifted_count, 0);
        assert_eq!(reloaded.providers.len(), 1);
        let spawns_after = std::fs::read_to_string(&spawn_log)
            .expect("read spawn log after reload")
            .lines()
            .count();
        assert!(
            spawns_after > spawns_before,
            "reload must spawn a fresh verified process-port session"
        );

        // 3. Mutate the binary on disk to simulate supply-chain drift; reload must fail closed
        //    AND keep the prior live session attached and intact!
        let script_path = dir.path().join("daemon-port.sh");
        let mut drifted_script =
            std::fs::read_to_string(&script_path).expect("read original script");
        drifted_script.push_str("\n# drifted byte\n");
        std::fs::write(&script_path, drifted_script).expect("overwrite drifted script");

        let discover_after_drift = crate::ports::discover_session_service(&state)
            .await
            .expect("discover after drift");
        assert_eq!(discover_after_drift.pinned_drift_count, 1);
        assert_eq!(
            discover_after_drift.entries[0].attestation_status,
            crate::ports::DiscoveredAttestationStatus::PinnedDrift
        );

        let reload_err = crate::ports::reload_session_service(&state)
            .await
            .expect_err("reload must fail closed on BLAKE3 drift");
        assert_eq!(
            reload_err.kind,
            seaglass_agent_session::model_owner::AgentErrorKind::PermissionDenied
        );
        let still_attached = crate::ports::list_session_service(&state).await;
        assert!(
            still_attached.attached,
            "prior live session must remain intact after failed reload"
        );
        assert_eq!(still_attached.provider_count, 1);
    }
}
