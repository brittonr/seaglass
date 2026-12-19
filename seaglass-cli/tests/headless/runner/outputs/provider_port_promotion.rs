#[cfg(unix)]
mod provider_port_promotion_e2e {
    use super::*;
    use seaglass_registry_model::{
        process_port_blake3_hex, PROCESS_PORT_HOST_CONFIG_SCHEMA_VERSION,
        PROCESS_PORT_PROTOCOL_VERSION,
    };
    use std::os::unix::fs::PermissionsExt;

    const RUNTIME_FAILURE_EXIT_CODE: i32 = 4;
    const PROMOTE_PROVIDER_NAME: &str = "mock-promoter";
    const PROMOTE_ENDPOINT_NAME: &str = "promote_batch";
    const PROMOTE_BATCH_ID: &str = "batch-2026-08-15";

    fn json_opt_str(value: Option<&str>) -> String {
        match value {
            Some(text) => serde_json::to_string(text).expect("encode json string"),
            None => "null".to_string(),
        }
    }

    fn write_promotion_port_script(
        dir: &std::path::Path,
        name: &str,
        plan_idempotency_key: &str,
        plan_transaction_ref: Option<&str>,
        receipt_idempotency_key: Option<&str>,
        receipt_transaction_ref: Option<&str>,
        output_hash: &str,
    ) -> std::path::PathBuf {
        let params_hash = process_port_blake3_hex(
            br#"{"batch_id":{"type":"string","value":"batch-2026-08-15"},"batch_size":{"type":"i64","value":25}}"#,
        );
        let plan_idem_json = json_opt_str(Some(plan_idempotency_key));
        let plan_txn_json = json_opt_str(plan_transaction_ref);
        let rcpt_idem_json = json_opt_str(receipt_idempotency_key);
        let rcpt_txn_json = json_opt_str(receipt_transaction_ref);
        let script = format!(
            r#"#!/bin/sh
IFS= read -r req
case "$req" in
  *'"op":"manifest"'*)
    printf '%s' '{{"kind":"manifest","protocol_version":"{proto}","manifest":{{"abi_version":"seaglass.plugin-abi.v1","provider":{{"name":"{provider}","version":"0.1.0","display_name":"Mock Promoter","description":"Vendor-neutral promotion process port test double","adapter":"process","capabilities":["sink_write","process_spawn"]}},"operations":[],"source_endpoints":[],"sink_endpoints":[{{"name":"{endpoint}","mode":"sink","display_name":"Promote Batch","description":"Create-mode idempotent promotion sink","parameter_schema":{{"fields":[{{"name":"batch_id","value_type":{{"type":"string"}},"required":true,"description":"Batch identifier","default_value":null}},{{"name":"batch_size","value_type":{{"type":"integer"}},"required":true,"description":"Batch size","default_value":null}}],"allow_extra":false}},"table_schema":{{"type":"any"}},"capabilities":["sink_write","process_spawn"],"sink_declaration":{{"mode":"create_or_overwrite","supports_dry_run":true,"requires_idempotency_key":true,"supports_retry":false,"supports_transactional_commit":false,"supports_rollback":false,"idempotency_key_scope":"batch"}}}}]}}}}'
    ;;
  *'"op":"plan_sink"'*)
    printf '%s' '{{"kind":"plan_sink","protocol_version":"{proto}","facts":{{"target":{{"kind":"external_process","identity":"redacted:MockPromoter:promote_batch","authority_ref":"redacted:Mock:ignored"}},"format":"parquet","write_mode":"create","allow_overwrite":false,"require_idempotency":true,"idempotency_key":{plan_idem_json},"supports_retry":false,"timeout_millis":5000,"transaction_ref":{plan_txn_json},"bounds":{{"max_rows":500,"max_bytes":65536}},"accepted_schema_columns":[],"redaction_fields":["batch_id"]}}}}'
    ;;
  *'"op":"invoke_sink"'*)
    after_hash="${{req#*\"data_hash\":\"}}"
    input_hash="${{after_hash%%\"*}}"
    printf '%s' '{{"kind":"invoke_sink","protocol_version":"{proto}","receipt":{{"provider":"{provider}","provider_version":"0.1.0","abi_version":"seaglass.plugin-abi.v1","operation":"{endpoint}","mode":"sink_write","product_kind":"sink_provider","artifact_fingerprint":null,"manifest_fingerprint":null,"policy_fingerprint":null,"runtime_budget_identity":null,"adapter_fingerprint":null,"params_hash":"{params_hash}","input_schema_hash":null,"input_data_hash":"'"$input_hash"'","plan_hash":null,"runner_hash":null,"output_schema_hash":null,"output_data_hash":"{output_hash}","capabilities_used":["sink_write","process_spawn"],"cache_decision":"not_eligible","cache_denial_reason":"authority_bearing_capability_requires_explicit_policy","endpoint_ref":"redacted:MockPromoter:batch","credential_ref_hash":null,"idempotency_key":{rcpt_idem_json},"transaction_ref":{rcpt_txn_json},"status":"succeeded","diagnostics":[{{"severity":"info","code":"promotion_summary","message":"created=2 skipped=0","path":null}}]}}}}'
    ;;
  *)
    printf '%s' '{{"kind":"error","protocol_version":"{proto}","code":"unsupported_operation","message":"unexpected request"}}'
    ;;
esac
"#,
            proto = PROCESS_PORT_PROTOCOL_VERSION,
            provider = PROMOTE_PROVIDER_NAME,
            endpoint = PROMOTE_ENDPOINT_NAME,
            params_hash = params_hash,
            plan_idem_json = plan_idem_json,
            plan_txn_json = plan_txn_json,
            rcpt_idem_json = rcpt_idem_json,
            rcpt_txn_json = rcpt_txn_json,
            output_hash = output_hash,
        );
        let script_path = dir.join(name);
        write_text(&script_path, &script, "write promotion port test double");
        let mut perms = must_ok(std::fs::metadata(&script_path), "script metadata").permissions();
        perms.set_mode(0o700);
        must_ok(
            std::fs::set_permissions(&script_path, perms),
            "chmod promotion port script",
        );
        script_path
    }

    fn write_port_host_config(
        dir: &std::path::Path,
        name: &str,
        script: &std::path::Path,
    ) -> std::path::PathBuf {
        let config_path = dir.join(name);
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
        write_text(&config_path, &config_json.to_string(), "write host config");
        config_path
    }

    fn write_promotion_pipeline(dir: &std::path::Path) -> std::path::PathBuf {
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
            "    sink_endpoint = {{ provider = {PROMOTE_PROVIDER_NAME:?}, endpoint = {PROMOTE_ENDPOINT_NAME:?}, params = {{ batch_id = {PROMOTE_BATCH_ID:?}, batch_size = \"25\" }} }},"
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
        let pipeline = dir.join("promotion-pipeline.ncl");
        write_text(&pipeline, &rewritten, "write promotion pipeline");
        pipeline
    }

    #[test]
    fn runner_provider_port_create_mode_surfaces_idempotency_and_transaction_ref_and_replays() {
        let dir = temp_dir();
        let output_hash = process_port_blake3_hex(b"promotion-create-v1");
        let idem_key = "idem-batch-2026-08-15-001";
        let txn_ref = "txn:promotion:2026-08-15:001";
        let script = write_promotion_port_script(
            dir.path(),
            "promote-create.sh",
            idem_key,
            Some(txn_ref),
            Some(idem_key),
            Some(txn_ref),
            &output_hash,
        );
        let port_config = write_port_host_config(dir.path(), "promote-port.json", &script);
        let pipeline = write_promotion_pipeline(dir.path());
        let report_1 = dir.path().join("promote-report-1.json");
        let receipt_1 = dir.path().join("promote-receipt-1.json");
        let report_2 = dir.path().join("promote-report-2.json");
        let receipt_2 = dir.path().join("promote-receipt-2.json");

        for (report_path, receipt_path) in [(&report_1, &receipt_1), (&report_2, &receipt_2)] {
            let result = runner()
                .args([
                    "--pipeline",
                    pipeline.utf8_or_abort("pipeline path"),
                    "--provider-port",
                    port_config.utf8_or_abort("config path"),
                    "--report-json",
                    report_path.utf8_or_abort("report path"),
                    "--audit-receipt",
                    receipt_path.utf8_or_abort("receipt path"),
                    "--execution-timestamp",
                    FIXED_EXECUTION_TIMESTAMP,
                ])
                .output_or_abort("run promotion provider-port pipeline");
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
            "create-mode promotion audit receipt must replay byte-identically"
        );

        let receipt_json: serde_json::Value =
            must_ok(serde_json::from_str(&receipt_text_1), "parse receipt");
        let report_json: serde_json::Value = must_ok(
            serde_json::from_str(&read_text(&report_1, "read report")),
            "parse report",
        );

        for (label, doc) in [
            ("audit_receipt", &receipt_json),
            ("report_json", &report_json),
        ] {
            let sink = &doc["provider_sinks"][0];
            assert_eq!(sink["provider"], PROMOTE_PROVIDER_NAME, "{label}");
            assert_eq!(sink["operation"], PROMOTE_ENDPOINT_NAME, "{label}");
            assert_eq!(sink["status"], "succeeded", "{label}");
            assert_eq!(sink["idempotency_key"], idem_key, "{label}");
            assert_eq!(sink["transaction_ref"], txn_ref, "{label}");
            assert_eq!(sink["output_data_hash"], output_hash, "{label}");
        }
    }

    #[test]
    fn runner_provider_port_mismatched_or_missing_idempotency_key_exits_4_with_audit_diagnostics() {
        let dir = temp_dir();
        let output_hash = process_port_blake3_hex(b"promotion-mismatch-v1");
        let pipeline = write_promotion_pipeline(dir.path());

        for (case_name, receipt_idem) in [
            ("missing", None),
            ("mismatched", Some("idem-wrong-batch-999")),
        ] {
            let script = write_promotion_port_script(
                dir.path(),
                &format!("promote-{case_name}.sh"),
                "idem-expected-batch-001",
                Some("txn:batch-001"),
                receipt_idem,
                Some("txn:batch-001"),
                &output_hash,
            );
            let port_config =
                write_port_host_config(dir.path(), &format!("promote-{case_name}.json"), &script);
            let report_path = dir.path().join(format!("{case_name}-report.json"));
            let receipt_path = dir.path().join(format!("{case_name}-receipt.json"));

            let result = runner()
                .args([
                    "--pipeline",
                    pipeline.utf8_or_abort("pipeline path"),
                    "--provider-port",
                    port_config.utf8_or_abort("config path"),
                    "--report-json",
                    report_path.utf8_or_abort("report path"),
                    "--audit-receipt",
                    receipt_path.utf8_or_abort("receipt path"),
                    "--execution-timestamp",
                    FIXED_EXECUTION_TIMESTAMP,
                ])
                .output_or_abort("run mismatched/missing idempotency pipeline");
            assert_eq!(
                result.status.code(),
                Some(RUNTIME_FAILURE_EXIT_CODE),
                "{case_name}: expected exit 4, stderr={}",
                String::from_utf8_lossy(&result.stderr)
            );

            let receipt_json: serde_json::Value = must_ok(
                serde_json::from_str(&read_text(&receipt_path, "read failure receipt")),
                "parse failure receipt",
            );
            let report_json: serde_json::Value = must_ok(
                serde_json::from_str(&read_text(&report_path, "read failure report")),
                "parse failure report",
            );
            assert_eq!(receipt_json["failed_phase"], "sink", "{case_name}");
            let error_msg = must_some(receipt_json["error"].as_str(), "failure error text");
            assert!(
                error_msg.contains("idempotency_key"),
                "{case_name}: failure receipt should explain idempotency mismatch: {error_msg}"
            );
            assert_eq!(report_json["status"], "error", "{case_name}");
            for (label, doc) in [
                ("audit_receipt", &receipt_json),
                ("report_json", &report_json),
            ] {
                let sinks = must_some(
                    doc["provider_sinks"].as_array(),
                    "retained failure provider_sinks",
                );
                assert_eq!(sinks.len(), 1, "{case_name}/{label}");
                assert_eq!(
                    sinks[0]["diagnostics"][0]["code"], "promotion_summary",
                    "{case_name}/{label}"
                );
                assert_eq!(
                    sinks[0]["transaction_ref"], "txn:batch-001",
                    "{case_name}/{label}"
                );
            }
        }
    }

    #[test]
    fn runner_provider_port_redacts_unsafe_idempotency_key_and_transaction_ref() {
        let dir = temp_dir();
        let output_hash = process_port_blake3_hex(b"promotion-unsafe-v1");
        let unsafe_idem = "Bearer super-secret-idem-token-999";
        let unsafe_txn = "https://alice:hunter2@tenant.example/tx/42";
        let expected_idem = format!(
            "redacted:provider_idempotency:{}",
            process_port_blake3_hex(unsafe_idem.as_bytes())
        );
        let expected_txn = format!(
            "redacted:provider_transaction:{}",
            process_port_blake3_hex(unsafe_txn.as_bytes())
        );

        let script = write_promotion_port_script(
            dir.path(),
            "promote-leaky.sh",
            unsafe_idem,
            Some(unsafe_txn),
            Some(unsafe_idem),
            Some(unsafe_txn),
            &output_hash,
        );
        let port_config = write_port_host_config(dir.path(), "promote-leaky.json", &script);
        let pipeline = write_promotion_pipeline(dir.path());
        let report_path = dir.path().join("leaky-promote-report.json");
        let receipt_path = dir.path().join("leaky-promote-receipt.json");

        let result = runner()
            .args([
                "--pipeline",
                pipeline.utf8_or_abort("pipeline path"),
                "--provider-port",
                port_config.utf8_or_abort("config path"),
                "--report-json",
                report_path.utf8_or_abort("report path"),
                "--audit-receipt",
                receipt_path.utf8_or_abort("receipt path"),
                "--execution-timestamp",
                FIXED_EXECUTION_TIMESTAMP,
            ])
            .output_or_abort("run leaky promotion pipeline");
        assert_eq!(
            result.status.code(),
            Some(0),
            "stderr={}",
            String::from_utf8_lossy(&result.stderr)
        );

        let receipt_text = read_text(&receipt_path, "read redacted promotion receipt");
        let report_text = read_text(&report_path, "read redacted promotion report");
        let stdout_text = String::from_utf8_lossy(&result.stdout);
        let stderr_text = String::from_utf8_lossy(&result.stderr);

        for secret in [
            "super-secret-idem-token-999",
            "hunter2",
            "tenant.example",
            "alice",
        ] {
            assert!(!receipt_text.contains(secret), "receipt leaked {secret}");
            assert!(!report_text.contains(secret), "report leaked {secret}");
            assert!(!stdout_text.contains(secret), "stdout leaked {secret}");
            assert!(!stderr_text.contains(secret), "stderr leaked {secret}");
        }

        let receipt_json: serde_json::Value =
            must_ok(serde_json::from_str(&receipt_text), "parse receipt");
        let report_json: serde_json::Value =
            must_ok(serde_json::from_str(&report_text), "parse report");

        for (label, doc) in [
            ("audit_receipt", &receipt_json),
            ("report_json", &report_json),
        ] {
            let sink = &doc["provider_sinks"][0];
            assert_eq!(sink["idempotency_key"], expected_idem, "{label}");
            assert_eq!(sink["transaction_ref"], expected_txn, "{label}");
        }
    }
}
