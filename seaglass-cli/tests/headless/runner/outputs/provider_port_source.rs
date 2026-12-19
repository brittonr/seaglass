#[cfg(unix)]
mod provider_port_source_e2e {
    use super::*;
    use polars::prelude::{df, ParquetCompression, ParquetWriter};
    use seaglass_registry_model::{
        encode_standard_base64, process_port_blake3_hex, PROCESS_PORT_HOST_CONFIG_SCHEMA_VERSION,
        PROCESS_PORT_PROTOCOL_VERSION,
    };
    use std::io::Cursor;
    use std::os::unix::fs::PermissionsExt;

    const SOURCE_PROVIDER_NAME: &str = "mock-source";
    const SOURCE_ENDPOINT_NAME: &str = "read_rows";
    const SINK_PROVIDER_NAME: &str = "mock-sink";
    const SINK_ENDPOINT_NAME: &str = "validate_rows";
    const RUNTIME_FAILURE_EXIT_CODE: i32 = 4;

    fn sample_source_parquet() -> (Vec<u8>, String, String, String) {
        let mut frame = df![
            "id" => [1_i64, 2_i64],
            "name" => ["alice", "bob"],
        ]
        .expect("build source test dataframe");
        let mut cursor = Cursor::new(Vec::new());
        ParquetWriter::new(&mut cursor)
            .with_compression(ParquetCompression::Snappy)
            .finish(&mut frame)
            .expect("encode source test parquet");
        let bytes = cursor.into_inner();
        let data_hash = process_port_blake3_hex(&bytes);
        let schema_hash = process_port_blake3_hex(b"id:int64,name:string");
        let b64 = encode_standard_base64(&bytes);
        (bytes, data_hash, schema_hash, b64)
    }

    fn write_executable_script(dir: &std::path::Path, name: &str, body: &str) -> std::path::PathBuf {
        let script_path = dir.join(name);
        write_text(&script_path, body, "write mock port script");
        let mut perms = must_ok(std::fs::metadata(&script_path), "script metadata").permissions();
        perms.set_mode(0o700);
        must_ok(
            std::fs::set_permissions(&script_path, perms),
            "chmod mock port script",
        );
        script_path
    }

    fn write_source_port_script(
        dir: &std::path::Path,
        name: &str,
        status: &str,
        endpoint_ref: &str,
        diagnostics_json: &str,
    ) -> (std::path::PathBuf, String) {
        let (bytes, data_hash, schema_hash, b64) = sample_source_parquet();
        // BTreeMap key order: entity, include_inactive, limit
        let params_hash = process_port_blake3_hex(
            br#"{"entity":{"type":"string","value":"records"},"include_inactive":{"type":"bool","value":false},"limit":{"type":"i64","value":10}}"#,
        );
        let script = format!(
            r#"#!/bin/sh
IFS= read -r req
case "$req" in
  *'"op":"manifest"'*)
    printf '%s' '{{"kind":"manifest","protocol_version":"{proto}","manifest":{{"abi_version":"seaglass.plugin-abi.v1","provider":{{"name":"{provider}","version":"0.1.0","display_name":"Mock Source","description":"Vendor-neutral source port test double","adapter":"process","capabilities":["source_read","process_spawn"]}},"operations":[],"source_endpoints":[{{"name":"{endpoint}","mode":"source","display_name":"Read Rows","description":"Emit deterministic Parquet rows","parameter_schema":{{"fields":[{{"name":"entity","value_type":{{"type":"string"}},"required":true,"description":"Entity class","default_value":null}},{{"name":"limit","value_type":{{"type":"integer"}},"required":false,"description":"Row limit","default_value":null}},{{"name":"include_inactive","value_type":{{"type":"boolean"}},"required":false,"description":"Include inactive rows","default_value":null}}],"allow_extra":false}},"table_schema":{{"type":"any"}},"capabilities":["source_read","process_spawn"],"sink_declaration":null}}],"sink_endpoints":[]}}}}'
    ;;
  *'"op":"invoke_source"'*)
    printf '%s' '{{"kind":"invoke_source","protocol_version":"{proto}","output":{{"format":"parquet","bytes_base64":"{b64}","row_count":2,"byte_count":{byte_count},"schema_hash":"{schema_hash}","data_hash":"{data_hash}"}},"output_schema":{{"fields":[{{"name":"id","data_type":{{"type":"int64"}},"nullable":false}},{{"name":"name","data_type":{{"type":"utf8"}},"nullable":false}}]}},"receipt":{{"provider":"{provider}","provider_version":"0.1.0","abi_version":"seaglass.plugin-abi.v1","operation":"{endpoint}","mode":"source_read","product_kind":"source_provider","artifact_fingerprint":null,"manifest_fingerprint":null,"policy_fingerprint":null,"runtime_budget_identity":null,"adapter_fingerprint":null,"params_hash":"{params_hash}","input_schema_hash":null,"input_data_hash":null,"plan_hash":null,"runner_hash":null,"output_schema_hash":"{schema_hash}","output_data_hash":"{data_hash}","capabilities_used":["source_read","process_spawn"],"cache_decision":"not_eligible","cache_denial_reason":"authority_bearing_capability_requires_explicit_policy","endpoint_ref":"{endpoint_ref}","credential_ref_hash":null,"idempotency_key":null,"transaction_ref":null,"status":"{status}","diagnostics":{diagnostics_json}}}}}'
    ;;
  *)
    printf '%s' '{{"kind":"error","protocol_version":"{proto}","code":"unsupported_operation","message":"unexpected request"}}'
    ;;
esac
"#,
            proto = PROCESS_PORT_PROTOCOL_VERSION,
            provider = SOURCE_PROVIDER_NAME,
            endpoint = SOURCE_ENDPOINT_NAME,
            b64 = b64,
            byte_count = bytes.len(),
            schema_hash = schema_hash,
            data_hash = data_hash,
            params_hash = params_hash,
            endpoint_ref = endpoint_ref,
            status = status,
            diagnostics_json = diagnostics_json,
        );
        (write_executable_script(dir, name, &script), data_hash)
    }

    fn write_sink_port_script(
        dir: &std::path::Path,
        name: &str,
        output_hash: &str,
    ) -> std::path::PathBuf {
        // BTreeMap key order: as_of, max_errors, strict
        let params_hash = process_port_blake3_hex(
            br#"{"as_of":{"type":"string","value":"2026-08-15"},"max_errors":{"type":"i64","value":0},"strict":{"type":"bool","value":true}}"#,
        );
        let script = format!(
            r#"#!/bin/sh
IFS= read -r req
case "$req" in
  *'"op":"manifest"'*)
    printf '%s' '{{"kind":"manifest","protocol_version":"{proto}","manifest":{{"abi_version":"seaglass.plugin-abi.v1","provider":{{"name":"{provider}","version":"0.1.0","display_name":"Mock Sink","description":"Vendor-neutral sink port test double","adapter":"process","capabilities":["sink_write","process_spawn"]}},"operations":[],"source_endpoints":[],"sink_endpoints":[{{"name":"{endpoint}","mode":"sink","display_name":"Validate Rows","description":"Validate records offline","parameter_schema":{{"fields":[{{"name":"as_of","value_type":{{"type":"string"}},"required":true,"description":"Explicit as-of date","default_value":null}},{{"name":"max_errors","value_type":{{"type":"integer"}},"required":false,"description":"Error ceiling","default_value":null}},{{"name":"strict","value_type":{{"type":"boolean"}},"required":false,"description":"Strict validation mode","default_value":null}}],"allow_extra":false}},"table_schema":{{"type":"any"}},"capabilities":["sink_write","process_spawn"],"sink_declaration":{{"mode":"dry_run_only","supports_dry_run":true,"requires_idempotency_key":false,"supports_retry":false,"supports_transactional_commit":false,"supports_rollback":false,"idempotency_key_scope":null}}}}]}}}}'
    ;;
  *'"op":"plan_sink"'*)
    printf '%s' '{{"kind":"plan_sink","protocol_version":"{proto}","facts":{{"target":{{"kind":"external_process","identity":"redacted:MockSink:validate_rows","authority_ref":"redacted:Mock:ignored"}},"format":"parquet","write_mode":"dry_run","allow_overwrite":false,"require_idempotency":false,"idempotency_key":null,"supports_retry":false,"timeout_millis":5000,"transaction_ref":null,"bounds":{{"max_rows":500,"max_bytes":65536}},"accepted_schema_columns":[],"redaction_fields":["as_of"]}}}}'
    ;;
  *'"op":"invoke_sink"'*)
    after_hash="${{req#*\"data_hash\":\"}}"
    input_hash="${{after_hash%%\"*}}"
    printf '%s' '{{"kind":"invoke_sink","protocol_version":"{proto}","receipt":{{"provider":"{provider}","provider_version":"0.1.0","abi_version":"seaglass.plugin-abi.v1","operation":"{endpoint}","mode":"sink_write","product_kind":"sink_provider","artifact_fingerprint":null,"manifest_fingerprint":null,"policy_fingerprint":null,"runtime_budget_identity":null,"adapter_fingerprint":null,"params_hash":"{params_hash}","input_schema_hash":null,"input_data_hash":"'"$input_hash"'","plan_hash":null,"runner_hash":null,"output_schema_hash":null,"output_data_hash":"{output_hash}","capabilities_used":["sink_write","process_spawn"],"cache_decision":"not_eligible","cache_denial_reason":"authority_bearing_capability_requires_explicit_policy","endpoint_ref":"redacted:MockSink:verdict","credential_ref_hash":null,"idempotency_key":null,"transaction_ref":null,"status":"succeeded","diagnostics":[{{"severity":"info","code":"sink_summary","message":"evaluated=2 passed=2 failed=0","path":null}}]}}}}'
    ;;
  *)
    printf '%s' '{{"kind":"error","protocol_version":"{proto}","code":"unsupported_operation","message":"unexpected request"}}'
    ;;
esac
"#,
            proto = PROCESS_PORT_PROTOCOL_VERSION,
            provider = SINK_PROVIDER_NAME,
            endpoint = SINK_ENDPOINT_NAME,
            params_hash = params_hash,
            output_hash = output_hash,
        );
        write_executable_script(dir, name, &script)
    }

    fn write_port_config(
        dir: &std::path::Path,
        filename: &str,
        script: &std::path::Path,
        capabilities: &[&str],
    ) -> std::path::PathBuf {
        let config_path = dir.join(filename);
        let config_json = serde_json::json!({
            "schema_version": PROCESS_PORT_HOST_CONFIG_SCHEMA_VERSION,
            "executable": script.utf8_or_abort("script path should be UTF-8"),
            "args": [],
            "timeout_ms": 5000,
            "max_response_bytes": 131_072,
            "max_rows": 1000,
            "max_payload_bytes": 1_048_576,
            "allowed_capabilities": capabilities,
        });
        write_text(&config_path, &config_json.to_string(), "write port config");
        config_path
    }

    #[test]
    fn runner_provider_port_source_to_local_file_with_typed_scalar_params() {
        let dir = temp_dir();
        let diagnostics = r#"[{"severity":"info","code":"source_summary","message":"rows=2 columns=2","path":null}]"#;
        let (script, source_hash) = write_source_port_script(
            dir.path(),
            "mock-source.sh",
            "succeeded",
            "redacted:MockSource:rows",
            diagnostics,
        );
        let source_config = write_port_config(
            dir.path(),
            "source-port.json",
            &script,
            &["source_read", "process_spawn"],
        );
        let output_csv = dir.path().join("out.csv");
        let pipeline = dir.path().join("source-to-file.ncl");
        let ncl = format!(
            r#"{{
  version = "0.1.0",
  io = {{
    source_endpoint = {{
      provider = "{SOURCE_PROVIDER_NAME}",
      endpoint = "{SOURCE_ENDPOINT_NAME}",
      params = {{
        entity = "records",
        limit = 10,
        include_inactive = false,
      }},
    }},
    output_file = {output_file:?},
    output_format = "csv",
  }},
  pipeline = [
    {{
      id = "upper",
      name = "Uppercase Name",
      transformations = [
        {{ type = "UpperCase", column = "name", output_mode = "replace" }},
      ],
    }},
  ],
}}"#,
            output_file = output_csv.utf8_or_abort("output path"),
        );
        write_text(&pipeline, &ncl, "write source-to-file pipeline");

        let report_path = dir.path().join("report.json");
        let receipt_path = dir.path().join("receipt.json");
        let result = runner()
            .args([
                "--pipeline",
                pipeline.utf8_or_abort("pipeline path"),
                "--provider-port",
                source_config.utf8_or_abort("source port config"),
                "--report-json",
                report_path.utf8_or_abort("report path"),
                "--audit-receipt",
                receipt_path.utf8_or_abort("receipt path"),
                "--execution-timestamp",
                FIXED_EXECUTION_TIMESTAMP,
            ])
            .output_or_abort("run source-to-file provider-port pipeline");
        assert_eq!(
            result.status.code(),
            Some(0),
            "stderr={}",
            String::from_utf8_lossy(&result.stderr)
        );

        let csv_text = read_text(&output_csv, "read local CSV output");
        assert!(csv_text.contains("ALICE"), "expected uppercased row: {csv_text}");
        assert!(csv_text.contains("BOB"), "expected uppercased row: {csv_text}");

        let report_json: serde_json::Value = must_ok(
            serde_json::from_str(&read_text(&report_path, "read report")),
            "parse report",
        );
        let receipt_json: serde_json::Value = must_ok(
            serde_json::from_str(&read_text(&receipt_path, "read receipt")),
            "parse receipt",
        );
        for (label, doc) in [("report", &report_json), ("receipt", &receipt_json)] {
            assert!(doc.get("provider_sinks").is_none(), "{label}: no sinks");
            let sources = must_some(doc["provider_sources"].as_array(), "provider_sources array");
            assert_eq!(sources.len(), 1, "{label}");
            assert_eq!(sources[0]["provider"], SOURCE_PROVIDER_NAME, "{label}");
            assert_eq!(sources[0]["operation"], SOURCE_ENDPOINT_NAME, "{label}");
            assert_eq!(sources[0]["status"], "succeeded", "{label}");
            assert_eq!(sources[0]["endpoint_ref"], "redacted:MockSource:rows", "{label}");
            assert_eq!(sources[0]["output_data_hash"], source_hash, "{label}");
            assert_eq!(sources[0]["diagnostics"][0]["code"], "source_summary", "{label}");
        }
    }

    #[test]
    fn runner_two_provider_ports_round_trip_with_typed_params_and_deterministic_replay() {
        let dir = temp_dir();
        let source_diag = r#"[{"severity":"info","code":"source_summary","message":"rows=2 columns=2","path":null}]"#;
        let (source_script, source_hash) = write_source_port_script(
            dir.path(),
            "two-port-source.sh",
            "succeeded",
            "redacted:MockSource:rows",
            source_diag,
        );
        let sink_output_hash = process_port_blake3_hex(b"two-port-verdict-v1");
        let sink_script =
            write_sink_port_script(dir.path(), "two-port-sink.sh", &sink_output_hash);
        let source_config = write_port_config(
            dir.path(),
            "source.json",
            &source_script,
            &["source_read", "process_spawn"],
        );
        let sink_config = write_port_config(
            dir.path(),
            "sink.json",
            &sink_script,
            &["sink_write", "process_spawn"],
        );

        let pipeline = dir.path().join("two-port.ncl");
        let ncl = format!(
            r#"{{
  version = "0.1.0",
  io = {{
    source_endpoint = {{
      provider = "{SOURCE_PROVIDER_NAME}",
      endpoint = "{SOURCE_ENDPOINT_NAME}",
      params = {{
        entity = "records",
        limit = 10,
        include_inactive = false,
      }},
    }},
    sink_endpoint = {{
      provider = "{SINK_PROVIDER_NAME}",
      endpoint = "{SINK_ENDPOINT_NAME}",
      params = {{
        as_of = "2026-08-15",
        max_errors = 0,
        strict = true,
      }},
    }},
    output_format = "parquet",
  }},
  pipeline = [
    {{
      id = "upper",
      name = "Uppercase Name",
      transformations = [
        {{ type = "UpperCase", column = "name", output_mode = "replace" }},
      ],
    }},
  ],
}}"#,
        );
        write_text(&pipeline, &ncl, "write two-port pipeline");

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
                    source_config.utf8_or_abort("source port config"),
                    "--provider-port",
                    sink_config.utf8_or_abort("sink port config"),
                    "--report-json",
                    report_path.utf8_or_abort("report path"),
                    "--audit-receipt",
                    receipt_path.utf8_or_abort("receipt path"),
                    "--execution-timestamp",
                    FIXED_EXECUTION_TIMESTAMP,
                ])
                .output_or_abort("run two-port pipeline");
            assert_eq!(
                result.status.code(),
                Some(0),
                "stderr={}",
                String::from_utf8_lossy(&result.stderr)
            );
        }

        let receipt_text_1 = read_text(&receipt_1, "read first receipt");
        let receipt_text_2 = read_text(&receipt_2, "read second receipt");
        assert_eq!(
            receipt_text_1, receipt_text_2,
            "two-port fixed-timestamp audit receipts must replay byte-identically"
        );

        let report_json: serde_json::Value = must_ok(
            serde_json::from_str(&read_text(&report_1, "read report")),
            "parse report",
        );
        let receipt_json: serde_json::Value = must_ok(
            serde_json::from_str(&receipt_text_1),
            "parse receipt",
        );
        for (label, doc) in [("report", &report_json), ("receipt", &receipt_json)] {
            let sources = must_some(doc["provider_sources"].as_array(), "provider_sources");
            let sinks = must_some(doc["provider_sinks"].as_array(), "provider_sinks");
            assert_eq!(sources.len(), 1, "{label}");
            assert_eq!(sinks.len(), 1, "{label}");
            assert_eq!(sources[0]["provider"], SOURCE_PROVIDER_NAME, "{label}");
            assert_eq!(sources[0]["output_data_hash"], source_hash, "{label}");
            assert_eq!(sinks[0]["provider"], SINK_PROVIDER_NAME, "{label}");
            assert_eq!(sinks[0]["output_data_hash"], sink_output_hash, "{label}");
            assert_eq!(sinks[0]["diagnostics"][0]["code"], "sink_summary", "{label}");
        }
    }

    #[test]
    fn runner_provider_port_source_failure_redacts_diagnostics_and_rejects_duplicate_providers() {
        let dir = temp_dir();
        let leaked_diag = r#"[{"severity":"error","code":"source_denied","message":"Authorization: Bearer source-canary-token-777","path":"/etc/private/snapshot.json"}]"#;
        let (failing_script, _) = write_source_port_script(
            dir.path(),
            "failing-source.sh",
            "failed",
            "https://alice:source-canary-pw@internal.example/api",
            leaked_diag,
        );
        let failing_config = write_port_config(
            dir.path(),
            "failing-source.json",
            &failing_script,
            &["source_read", "process_spawn"],
        );
        let output_csv = dir.path().join("unused.csv");
        let pipeline = dir.path().join("failing-source.ncl");
        let ncl = format!(
            r#"{{
  version = "0.1.0",
  io = {{
    source_endpoint = {{
      provider = "{SOURCE_PROVIDER_NAME}",
      endpoint = "{SOURCE_ENDPOINT_NAME}",
      params = {{
        entity = "records",
        limit = 10,
        include_inactive = false,
      }},
    }},
    output_file = {output_file:?},
    output_format = "csv",
  }},
  pipeline = [],
}}"#,
            output_file = output_csv.utf8_or_abort("output path"),
        );
        write_text(&pipeline, &ncl, "write failing source pipeline");

        let report_path = dir.path().join("fail-report.json");
        let receipt_path = dir.path().join("fail-receipt.json");
        let result = runner()
            .args([
                "--pipeline",
                pipeline.utf8_or_abort("pipeline path"),
                "--provider-port",
                failing_config.utf8_or_abort("failing source config"),
                "--report-json",
                report_path.utf8_or_abort("report path"),
                "--audit-receipt",
                receipt_path.utf8_or_abort("receipt path"),
                "--execution-timestamp",
                FIXED_EXECUTION_TIMESTAMP,
            ])
            .output_or_abort("run failing source port");
        assert_eq!(
            result.status.code(),
            Some(RUNTIME_FAILURE_EXIT_CODE),
            "failing source port must exit 4: stderr={}",
            String::from_utf8_lossy(&result.stderr)
        );

        let report_text = read_text(&report_path, "read failure report");
        let receipt_text = read_text(&receipt_path, "read failure receipt");
        for (label, text) in [("report", &report_text), ("receipt", &receipt_text)] {
            for forbidden in [
                "source-canary-token-777",
                "source-canary-pw",
                "internal.example",
                "/etc/private/snapshot.json",
            ] {
                assert!(
                    !text.contains(forbidden),
                    "{label} must not leak {forbidden}: {text}"
                );
            }
            let doc: serde_json::Value = must_ok(serde_json::from_str(text), "parse failure json");
            let sources = must_some(doc["provider_sources"].as_array(), "provider_sources");
            assert_eq!(sources.len(), 1, "{label}");
            assert_eq!(sources[0]["status"], "failed", "{label}");
            assert_eq!(sources[0]["diagnostics"][0]["code"], "source_denied", "{label}");
            assert_eq!(
                sources[0]["diagnostics"][0]["message"],
                "redacted:sensitive_diagnostic",
                "{label}"
            );
        }

        // Passing the same provider config twice must fail closed with exit 3.
        let dup_report = dir.path().join("dup-report.json");
        let dup_result = runner()
            .args([
                "--pipeline",
                pipeline.utf8_or_abort("pipeline path"),
                "--provider-port",
                failing_config.utf8_or_abort("first port"),
                "--provider-port",
                failing_config.utf8_or_abort("duplicate port"),
                "--report-json",
                dup_report.utf8_or_abort("dup report"),
            ])
            .output_or_abort("run duplicate provider port");
        assert_eq!(
            dup_result.status.code(),
            Some(CONFIG_EXIT_CODE),
            "duplicate provider ports must fail closed with exit 3: stderr={}",
            String::from_utf8_lossy(&dup_result.stderr)
        );
    }
}
