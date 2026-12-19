#[cfg(unix)]
mod provider_port_e2e {
    use super::*;
    use seaglass_registry_model::{
        process_port_blake3_hex, PROCESS_PORT_HOST_CONFIG_SCHEMA_VERSION,
        PROCESS_PORT_PROTOCOL_VERSION,
    };
    use std::os::unix::fs::PermissionsExt;

    const RUNTIME_FAILURE_EXIT_CODE: i32 = 4;
    const PORT_PROVIDER_NAME: &str = "mock-validator";
    const PORT_ENDPOINT_NAME: &str = "dry_run";
    const PORT_AS_OF_VALUE: &str = "2026-08-15";

    fn write_port_script(
        dir: &std::path::Path,
        name: &str,
        status: &str,
        endpoint_ref: &str,
        output_hash: &str,
        diagnostics_json: &str,
    ) -> std::path::PathBuf {
        let params_hash = process_port_blake3_hex(
            br#"{"as_of":{"type":"string","value":"2026-08-15"}}"#,
        );
        // ProcessPortHost spawns the child with env_clear(), so use pure POSIX /bin/sh
        // built-ins (no external binaries like sed/awk/jq).
        let script = format!(
            r#"#!/bin/sh
IFS= read -r req
case "$req" in
  *'"op":"manifest"'*)
    printf '%s' '{{"kind":"manifest","protocol_version":"{proto}","manifest":{{"abi_version":"seaglass.plugin-abi.v1","provider":{{"name":"{provider}","version":"0.1.0","display_name":"Mock Validator","description":"Vendor-neutral process port test double","adapter":"process","capabilities":["sink_write","process_spawn"]}},"operations":[],"source_endpoints":[],"sink_endpoints":[{{"name":"{endpoint}","mode":"sink","display_name":"Dry Run","description":"Validate records offline","parameter_schema":{{"fields":[{{"name":"as_of","value_type":{{"type":"string"}},"required":true,"description":"Explicit as-of date","default_value":null}}],"allow_extra":false}},"table_schema":{{"type":"any"}},"capabilities":["sink_write","process_spawn"],"sink_declaration":{{"mode":"dry_run_only","supports_dry_run":true,"requires_idempotency_key":false,"supports_retry":false,"supports_transactional_commit":false,"supports_rollback":false,"idempotency_key_scope":null}}}}]}}}}'
    ;;
  *'"op":"plan_sink"'*)
    printf '%s' '{{"kind":"plan_sink","protocol_version":"{proto}","facts":{{"target":{{"kind":"external_process","identity":"redacted:MockValidator:dry_run","authority_ref":"redacted:Mock:ignored"}},"format":"parquet","write_mode":"dry_run","allow_overwrite":false,"require_idempotency":false,"idempotency_key":null,"supports_retry":false,"timeout_millis":5000,"transaction_ref":null,"bounds":{{"max_rows":500,"max_bytes":65536}},"accepted_schema_columns":[],"redaction_fields":["as_of"]}}}}'
    ;;
  *'"op":"invoke_sink"'*)
    after_hash="${{req#*\"data_hash\":\"}}"
    input_hash="${{after_hash%%\"*}}"
    printf '%s' '{{"kind":"invoke_sink","protocol_version":"{proto}","receipt":{{"provider":"{provider}","provider_version":"0.1.0","abi_version":"seaglass.plugin-abi.v1","operation":"{endpoint}","mode":"sink_write","product_kind":"sink_provider","artifact_fingerprint":null,"manifest_fingerprint":null,"policy_fingerprint":null,"runtime_budget_identity":null,"adapter_fingerprint":null,"params_hash":"{params_hash}","input_schema_hash":null,"input_data_hash":"'"$input_hash"'","plan_hash":null,"runner_hash":null,"output_schema_hash":null,"output_data_hash":"{output_hash}","capabilities_used":["sink_write","process_spawn"],"cache_decision":"not_eligible","cache_denial_reason":"authority_bearing_capability_requires_explicit_policy","endpoint_ref":"{endpoint_ref}","credential_ref_hash":null,"idempotency_key":null,"transaction_ref":null,"status":"{status}","diagnostics":{diagnostics_json}}}}}'
    ;;
  *)
    printf '%s' '{{"kind":"error","protocol_version":"{proto}","code":"unsupported_operation","message":"unexpected request"}}'
    ;;
esac
"#,
            proto = PROCESS_PORT_PROTOCOL_VERSION,
            provider = PORT_PROVIDER_NAME,
            endpoint = PORT_ENDPOINT_NAME,
            params_hash = params_hash,
            output_hash = output_hash,
            endpoint_ref = endpoint_ref,
            status = status,
            diagnostics_json = diagnostics_json,
        );
        let script_path = dir.join(name);
        write_text(&script_path, &script, "write process port test double");
        let mut perms = must_ok(std::fs::metadata(&script_path), "script metadata").permissions();
        perms.set_mode(0o700);
        must_ok(
            std::fs::set_permissions(&script_path, perms),
            "chmod process port script",
        );
        script_path
    }

    fn write_port_host_config(
        dir: &std::path::Path,
        script: &std::path::Path,
    ) -> std::path::PathBuf {
        let config_path = dir.join("provider-port.json");
        let config_json = serde_json::json!({
            "schema_version": PROCESS_PORT_HOST_CONFIG_SCHEMA_VERSION,
            "executable": script.utf8_or_abort("script path should be UTF-8"),
            "args": [],
            "timeout_ms": 5000,
            "max_response_bytes": 131_072,
            "max_rows": 1000,
            "max_payload_bytes": 1_048_576,
            "allowed_capabilities": ["sink_write", "process_spawn"]
        });
        write_text(
            &config_path,
            &config_json.to_string(),
            "write process port host config",
        );
        config_path
    }

    fn write_sink_port_pipeline(dir: &std::path::Path) -> std::path::PathBuf {
        let input = create_csv(dir, "input.csv", &basic_uppercase_input_csv());
        let config = PipelineConfig {
            input_path: input,
            output_path: dir.join("unused.parquet"),
            input_format: "csv".to_string(),
            output_format: "parquet".to_string(),
            delimiter: Some(",".to_string()),
            nodes: vec![uppercase_node()],
        };
        let ncl = build_pipeline_ncl(&config);
        let sink_endpoint = format!(
            "    sink_endpoint = {{ provider = {PORT_PROVIDER_NAME:?}, endpoint = {PORT_ENDPOINT_NAME:?}, params = {{ as_of = {PORT_AS_OF_VALUE:?} }} }},"
        );
        let rewritten = ncl
            .lines()
            .filter(|line| !line.trim_start().starts_with("output_file = "))
            .map(|line| {
                if line.trim_start().starts_with("output_format = ") {
                    format!("{sink_endpoint}\n{line}")
                } else {
                    line.to_string()
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        let pipeline = dir.join("provider-port-pipeline.ncl");
        write_text(&pipeline, &rewritten, "write provider port pipeline");
        pipeline
    }

    #[test]
    fn runner_provider_port_surfaces_redacted_sink_metadata_and_replays_identically() {
        let dir = temp_dir();
        let output_hash = process_port_blake3_hex(b"verdict-summary-v1");
        let diagnostics = r#"[{"severity":"info","code":"dry_run_summary","message":"evaluated=3 passed=3 failed=0","path":null},{"severity":"warning","code":"rule_notice","message":"advisory check on row 1","path":"rows[1].name"}]"#;
        let script = write_port_script(
            dir.path(),
            "mock-port.sh",
            "succeeded",
            "redacted:MockValidator:verdict",
            &output_hash,
            diagnostics,
        );
        let port_config = write_port_host_config(dir.path(), &script);
        let pipeline = write_sink_port_pipeline(dir.path());
        let report_1 = dir.path().join("report-1.json");
        let receipt_1 = dir.path().join("receipt-1.json");
        let report_2 = dir.path().join("report-2.json");
        let receipt_2 = dir.path().join("receipt-2.json");

        for (report_path, receipt_path) in [(&report_1, &receipt_1), (&report_2, &receipt_2)] {
            let result = runner()
                .args([
                    "--pipeline",
                    pipeline.utf8_or_abort("pipeline path"),
                    "--provider-port",
                    port_config.utf8_or_abort("provider port config path"),
                    "--report-json",
                    report_path.utf8_or_abort("report path"),
                    "--audit-receipt",
                    receipt_path.utf8_or_abort("receipt path"),
                    "--execution-timestamp",
                    FIXED_EXECUTION_TIMESTAMP,
                ])
                .output_or_abort("run provider-port pipeline");
            assert_eq!(
                result.status.code(),
                Some(0),
                "stderr={}",
                String::from_utf8_lossy(&result.stderr)
            );
        }

        let receipt_text_1 = read_text(&receipt_1, "read first audit receipt");
        let receipt_text_2 = read_text(&receipt_2, "read second audit receipt");
        assert_eq!(
            receipt_text_1, receipt_text_2,
            "fixed-timestamp provider-port audit receipt must replay byte-identically"
        );

        let receipt_json: serde_json::Value =
            must_ok(serde_json::from_str(&receipt_text_1), "parse audit receipt");
        let report_json: serde_json::Value = must_ok(
            serde_json::from_str(&read_text(&report_1, "read report json")),
            "parse report json",
        );

        assert_eq!(report_json["status"], "success");
        assert_eq!(report_json["receipt"]["available"], true);
        assert_eq!(report_json["receipt"]["kind"], "success");
        assert_eq!(report_json["receipt"]["id"], receipt_json["run_id"]);

        for (label, doc) in [("audit_receipt", &receipt_json), ("report_json", &report_json)] {
            let sinks = must_some(
                doc["provider_sinks"].as_array(),
                "provider_sinks should be an array",
            );
            assert_eq!(sinks.len(), 1, "{label}: expected 1 provider sink receipt");
            let sink = &sinks[0];
            assert_eq!(sink["provider"], PORT_PROVIDER_NAME, "{label}");
            assert_eq!(sink["operation"], PORT_ENDPOINT_NAME, "{label}");
            assert_eq!(sink["status"], "succeeded", "{label}");
            assert_eq!(
                sink["endpoint_ref"], "redacted:MockValidator:verdict",
                "{label}"
            );
            assert_eq!(sink["output_data_hash"], output_hash, "{label}");
            assert_eq!(sink["diagnostics"][0]["severity"], "info", "{label}");
            assert_eq!(sink["diagnostics"][0]["code"], "dry_run_summary", "{label}");
            assert_eq!(
                sink["diagnostics"][0]["message"], "evaluated=3 passed=3 failed=0",
                "{label}"
            );
            assert_eq!(sink["diagnostics"][1]["severity"], "warning", "{label}");
            assert_eq!(sink["diagnostics"][1]["code"], "rule_notice", "{label}");
            assert_eq!(sink["diagnostics"][1]["path"], "rows[1].name", "{label}");
        }
    }

    #[test]
    fn runner_rejects_provider_port_and_provider_root_together() {
        let dir = temp_dir();
        let root = dir.path().join("provider-root");
        must_ok(std::fs::create_dir(&root), "create provider root");
        let output_hash = process_port_blake3_hex(b"unused");
        let script = write_port_script(
            dir.path(),
            "conflict-port.sh",
            "succeeded",
            "redacted:MockValidator:verdict",
            &output_hash,
            "[]",
        );
        let port_config = write_port_host_config(dir.path(), &script);
        let pipeline = write_sink_port_pipeline(dir.path());
        let report_path = dir.path().join("conflict-report.json");

        let result = runner()
            .args([
                "--pipeline",
                pipeline.utf8_or_abort("pipeline path"),
                "--provider-root",
                root.utf8_or_abort("provider root path"),
                "--provider-port",
                port_config.utf8_or_abort("provider port config path"),
                "--report-json",
                report_path.utf8_or_abort("report path"),
            ])
            .output_or_abort("run conflicting provider host flags");

        assert_eq!(
            result.status.code(),
            Some(CONFIG_EXIT_CODE),
            "combining --provider-root and --provider-port must exit 3: stderr={}",
            String::from_utf8_lossy(&result.stderr)
        );
        let report_json: serde_json::Value = must_ok(
            serde_json::from_str(&read_text(&report_path, "read conflict report")),
            "parse conflict report",
        );
        assert_error_report_json_schema(&report_json);
        let message = must_some(
            report_json["error"]["message"].as_str(),
            "conflict error message",
        );
        assert!(
            message.contains("cannot be combined"),
            "error must explain flag exclusivity: {message}"
        );
    }

    #[test]
    fn runner_provider_port_failed_status_exits_4_and_retains_redacted_diagnostics() {
        let dir = temp_dir();
        let output_hash = process_port_blake3_hex(b"failed-verdict-v1");
        let diagnostics = r#"[{"severity":"error","code":"rule_failed","message":"row index 0 failed rule R001","path":"rows[0].amount"},{"severity":"info","code":"dry_run_summary","message":"evaluated=2 passed=1 failed=1","path":null}]"#;
        let script = write_port_script(
            dir.path(),
            "failing-port.sh",
            "failed",
            "redacted:MockValidator:verdict",
            &output_hash,
            diagnostics,
        );
        let port_config = write_port_host_config(dir.path(), &script);
        let pipeline = write_sink_port_pipeline(dir.path());
        let report_path = dir.path().join("failure-report.json");
        let receipt_path = dir.path().join("failure-receipt.json");

        let result = runner()
            .args([
                "--pipeline",
                pipeline.utf8_or_abort("pipeline path"),
                "--provider-port",
                port_config.utf8_or_abort("provider port config path"),
                "--report-json",
                report_path.utf8_or_abort("report path"),
                "--audit-receipt",
                receipt_path.utf8_or_abort("receipt path"),
                "--execution-timestamp",
                FIXED_EXECUTION_TIMESTAMP,
            ])
            .output_or_abort("run failing provider-port pipeline");

        assert_eq!(
            result.status.code(),
            Some(RUNTIME_FAILURE_EXIT_CODE),
            "port status=failed must exit 4: stderr={}",
            String::from_utf8_lossy(&result.stderr)
        );

        let receipt_json: serde_json::Value = must_ok(
            serde_json::from_str(&read_text(&receipt_path, "read failure audit receipt")),
            "parse failure audit receipt",
        );
        let report_json: serde_json::Value = must_ok(
            serde_json::from_str(&read_text(&report_path, "read failure report")),
            "parse failure report",
        );

        assert_eq!(receipt_json["failed_phase"], "sink");
        assert_eq!(report_json["status"], "error");
        assert_eq!(report_json["receipt"]["available"], true);
        assert_eq!(report_json["receipt"]["kind"], "failure");
        assert_eq!(report_json["receipt"]["failed_phase"], "sink");

        for (label, doc) in [("audit_receipt", &receipt_json), ("report_json", &report_json)] {
            let sinks = must_some(
                doc["provider_sinks"].as_array(),
                "failure provider_sinks should be an array",
            );
            assert_eq!(sinks.len(), 1, "{label}");
            let sink = &sinks[0];
            assert_eq!(sink["provider"], PORT_PROVIDER_NAME, "{label}");
            assert_eq!(sink["operation"], PORT_ENDPOINT_NAME, "{label}");
            assert_eq!(sink["status"], "failed", "{label}");
            assert_eq!(
                sink["endpoint_ref"], "redacted:MockValidator:verdict",
                "{label}"
            );
            assert_eq!(sink["output_data_hash"], output_hash, "{label}");
            assert_eq!(sink["diagnostics"][0]["severity"], "error", "{label}");
            assert_eq!(sink["diagnostics"][0]["code"], "rule_failed", "{label}");
            assert_eq!(
                sink["diagnostics"][0]["message"], "row index 0 failed rule R001",
                "{label}"
            );
            assert_eq!(sink["diagnostics"][0]["path"], "rows[0].amount", "{label}");
            assert_eq!(sink["diagnostics"][1]["code"], "dry_run_summary", "{label}");
        }
    }

    #[test]
    fn runner_provider_port_redacts_inline_credentials_and_private_paths_in_diagnostics() {
        let dir = temp_dir();
        let output_hash = process_port_blake3_hex(b"secret-bearing-verdict");
        let diagnostics = r#"[{"severity":"error","code":"auth_debug","message":"Authorization: Bearer super-secret-jwt-999","path":"/home/operator/.secrets/key.pem"},{"severity":"warning","code":"conn_hint","message":"failed with password=topsecretpassword123","path":"https://bob:pw123@internal.example/export"},{"severity":"info","code":"dry_run_summary","message":"evaluated=2 passed=2 failed=0","path":null}]"#;
        let script = write_port_script(
            dir.path(),
            "leaky-port.sh",
            "succeeded",
            "https://alice:hunter2@tenant.example/api",
            &output_hash,
            diagnostics,
        );
        let port_config = write_port_host_config(dir.path(), &script);
        let pipeline = write_sink_port_pipeline(dir.path());
        let report_path = dir.path().join("redacted-report.json");
        let receipt_path = dir.path().join("redacted-receipt.json");

        let result = runner()
            .args([
                "--pipeline",
                pipeline.utf8_or_abort("pipeline path"),
                "--provider-port",
                port_config.utf8_or_abort("provider port config path"),
                "--report-json",
                report_path.utf8_or_abort("report path"),
                "--audit-receipt",
                receipt_path.utf8_or_abort("receipt path"),
                "--execution-timestamp",
                FIXED_EXECUTION_TIMESTAMP,
            ])
            .output_or_abort("run leaky provider-port pipeline");

        assert_eq!(
            result.status.code(),
            Some(0),
            "stderr={}",
            String::from_utf8_lossy(&result.stderr)
        );

        let receipt_text = read_text(&receipt_path, "read redacted audit receipt");
        let report_text = read_text(&report_path, "read redacted report");
        let stderr_text = String::from_utf8_lossy(&result.stderr);
        let stdout_text = String::from_utf8_lossy(&result.stdout);

        for secret in [
            "hunter2",
            "tenant.example",
            "super-secret-jwt-999",
            "key.pem",
            "topsecretpassword123",
            "pw123",
            "internal.example",
        ] {
            assert!(
                !receipt_text.contains(secret),
                "audit receipt must not leak {secret}: {receipt_text}"
            );
            assert!(
                !report_text.contains(secret),
                "report json must not leak {secret}: {report_text}"
            );
            assert!(
                !stderr_text.contains(secret),
                "stderr must not leak {secret}: {stderr_text}"
            );
            assert!(
                !stdout_text.contains(secret),
                "stdout must not leak {secret}: {stdout_text}"
            );
        }

        let receipt_json: serde_json::Value =
            must_ok(serde_json::from_str(&receipt_text), "parse redacted receipt");
        let report_json: serde_json::Value =
            must_ok(serde_json::from_str(&report_text), "parse redacted report");

        for (label, doc) in [("audit_receipt", &receipt_json), ("report_json", &report_json)] {
            let sink = &doc["provider_sinks"][0];
            let endpoint_ref = must_some(
                sink["endpoint_ref"].as_str(),
                "redacted endpoint_ref string",
            );
            assert!(
                endpoint_ref.starts_with("redacted:provider_endpoint:"),
                "{label}: expected redacted endpoint ref, got {endpoint_ref}"
            );
            assert_eq!(
                sink["diagnostics"][0]["message"], "redacted:sensitive_diagnostic",
                "{label}"
            );
            assert_eq!(
                sink["diagnostics"][0]["path"], "redacted:sensitive_diagnostic",
                "{label}"
            );
            assert_eq!(
                sink["diagnostics"][1]["message"], "redacted:sensitive_diagnostic",
                "{label}"
            );
            assert_eq!(
                sink["diagnostics"][1]["path"], "redacted:sensitive_diagnostic",
                "{label}"
            );
            assert_eq!(
                sink["diagnostics"][2]["code"], "dry_run_summary",
                "{label}"
            );
            assert_eq!(
                sink["diagnostics"][2]["message"], "evaluated=2 passed=2 failed=0",
                "{label}"
            );
        }
    }

    #[test]
    fn runner_provider_port_file_backed_handoff_cleans_up_and_replays_without_path_leaks() {
        let dir = temp_dir();
        let handoff_dir = dir.path().join("handoff");
        must_ok(std::fs::create_dir(&handoff_dir), "create handoff dir");
        must_ok(
            std::fs::set_permissions(&handoff_dir, std::fs::Permissions::from_mode(0o700)),
            "chmod 0700 handoff dir",
        );
        let handoff_dir = must_ok(
            std::fs::canonicalize(&handoff_dir),
            "canonicalize handoff dir",
        );
        let seen_ref_path = dir.path().join("seen-artifact-ref.txt");
        let output_hash = process_port_blake3_hex(b"file-handoff-verdict-v1");
        let params_hash = process_port_blake3_hex(
            br#"{"as_of":{"type":"string","value":"2026-08-15"}}"#,
        );
        let script_text = format!(
            r#"#!/bin/sh
IFS= read -r req
case "$req" in
  *'"op":"manifest"'*)
    printf '%s' '{{"kind":"manifest","protocol_version":"{proto}","manifest":{{"abi_version":"seaglass.plugin-abi.v1","provider":{{"name":"{provider}","version":"0.1.0","display_name":"Mock Validator","description":"File handoff test double","adapter":"process","capabilities":["sink_write","process_spawn"]}},"operations":[],"source_endpoints":[],"sink_endpoints":[{{"name":"{endpoint}","mode":"sink","display_name":"Dry Run","description":"Validate records offline","parameter_schema":{{"fields":[{{"name":"as_of","value_type":{{"type":"string"}},"required":true,"description":"Explicit as-of date","default_value":null}}],"allow_extra":false}},"table_schema":{{"type":"any"}},"capabilities":["sink_write","process_spawn"],"sink_declaration":{{"mode":"dry_run_only","supports_dry_run":true,"requires_idempotency_key":false,"supports_retry":false,"supports_transactional_commit":false,"supports_rollback":false,"idempotency_key_scope":null}}}}]}}}}'
    ;;
  *'"op":"plan_sink"'*)
    printf '%s' '{{"kind":"plan_sink","protocol_version":"{proto}","facts":{{"target":{{"kind":"external_process","identity":"redacted:MockValidator:dry_run","authority_ref":"redacted:Mock:ignored"}},"format":"parquet","write_mode":"dry_run","allow_overwrite":false,"require_idempotency":false,"idempotency_key":null,"supports_retry":false,"timeout_millis":5000,"transaction_ref":null,"bounds":{{"max_rows":500,"max_bytes":65536}},"accepted_schema_columns":[],"redaction_fields":["as_of"]}}}}'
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
    if [ ! -f "$ref_path" ] || [ ! -s "$ref_path" ]; then
      printf '%s' '{{"kind":"error","protocol_version":"{proto}","code":"invalid_parameters","message":"artifact_ref file missing or empty"}}'
      exit 0
    fi
    printf '%s' "$ref_path" > "{seen_ref}"
    after_hash="${{req#*\"data_hash\":\"}}"
    input_hash="${{after_hash%%\"*}}"
    printf '%s' '{{"kind":"invoke_sink","protocol_version":"{proto}","receipt":{{"provider":"{provider}","provider_version":"0.1.0","abi_version":"seaglass.plugin-abi.v1","operation":"{endpoint}","mode":"sink_write","product_kind":"sink_provider","artifact_fingerprint":null,"manifest_fingerprint":null,"policy_fingerprint":null,"runtime_budget_identity":null,"adapter_fingerprint":null,"params_hash":"{params_hash}","input_schema_hash":null,"input_data_hash":"'"$input_hash"'","plan_hash":null,"runner_hash":null,"output_schema_hash":null,"output_data_hash":"{output_hash}","capabilities_used":["sink_write","process_spawn"],"cache_decision":"not_eligible","cache_denial_reason":"authority_bearing_capability_requires_explicit_policy","endpoint_ref":"redacted:MockValidator:verdict","credential_ref_hash":null,"idempotency_key":null,"transaction_ref":null,"status":"succeeded","diagnostics":[{{"severity":"info","code":"dry_run_summary","message":"handoff=ok","path":null}}]}}}}'
    ;;
  *)
    printf '%s' '{{"kind":"error","protocol_version":"{proto}","code":"unsupported_operation","message":"unexpected request"}}'
    ;;
esac
"#,
            proto = PROCESS_PORT_PROTOCOL_VERSION,
            provider = PORT_PROVIDER_NAME,
            endpoint = PORT_ENDPOINT_NAME,
            seen_ref = seen_ref_path.utf8_or_abort("seen ref path"),
            params_hash = params_hash,
            output_hash = output_hash,
        );
        let script_path = dir.path().join("handoff-port.sh");
        write_text(&script_path, &script_text, "write handoff port script");
        must_ok(
            std::fs::set_permissions(&script_path, std::fs::Permissions::from_mode(0o700)),
            "chmod handoff port script",
        );

        let handoff_dir_str = must_some(handoff_dir.to_str(), "handoff dir path");
        let config_path = dir.path().join("handoff-port.json");
        let config_json = serde_json::json!({
            "schema_version": PROCESS_PORT_HOST_CONFIG_SCHEMA_VERSION,
            "executable": script_path.utf8_or_abort("script path"),
            "args": [],
            "timeout_ms": 5000,
            "max_response_bytes": 131_072,
            "max_rows": 1000,
            "max_payload_bytes": 1_048_576,
            "allowed_capabilities": ["sink_write", "process_spawn"],
            "handoff_dir": handoff_dir_str,
            "inline_payload_threshold_bytes": 0
        });
        write_text(&config_path, &config_json.to_string(), "write handoff config");

        let pipeline = write_sink_port_pipeline(dir.path());
        let report_1 = dir.path().join("handoff-report-1.json");
        let receipt_1 = dir.path().join("handoff-receipt-1.json");
        let report_2 = dir.path().join("handoff-report-2.json");
        let receipt_2 = dir.path().join("handoff-receipt-2.json");

        for (report_path, receipt_path) in [(&report_1, &receipt_1), (&report_2, &receipt_2)] {
            let result = runner()
                .args([
                    "--pipeline",
                    pipeline.utf8_or_abort("pipeline path"),
                    "--provider-port",
                    config_path.utf8_or_abort("config path"),
                    "--report-json",
                    report_path.utf8_or_abort("report path"),
                    "--audit-receipt",
                    receipt_path.utf8_or_abort("receipt path"),
                    "--execution-timestamp",
                    FIXED_EXECUTION_TIMESTAMP,
                ])
                .output_or_abort("run file-backed handoff pipeline");
            assert_eq!(
                result.status.code(),
                Some(0),
                "stderr={}",
                String::from_utf8_lossy(&result.stderr)
            );
            let stdout_text = String::from_utf8_lossy(&result.stdout);
            let stderr_text = String::from_utf8_lossy(&result.stderr);
            assert!(!stdout_text.contains(handoff_dir_str));
            assert!(!stderr_text.contains(handoff_dir_str));
        }

        let observed_ref = read_text(&seen_ref_path, "read observed artifact_ref");
        let observed_path = std::path::PathBuf::from(&observed_ref);
        assert!(observed_path.is_absolute());
        assert!(!observed_path.exists(), "handoff file must be deleted after run");
        assert_eq!(
            must_ok(std::fs::read_dir(&handoff_dir), "read handoff dir").count(),
            0,
            "handoff_dir must be empty after run"
        );

        let receipt_text_1 = read_text(&receipt_1, "read first handoff receipt");
        let receipt_text_2 = read_text(&receipt_2, "read second handoff receipt");
        let report_text_1 = read_text(&report_1, "read first handoff report");
        assert_eq!(receipt_text_1, receipt_text_2, "receipt must replay identically");

        for leaked in [observed_ref.as_str(), handoff_dir_str] {
            assert!(!receipt_text_1.contains(leaked), "receipt leaked {leaked}");
            assert!(!report_text_1.contains(leaked), "report leaked {leaked}");
        }
    }
}
