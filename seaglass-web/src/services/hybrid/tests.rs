//! Unit tests for hybrid offload policy, loopback validation, daemon DTO codecs, and mappings.

const BYTES_PER_MIB: u64 = 1_048_576;

#[test]
fn offload_policy_auto_threshold_and_mode_overrides_are_deterministic() {
    let default_policy = super::routing::OffloadPolicy::default();
    assert_eq!(
        default_policy.threshold_bytes,
        64_u64.saturating_mul(BYTES_PER_MIB)
    );
    assert_eq!(default_policy.force_mode, super::routing::OffloadMode::Auto);

    let below = super::routing::decide_execution_target(
        super::routing::DEFAULT_OFFLOAD_THRESHOLD_BYTES.saturating_sub(1),
        &default_policy,
        true,
    );
    assert_eq!(below.target, super::routing::ExecutionTarget::LocalWasm);
    assert!(!below.requires_daemon_unavailable);

    let at_threshold = super::routing::decide_execution_target(
        super::routing::DEFAULT_OFFLOAD_THRESHOLD_BYTES,
        &default_policy,
        true,
    );
    assert_eq!(
        at_threshold.target,
        super::routing::ExecutionTarget::DaemonOffload
    );
    assert_eq!(at_threshold.target.badge_label(), "DAEMON OFFLOAD");

    let offline_fallback = super::routing::decide_execution_target(
        super::routing::DEFAULT_OFFLOAD_THRESHOLD_BYTES.saturating_add(1024),
        &default_policy,
        false,
    );
    assert_eq!(
        offline_fallback.target,
        super::routing::ExecutionTarget::LocalWasm
    );
    assert!(offline_fallback.requires_daemon_unavailable);

    let force_local = super::routing::OffloadPolicy {
        threshold_bytes: 1024,
        force_mode: super::routing::OffloadMode::LocalWasm,
    };
    let forced_local_dec = super::routing::decide_execution_target(999_999_999, &force_local, true);
    assert_eq!(
        forced_local_dec.target,
        super::routing::ExecutionTarget::LocalWasm
    );

    let force_daemon = super::routing::OffloadPolicy {
        threshold_bytes: super::routing::DEFAULT_OFFLOAD_THRESHOLD_BYTES,
        force_mode: super::routing::OffloadMode::DaemonOffload,
    };
    let forced_daemon_dec = super::routing::decide_execution_target(128, &force_daemon, false);
    assert_eq!(
        forced_daemon_dec.target,
        super::routing::ExecutionTarget::DaemonOffload
    );
    assert!(forced_daemon_dec.requires_daemon_unavailable);
}

#[test]
fn loopback_url_validator_accepts_loopback_and_rejects_remote_hosts_fail_closed() {
    let local_ip = super::bridge::build_offload_endpoint_url(super::bridge::EndpointRouteSpec {
        base_url: "http://127.0.0.1:8081/",
        route: super::bridge::ROUTE_OFFLOAD_EXECUTE,
        allow_non_loopback: false,
    })
    .expect("127.0.0.1 allowed");
    assert_eq!(local_ip, "http://127.0.0.1:8081/offload/execute");

    let localhost = super::bridge::build_offload_endpoint_url(super::bridge::EndpointRouteSpec {
        base_url: "http://localhost:8081",
        route: super::bridge::ROUTE_TABLE_DIFF,
        allow_non_loopback: false,
    })
    .expect("localhost allowed");
    assert_eq!(localhost, "http://localhost:8081/diff");

    let ipv6 = super::bridge::build_offload_endpoint_url(super::bridge::EndpointRouteSpec {
        base_url: "https://[::1]:8443",
        route: super::bridge::ROUTE_AI_PROFILE,
        allow_non_loopback: false,
    })
    .expect("[::1] allowed");
    assert_eq!(ipv6, "https://[::1]:8443/ai/profile");

    let remote = super::routing::validate_loopback_base_url("http://evil.example:8081", false)
        .expect_err("non-loopback host must fail closed");
    assert!(matches!(
        remote,
        super::routing::LoopbackUrlError::NonLoopbackRejected { .. }
    ));

    let spoofed =
        super::routing::validate_loopback_base_url("http://127.0.0.1.evil.example:8081", false)
            .expect_err("subdomain spoof must fail closed");
    assert!(matches!(
        spoofed,
        super::routing::LoopbackUrlError::NonLoopbackRejected { .. }
    ));

    let userinfo =
        super::routing::validate_loopback_base_url("http://localhost@evil.example:8081", false)
            .expect_err("userinfo bypass must fail closed");
    assert!(matches!(
        userinfo,
        super::routing::LoopbackUrlError::Invalid { .. }
    ));

    let file_scheme = super::bridge::build_offload_endpoint_url(super::bridge::EndpointRouteSpec {
        base_url: "file:///etc/passwd",
        route: super::bridge::ROUTE_AI_SYNTHESIZE,
        allow_non_loopback: false,
    })
    .expect_err("file scheme must fail closed");
    assert!(matches!(
        file_scheme,
        super::bridge::OffloadClientError::Url(_)
    ));
}

#[test]
fn decode_and_map_offload_execute_dto() {
    let offload_json = r#"{
        "schema_version": "seaglass.offload-execute.v1",
        "rows_in": 150000,
        "rows_out": 0,
        "columns": [
            {"name": "id", "data_type": "Int64"},
            {"name": "name", "data_type": "String"},
            {"name": "amount", "data_type": "Float64"},
            {"name": "status", "data_type": "String"}
        ],
        "output_format": "json",
        "out_of_core_active": false,
        "chunks_processed": 0,
        "chunk_rows": 25000,
        "execution_mode": "chunked_out_of_core",
        "validation_passed": true,
        "validation_error_count": 0,
        "receipt_digest_b3": ""
    }"#;
    let headers = super::bridge::OffloadResponseHeaders {
        receipt_digest_b3: Some(
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".to_string(),
        ),
        rows_out: Some(150_000),
        out_of_core_active: Some(true),
        chunks_processed: Some(6),
    };
    let offload =
        super::bridge::decode_offload_response(offload_json, &headers).expect("offload decode");
    assert_eq!(offload.rows_out, 150_000);
    assert_eq!(offload.receipt_digest_b3.len(), 64);

    let decision = super::routing::decide_execution_target(
        80_u64.saturating_mul(BYTES_PER_MIB),
        &super::routing::OffloadPolicy::default(),
        true,
    );
    let studio_offload = super::mapping::map_offload_status_to_studio(&decision, Some(&offload));
    assert_eq!(
        studio_offload.execution_mode.badge_label(),
        "DAEMON OFFLOAD"
    );
    assert!(studio_offload.is_out_of_core_active);
    assert_eq!(studio_offload.chunks_processed, Some(6));
    assert_eq!(studio_offload.receipt_prefix(), Some("aaaaaaaaaaaa"));

    let telemetry = super::mapping::map_offload_streaming_telemetry(&offload);
    assert_eq!(telemetry.batches_processed, Some(6));
    assert_eq!(
        telemetry.handoff_transport.as_deref(),
        Some("arrow_ipc_ooc")
    );
    assert_eq!(telemetry.projected_columns_count, Some(4));
}

#[test]
fn decode_and_map_table_diff_dto() {
    let diff_json = r#"{
        "schema_version": "seaglass.table-diff.v1",
        "key_columns": ["id"],
        "left_rows": 10,
        "right_rows": 11,
        "added_rows": 1,
        "removed_rows": 0,
        "modified_rows": 2,
        "unchanged_rows": 8,
        "added_columns": ["status"],
        "removed_columns": [],
        "type_changes": [{"column": "amount", "left_type": "i64", "right_type": "f64"}],
        "column_mutation_counts": {"amount": 2},
        "values_redacted": true,
        "has_drift": true,
        "receipt_digest_b3": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
    }"#;
    let diff = super::bridge::decode_diff_response(diff_json).expect("diff decode");
    let studio_diff = super::mapping::map_diff_response_to_studio(&diff);
    assert!(studio_diff.has_drift());
    assert_eq!(studio_diff.schema_drift_count(), 2);
    assert!(studio_diff.are_values_redacted);
    assert_eq!(studio_diff.receipt_prefix(), Some("bbbbbbbbbbbb"));
}

#[test]
fn decode_ai_profile_and_synthesize_dtos() {
    let profile_json = r#"{
        "schema_version": "seaglass.schema-profile.v1",
        "row_count": 50,
        "column_count": 2,
        "values_redacted": true,
        "columns": [{
            "name": "email",
            "data_type": "String",
            "row_count": 50,
            "null_count": 2,
            "null_rate_bps": 400,
            "distinct_count": 48,
            "min_len": 8,
            "max_len": 32
        }],
        "receipt_digest_b3": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"
    }"#;
    let profile = super::bridge::decode_profile_response(profile_json).expect("profile decode");
    assert!(profile.values_redacted);
    assert_eq!(profile.columns[0].null_rate_bps, 400);

    let synth_req = super::wire::DaemonSynthesizePipelineRequestDto {
        input_columns: vec!["email".to_string()],
        operations: vec![super::wire::DaemonSynthesisOperationDto::Trim {
            column: "email".to_string(),
        }],
        output_format: Some("csv".to_string()),
        pipeline_name: Some("Clean Emails".to_string()),
    };
    let encoded_req = serde_json::to_string(&synth_req).expect("serialize synth request");
    assert!(encoded_req.contains("\"op\":\"trim\""));

    let synth_json = r#"{
        "schema_version": "seaglass.synthesized-pipeline.v1",
        "pipeline_ncl": "{ version = \"0.1.0\", pipeline = [] }",
        "plan_digest_b3": "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd",
        "validation_passed": true,
        "warnings": []
    }"#;
    let synth = super::bridge::decode_synthesize_response(synth_json).expect("synthesize decode");
    assert!(synth.validation_passed);
    assert_eq!(synth.plan_digest_b3.len(), 64);
}
