#[cfg(unix)]
mod provider_port_session_e2e {
    use super::*;
    use polars::prelude::{df, ParquetCompression, ParquetWriter};
    use seaglass_registry_model::{
        encode_standard_base64, process_port_blake3_hex, PROCESS_PORT_HOST_CONFIG_SCHEMA_VERSION,
        PROCESS_PORT_PROTOCOL_VERSION,
    };
    use std::io::Cursor;
    use std::os::unix::fs::PermissionsExt;

    const SOURCE_PROVIDER: &str = "mock-session-source";
    const SOURCE_ENDPOINT: &str = "read_rows";
    const SINK_PROVIDER: &str = "mock-session-sink";
    const SINK_ENDPOINT: &str = "validate_rows";

    fn sample_parquet() -> (Vec<u8>, String, String, String) {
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

    fn write_executable(dir: &std::path::Path, name: &str, body: &str) -> std::path::PathBuf {
        let script_path = dir.join(name);
        write_text(&script_path, body, "write mock session port script");
        let mut perms = must_ok(std::fs::metadata(&script_path), "script metadata").permissions();
        perms.set_mode(0o700);
        must_ok(
            std::fs::set_permissions(&script_path, perms),
            "chmod mock session port script",
        );
        script_path
    }

    fn write_source_script(dir: &std::path::Path) -> (std::path::PathBuf, String) {
        let (bytes, data_hash, schema_hash, b64) = sample_parquet();
        let params_hash =
            process_port_blake3_hex(br#"{"entity":{"type":"string","value":"records"}}"#);
        let script = format!(
            r#"#!/bin/sh
printf 'spawn\n' >> "$1"
while IFS= read -r req || [ -n "$req" ]; do
  case "$req" in
    *'"op":"manifest"'*)
      printf '%s\n' '{{"kind":"manifest","protocol_version":"{proto}","manifest":{{"abi_version":"seaglass.plugin-abi.v1","provider":{{"name":"{provider}","version":"0.1.0","display_name":"Mock Session Source","description":"Vendor-neutral persistent source double","adapter":"process","capabilities":["source_read","process_spawn"]}},"operations":[],"source_endpoints":[{{"name":"{endpoint}","mode":"source","display_name":"Read Rows","description":"Emit Parquet rows","parameter_schema":{{"fields":[{{"name":"entity","value_type":{{"type":"string"}},"required":true,"description":"Entity","default_value":null}}],"allow_extra":false}},"table_schema":{{"type":"any"}},"capabilities":["source_read","process_spawn"],"sink_declaration":null}}],"sink_endpoints":[]}}}}'
      ;;
    *'"op":"invoke_source"'*)
      printf '%s\n' '{{"kind":"invoke_source","protocol_version":"{proto}","output":{{"format":"parquet","bytes_base64":"{b64}","row_count":2,"byte_count":{byte_count},"schema_hash":"{schema_hash}","data_hash":"{data_hash}"}},"output_schema":{{"fields":[{{"name":"id","data_type":{{"type":"int64"}},"nullable":false}},{{"name":"name","data_type":{{"type":"utf8"}},"nullable":false}}]}},"receipt":{{"provider":"{provider}","provider_version":"0.1.0","abi_version":"seaglass.plugin-abi.v1","operation":"{endpoint}","mode":"source_read","product_kind":"source_provider","artifact_fingerprint":null,"manifest_fingerprint":null,"policy_fingerprint":null,"runtime_budget_identity":null,"adapter_fingerprint":null,"params_hash":"{params_hash}","input_schema_hash":null,"input_data_hash":null,"plan_hash":null,"runner_hash":null,"output_schema_hash":"{schema_hash}","output_data_hash":"{data_hash}","capabilities_used":["source_read","process_spawn"],"cache_decision":"not_eligible","cache_denial_reason":"authority_bearing_capability_requires_explicit_policy","endpoint_ref":"redacted:MockSessionSource:rows","credential_ref_hash":null,"idempotency_key":null,"transaction_ref":null,"status":"succeeded","diagnostics":[{{"severity":"info","code":"source_summary","message":"rows=2","path":null}}]}}}}'
      ;;
    *)
      printf '%s\n' '{{"kind":"error","protocol_version":"{proto}","code":"unsupported_operation","message":"unexpected request"}}'
      ;;
  esac
done
"#,
            proto = PROCESS_PORT_PROTOCOL_VERSION,
            provider = SOURCE_PROVIDER,
            endpoint = SOURCE_ENDPOINT,
            b64 = b64,
            byte_count = bytes.len(),
            schema_hash = schema_hash,
            data_hash = data_hash,
            params_hash = params_hash,
        );
        (
            write_executable(dir, "session-source.sh", &script),
            data_hash,
        )
    }

    fn write_sink_script(dir: &std::path::Path, output_hash: &str) -> std::path::PathBuf {
        let params_hash =
            process_port_blake3_hex(br#"{"as_of":{"type":"string","value":"2026-08-15"}}"#);
        let script = format!(
            r#"#!/bin/sh
printf 'spawn\n' >> "$1"
while IFS= read -r req || [ -n "$req" ]; do
  case "$req" in
    *'"op":"manifest"'*)
      printf '%s\n' '{{"kind":"manifest","protocol_version":"{proto}","manifest":{{"abi_version":"seaglass.plugin-abi.v1","provider":{{"name":"{provider}","version":"0.1.0","display_name":"Mock Session Sink","description":"Vendor-neutral persistent sink double","adapter":"process","capabilities":["sink_write","process_spawn"]}},"operations":[],"source_endpoints":[],"sink_endpoints":[{{"name":"{endpoint}","mode":"sink","display_name":"Validate Rows","description":"Validate records offline","parameter_schema":{{"fields":[{{"name":"as_of","value_type":{{"type":"string"}},"required":true,"description":"Date","default_value":null}}],"allow_extra":false}},"table_schema":{{"type":"any"}},"capabilities":["sink_write","process_spawn"],"sink_declaration":{{"mode":"dry_run_only","supports_dry_run":true,"requires_idempotency_key":false,"supports_retry":false,"supports_transactional_commit":false,"supports_rollback":false,"idempotency_key_scope":null}}}}]}}}}'
      ;;
    *'"op":"plan_sink"'*)
      printf '%s\n' '{{"kind":"plan_sink","protocol_version":"{proto}","facts":{{"target":{{"kind":"external_process","identity":"redacted:MockSessionSink:validate_rows","authority_ref":"redacted:Mock:ignored"}},"format":"parquet","write_mode":"dry_run","allow_overwrite":false,"require_idempotency":false,"idempotency_key":null,"supports_retry":false,"timeout_millis":5000,"transaction_ref":null,"bounds":{{"max_rows":500,"max_bytes":65536}},"accepted_schema_columns":[],"redaction_fields":["as_of"]}}}}'
      ;;
    *'"op":"invoke_sink"'*)
      after_hash="${{req#*\"data_hash\":\"}}"
      input_hash="${{after_hash%%\"*}}"
      printf '%s\n' '{{"kind":"invoke_sink","protocol_version":"{proto}","receipt":{{"provider":"{provider}","provider_version":"0.1.0","abi_version":"seaglass.plugin-abi.v1","operation":"{endpoint}","mode":"sink_write","product_kind":"sink_provider","artifact_fingerprint":null,"manifest_fingerprint":null,"policy_fingerprint":null,"runtime_budget_identity":null,"adapter_fingerprint":null,"params_hash":"{params_hash}","input_schema_hash":null,"input_data_hash":"'"$input_hash"'","plan_hash":null,"runner_hash":null,"output_schema_hash":null,"output_data_hash":"{output_hash}","capabilities_used":["sink_write","process_spawn"],"cache_decision":"not_eligible","cache_denial_reason":"authority_bearing_capability_requires_explicit_policy","endpoint_ref":"redacted:MockSessionSink:verdict","credential_ref_hash":null,"idempotency_key":null,"transaction_ref":null,"status":"succeeded","diagnostics":[{{"severity":"info","code":"sink_summary","message":"evaluated=2 passed=2 failed=0","path":null}}]}}}}'
      ;;
    *)
      printf '%s\n' '{{"kind":"error","protocol_version":"{proto}","code":"unsupported_operation","message":"unexpected request"}}'
      ;;
  esac
done
"#,
            proto = PROCESS_PORT_PROTOCOL_VERSION,
            provider = SINK_PROVIDER,
            endpoint = SINK_ENDPOINT,
            params_hash = params_hash,
            output_hash = output_hash,
        );
        write_executable(dir, "session-sink.sh", &script)
    }

    fn write_port_config(
        dir: &std::path::Path,
        filename: &str,
        script: &std::path::Path,
        counter: &std::path::Path,
        capabilities: &[&str],
        session_mode: &str,
    ) -> std::path::PathBuf {
        let config_path = dir.join(filename);
        let config_json = serde_json::json!({
            "schema_version": PROCESS_PORT_HOST_CONFIG_SCHEMA_VERSION,
            "executable": script.utf8_or_abort("script path"),
            "args": [counter.utf8_or_abort("counter path")],
            "timeout_ms": 5000,
            "max_response_bytes": 131_072,
            "max_rows": 1000,
            "max_payload_bytes": 1_048_576,
            "allowed_capabilities": capabilities,
            "session_mode": session_mode,
        });
        write_text(&config_path, &config_json.to_string(), "write port config");
        config_path
    }

    fn count_spawns(counter_path: &std::path::Path) -> usize {
        std::fs::read_to_string(counter_path)
            .unwrap_or_default()
            .lines()
            .count()
    }

    #[test]
    fn runner_provider_port_persistent_ndjson_spawns_once_per_port_with_byte_identical_receipt() {
        let dir = temp_dir();
        let (source_script, source_hash) = write_source_script(dir.path());
        let sink_output_hash = process_port_blake3_hex(b"session-two-port-verdict-v1");
        let sink_script = write_sink_script(dir.path(), &sink_output_hash);

        let single_src_counter = dir.path().join("single-src.count");
        let single_sink_counter = dir.path().join("single-sink.count");
        let persist_src_counter = dir.path().join("persist-src.count");
        let persist_sink_counter = dir.path().join("persist-sink.count");

        let single_src_cfg = write_port_config(
            dir.path(),
            "single-src.json",
            &source_script,
            &single_src_counter,
            &["source_read", "process_spawn"],
            "single_shot",
        );
        let single_sink_cfg = write_port_config(
            dir.path(),
            "single-sink.json",
            &sink_script,
            &single_sink_counter,
            &["sink_write", "process_spawn"],
            "single_shot",
        );
        let persist_src_cfg = write_port_config(
            dir.path(),
            "persist-src.json",
            &source_script,
            &persist_src_counter,
            &["source_read", "process_spawn"],
            "persistent_ndjson",
        );
        let persist_sink_cfg = write_port_config(
            dir.path(),
            "persist-sink.json",
            &sink_script,
            &persist_sink_counter,
            &["sink_write", "process_spawn"],
            "persistent_ndjson",
        );

        let pipeline = dir.path().join("two-port-session.ncl");
        let ncl = format!(
            r#"{{
  version = "0.1.0",
  io = {{
    source_endpoint = {{
      provider = "{SOURCE_PROVIDER}",
      endpoint = "{SOURCE_ENDPOINT}",
      params = {{
        entity = "records",
      }},
    }},
    sink_endpoint = {{
      provider = "{SINK_PROVIDER}",
      endpoint = "{SINK_ENDPOINT}",
      params = {{
        as_of = "2026-08-15",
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
        write_text(&pipeline, &ncl, "write session two-port pipeline");

        let single_report = dir.path().join("single-report.json");
        let single_receipt = dir.path().join("single-receipt.json");
        let persist_report = dir.path().join("persist-report.json");
        let persist_receipt = dir.path().join("persist-receipt.json");

        for (src_cfg, sink_cfg, report_path, receipt_path, label) in [
            (
                &single_src_cfg,
                &single_sink_cfg,
                &single_report,
                &single_receipt,
                "single_shot",
            ),
            (
                &persist_src_cfg,
                &persist_sink_cfg,
                &persist_report,
                &persist_receipt,
                "persistent_ndjson",
            ),
        ] {
            let result = runner()
                .args([
                    "--pipeline",
                    pipeline.utf8_or_abort("pipeline path"),
                    "--provider-port",
                    src_cfg.utf8_or_abort("source port config"),
                    "--provider-port",
                    sink_cfg.utf8_or_abort("sink port config"),
                    "--report-json",
                    report_path.utf8_or_abort("report path"),
                    "--audit-receipt",
                    receipt_path.utf8_or_abort("receipt path"),
                    "--execution-timestamp",
                    FIXED_EXECUTION_TIMESTAMP,
                ])
                .output_or_abort("run two-port session pipeline");
            assert_eq!(
                result.status.code(),
                Some(0),
                "{label} failed: stderr={}",
                String::from_utf8_lossy(&result.stderr)
            );
        }

        assert_eq!(
            count_spawns(&single_src_counter),
            2,
            "single_shot source port spawns twice (manifest + invoke_source)"
        );
        assert_eq!(
            count_spawns(&single_sink_counter),
            4,
            "single_shot sink port spawns four times (manifest + compile plan_sink + runtime plan_sink + invoke_sink)"
        );
        assert_eq!(
            count_spawns(&persist_src_counter),
            1,
            "persistent_ndjson source port must spawn exactly once"
        );
        assert_eq!(
            count_spawns(&persist_sink_counter),
            1,
            "persistent_ndjson sink port must spawn exactly once"
        );

        let single_receipt_text = read_text(&single_receipt, "read single_shot receipt");
        let persist_receipt_text = read_text(&persist_receipt, "read persistent_ndjson receipt");
        assert_eq!(
            single_receipt_text, persist_receipt_text,
            "persistent_ndjson audit-receipt.json must be byte-identical to single_shot"
        );

        let receipt_json: serde_json::Value =
            must_ok(serde_json::from_str(&persist_receipt_text), "parse receipt");
        let sources = must_some(
            receipt_json["provider_sources"].as_array(),
            "provider_sources",
        );
        let sinks = must_some(receipt_json["provider_sinks"].as_array(), "provider_sinks");
        assert_eq!(sources.len(), 1);
        assert_eq!(sinks.len(), 1);
        assert_eq!(sources[0]["output_data_hash"], source_hash);
        assert_eq!(sinks[0]["output_data_hash"], sink_output_hash);
    }
}
