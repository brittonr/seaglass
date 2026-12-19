//! Integration tests for AI Data Workbench HTTP routes, Arrow IPC offload, and MCP bridge tools.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::routing::post;
use axum::Router;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

use seaglass_agent_session::model_owner::{AgentError, AgentErrorKind, AgentResult};
use seaglass_agent_session::native_wire_owner::{AgentRpcReply, AgentRpcRequest};
use seaglass_daemon::agent_rpc::handle_agent_rpc_bytes;
use seaglass_daemon::agent_rpc_client::{
    AgentRpcTransport, ProcessPortTransportFuture, TransportFuture,
};
use seaglass_daemon::mcp_bridge::handle_mcp_jsonrpc_message;
use seaglass_daemon::ports::{DaemonSessionRpcReply, DaemonSessionRpcRequest};
use seaglass_daemon::routes::workbench as workbench_routes;
use seaglass_daemon::state::AppState;
use seaglass_daemon::workbench::{
    decode_arrow_ipc_bytes, encode_arrow_ipc_bytes, encode_base64, SchemaProfileResponse,
    SynthesizePipelineResponse, TableDiffResponse, HEADER_CHUNKS_PROCESSED, HEADER_CHUNK_ROWS,
    HEADER_OUT_OF_CORE_ACTIVE, HEADER_PIPELINE_BASE64, HEADER_RECEIPT_DIGEST, HEADER_ROWS_OUT,
    MIME_ARROW_FILE, MIME_CSV, MIME_JSON, OFFLOAD_SCHEMA_VERSION, SCHEMA_PROFILE_VERSION,
    SYNTHESIS_SCHEMA_VERSION, TABLE_DIFF_VERSION, TOOL_DIFF_TABLES, TOOL_PROFILE_SCHEMA,
    TOOL_SYNTHESIZE_PIPELINE,
};
use seaglass_test_time::merge_instant;

const UPPERCASE_PIPELINE: &str = r#"{
  version = "0.1.0",
  io = {
    delimiter = ",",
    has_header = true,
    input_files = [],
    input_format = "csv",
    output_format = "csv"
  },
  pipeline = [
    {
      id = "node_upper",
      name = "Trim and Uppercase",
      input_source = "original",
      transformations = [
        { type = "Trim", column = "name", enabled = true, index = 0 },
        { type = "UpperCase", column = "name", enabled = true, index = 1 }
      ]
    }
  ]
}"#;

fn build_state() -> Arc<AppState> {
    Arc::new(AppState::new_at(
        "workbench-test-node".to_string(),
        merge_instant(),
    ))
}

fn build_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/ai/profile", post(workbench_routes::profile_handler))
        .route("/ai/synthesize", post(workbench_routes::synthesize_handler))
        .route("/diff", post(workbench_routes::diff_handler))
        .route(
            "/offload/execute",
            post(workbench_routes::offload_execute_handler),
        )
        .with_state(state)
}

fn sample_arrow_ipc_bytes() -> Vec<u8> {
    let df = polars::df!(
        "id" => [1_i64, 2, 3],
        "name" => [Some("  alice "), Some("bob"), None],
        "score" => [10_i64, 20, 30]
    )
    .expect("build sample dataframe");
    encode_arrow_ipc_bytes(&df).expect("encode arrow ipc")
}

struct InProcessRpcTransport {
    state: Arc<AppState>,
}

impl AgentRpcTransport for InProcessRpcTransport {
    fn send_agent_rpc_request(&self, request: AgentRpcRequest) -> TransportFuture<'_> {
        let state = Arc::clone(&self.state);
        Box::pin(async move {
            let bytes = serde_json::to_vec(&request).map_err(serialization_error)?;
            let reply_bytes = handle_agent_rpc_bytes(state, &bytes).await?;
            serde_json::from_slice::<AgentRpcReply>(&reply_bytes).map_err(serialization_error)
        })
    }

    fn send_process_port_rpc_request(
        &self,
        request: DaemonSessionRpcRequest,
    ) -> ProcessPortTransportFuture<'_> {
        let state = Arc::clone(&self.state);
        Box::pin(async move {
            let bytes = serde_json::to_vec(&request).map_err(serialization_error)?;
            let reply_bytes = handle_agent_rpc_bytes(state, &bytes).await?;
            serde_json::from_slice::<DaemonSessionRpcReply>(&reply_bytes)
                .map_err(serialization_error)
        })
    }
}

fn serialization_error(error: serde_json::Error) -> AgentError {
    AgentError {
        kind: AgentErrorKind::Serialization,
        message: error.to_string(),
        path: None,
        entity: None,
        retryable: false,
    }
}

#[tokio::test]
async fn ai_profile_redacts_pii_canaries_and_seals_blake3_across_csv_and_arrow() {
    let app = build_router(build_state());
    let csv_body = json!({
        "input_csv": "id,secret_email,age\n1,CANARY_SECRET_SSN_999@example.com,30\n2,,40\n3,CANARY_SECRET_SSN_999@example.com,40\n"
    });
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/ai/profile")
                .header("content-type", MIME_JSON)
                .body(Body::from(csv_body.to_string()))
                .expect("build profile request"),
        )
        .await
        .expect("profile response");
    assert_eq!(response.status(), StatusCode::OK);
    let body_bytes = response
        .into_body()
        .collect()
        .await
        .expect("read body")
        .to_bytes();
    let body_str = std::str::from_utf8(&body_bytes).expect("utf8 body");
    assert!(
        !body_str.contains("CANARY_SECRET_SSN_999"),
        "profile response must never leak raw cell values"
    );

    let profile: SchemaProfileResponse = serde_json::from_str(body_str).expect("decode profile");
    assert_eq!(profile.schema_version, SCHEMA_PROFILE_VERSION);
    assert!(profile.values_redacted);
    assert_eq!(profile.row_count, 3);
    assert_eq!(profile.column_count, 3);
    assert_eq!(profile.receipt_digest_b3.len(), 64);

    let email_col = profile
        .columns
        .iter()
        .find(|col| col.name == "secret_email")
        .expect("email column profiled");
    assert_eq!(email_col.null_count, 1);
    assert_eq!(email_col.null_rate_bps, 3333);
    assert_eq!(email_col.distinct_count, 1);
    assert_eq!(email_col.min_len, Some(33));
    assert_eq!(email_col.max_len, Some(33));

    // Verify Arrow IPC raw binary and base64 JSON produce identical BLAKE3 receipt digests.
    let arrow_bytes = sample_arrow_ipc_bytes();
    let raw_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/ai/profile")
                .header("content-type", MIME_ARROW_FILE)
                .body(Body::from(arrow_bytes.clone()))
                .expect("build raw arrow profile request"),
        )
        .await
        .expect("raw arrow profile response");
    assert_eq!(raw_resp.status(), StatusCode::OK);
    let raw_profile: SchemaProfileResponse = serde_json::from_slice(
        &raw_resp
            .into_body()
            .collect()
            .await
            .expect("raw body")
            .to_bytes(),
    )
    .expect("decode raw arrow profile");

    let b64_resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/ai/profile")
                .header("content-type", MIME_JSON)
                .body(Body::from(
                    json!({ "arrow_ipc_base64": encode_base64(&arrow_bytes) }).to_string(),
                ))
                .expect("build b64 arrow profile request"),
        )
        .await
        .expect("b64 arrow profile response");
    assert_eq!(b64_resp.status(), StatusCode::OK);
    let b64_profile: SchemaProfileResponse = serde_json::from_slice(
        &b64_resp
            .into_body()
            .collect()
            .await
            .expect("b64 body")
            .to_bytes(),
    )
    .expect("decode b64 arrow profile");
    assert_eq!(raw_profile.receipt_digest_b3, b64_profile.receipt_digest_b3);
}

#[tokio::test]
async fn ai_synthesize_validates_all_ops_and_fails_closed_on_bad_intent() {
    let app = build_router(build_state());
    let valid_req = json!({
        "input_columns": ["id", "name", "age", "extra"],
        "output_format": "arrow",
        "pipeline_name": "Clean Contacts",
        "operations": [
            { "op": "trim", "column": "name" },
            { "op": "uppercase", "column": "name" },
            { "op": "filter_non_null", "column": "name" },
            { "op": "cast", "column": "age", "target_type": "int" },
            { "op": "validate_not_null", "column": "id" },
            { "op": "validate_range", "column": "age", "min": 0.0, "max": 120.0 },
            { "op": "rename", "column": "name", "new_name": "full_name" },
            { "op": "select", "columns": ["id", "full_name", "age"] }
        ]
    });
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/ai/synthesize")
                .header("content-type", MIME_JSON)
                .body(Body::from(valid_req.to_string()))
                .expect("build synth request"),
        )
        .await
        .expect("synth response");
    assert_eq!(resp.status(), StatusCode::OK);
    let synth: SynthesizePipelineResponse = serde_json::from_slice(
        &resp
            .into_body()
            .collect()
            .await
            .expect("synth body")
            .to_bytes(),
    )
    .expect("decode synth response");
    assert_eq!(synth.schema_version, SYNTHESIS_SCHEMA_VERSION);
    assert!(synth.validation_passed);
    assert_eq!(synth.plan_digest_b3.len(), 64);
    assert!(synth.pipeline_ncl.contains("RenameColumn"));
    assert!(synth.pipeline_ncl.contains("ReorderColumns"));
    assert!(synth.pipeline_ncl.contains("age >= 0 AND age <= 120"));
    let _parsed: seaglass_types::pipeline::Pipeline =
        seaglass_config_nickel::evaluate_pipeline_strict_str(&synth.pipeline_ncl)
            .expect("synthesized Nickel must pass strict evaluation");

    // Fail-closed: unknown column reference.
    let bad_col_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/ai/synthesize")
                .header("content-type", MIME_JSON)
                .body(Body::from(
                    json!({
                        "input_columns": ["id", "name"],
                        "operations": [{ "op": "trim", "column": "nonexistent" }]
                    })
                    .to_string(),
                ))
                .expect("build bad col request"),
        )
        .await
        .expect("bad col response");
    assert_eq!(bad_col_resp.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // Fail-closed: SQL injection / invalid identifier in column name.
    let bad_ident_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/ai/synthesize")
                .header("content-type", MIME_JSON)
                .body(Body::from(
                    json!({
                        "input_columns": ["id; DROP TABLE users"],
                        "operations": []
                    })
                    .to_string(),
                ))
                .expect("build bad ident request"),
        )
        .await
        .expect("bad ident response");
    assert_eq!(bad_ident_resp.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // Fail-closed: invalid range min > max.
    let bad_range_resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/ai/synthesize")
                .header("content-type", MIME_JSON)
                .body(Body::from(
                    json!({
                        "input_columns": ["age"],
                        "operations": [{ "op": "validate_range", "column": "age", "min": 50.0, "max": 10.0 }]
                    })
                    .to_string(),
                ))
                .expect("build bad range request"),
        )
        .await
        .expect("bad range response");
    assert_eq!(bad_range_resp.status(), StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn diff_route_detects_schema_and_row_drift_and_redacts_by_default() {
    let app = build_router(build_state());
    let diff_req = json!({
        "left": { "input_csv": "id,secret,removed_col\n1,CANARY_LEFT_SECRET_42,x\n2,same,y\n3,gone,z\n" },
        "right": { "input_csv": "id,secret,added_col\n1,CANARY_RIGHT_SECRET_99,a\n2,same,b\n4,new_row,c\n" },
        "key_columns": ["id"]
    });
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/diff")
                .header("content-type", MIME_JSON)
                .body(Body::from(diff_req.to_string()))
                .expect("build diff request"),
        )
        .await
        .expect("diff response");
    assert_eq!(resp.status(), StatusCode::OK);
    let raw_bytes = resp
        .into_body()
        .collect()
        .await
        .expect("diff body")
        .to_bytes();
    let raw_str = std::str::from_utf8(&raw_bytes).expect("utf8 diff body");
    assert!(
        !raw_str.contains("CANARY_LEFT_SECRET_42") && !raw_str.contains("CANARY_RIGHT_SECRET_99"),
        "default diff response must redact raw cell values"
    );

    let report: TableDiffResponse = serde_json::from_str(raw_str).expect("decode diff report");
    assert_eq!(report.schema_version, TABLE_DIFF_VERSION);
    assert!(report.values_redacted);
    assert!(report.has_drift);
    assert_eq!(report.added_columns, vec!["added_col"]);
    assert_eq!(report.removed_columns, vec!["removed_col"]);
    assert_eq!(report.left_rows, 3);
    assert_eq!(report.right_rows, 3);
    assert_eq!(report.unchanged_rows, 1);
    assert_eq!(report.modified_rows, 1);
    assert_eq!(report.removed_rows, 1);
    assert_eq!(report.added_rows, 1);
    assert_eq!(report.column_mutation_counts.get("secret"), Some(&3));
    assert_eq!(report.receipt_digest_b3.len(), 64);
    assert!(report
        .sample_changes
        .iter()
        .all(|c| c.left_preview.is_none() && c.right_preview.is_none()));
}

#[tokio::test]
async fn offload_execute_arrow_ipc_roundtrip_chunked_ooc_and_host_path_refusal() {
    let app = build_router(build_state());
    let arrow_in = sample_arrow_ipc_bytes();

    // 1. Direct binary Arrow IPC roundtrip with headers.
    let raw_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/offload/execute")
                .header("content-type", MIME_ARROW_FILE)
                .header("accept", MIME_ARROW_FILE)
                .header(
                    HEADER_PIPELINE_BASE64,
                    encode_base64(UPPERCASE_PIPELINE.as_bytes()),
                )
                .body(Body::from(arrow_in.clone()))
                .expect("build arrow offload request"),
        )
        .await
        .expect("arrow offload response");
    assert_eq!(raw_resp.status(), StatusCode::OK);
    let headers = raw_resp.headers().clone();
    assert_eq!(
        headers
            .get("content-type")
            .and_then(|value| value.to_str().ok()),
        Some(MIME_ARROW_FILE)
    );
    let receipt_hdr = headers
        .get(HEADER_RECEIPT_DIGEST)
        .and_then(|value| value.to_str().ok())
        .expect("receipt digest header present");
    assert_eq!(receipt_hdr.len(), 64);
    assert_eq!(
        headers
            .get(HEADER_ROWS_OUT)
            .and_then(|value| value.to_str().ok()),
        Some("3")
    );
    assert_eq!(
        headers
            .get(HEADER_OUT_OF_CORE_ACTIVE)
            .and_then(|value| value.to_str().ok()),
        Some("false")
    );
    assert_eq!(
        headers
            .get(HEADER_CHUNKS_PROCESSED)
            .and_then(|value| value.to_str().ok()),
        Some("1")
    );

    let out_bytes = raw_resp
        .into_body()
        .collect()
        .await
        .expect("read arrow body")
        .to_bytes();
    let out_df = decode_arrow_ipc_bytes(&out_bytes, 1_048_576).expect("decode output arrow ipc");
    assert_eq!(out_df.height(), 3);
    assert_eq!(
        out_df
            .column("name")
            .expect("name column")
            .get(0)
            .expect("row 0")
            .to_string(),
        "\"ALICE\""
    );

    // 2. Chunked out-of-core execution via JSON envelope with explicit chunk_rows=2 on 5 rows -> 3 chunks.
    let chunk_req = json!({
        "pipeline_source": UPPERCASE_PIPELINE,
        "input_csv": "id,name\n1, a \n2, b \n3, c \n4, d \n5, e \n",
        "chunk_rows": 2,
        "max_memory_bytes": 16_777_216,
        "output_format": "json"
    });
    let chunk_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/offload/execute")
                .header("content-type", MIME_JSON)
                .header("accept", MIME_JSON)
                .body(Body::from(chunk_req.to_string()))
                .expect("build chunk offload request"),
        )
        .await
        .expect("chunk offload response");
    assert_eq!(chunk_resp.status(), StatusCode::OK);
    assert_eq!(
        chunk_resp
            .headers()
            .get(HEADER_OUT_OF_CORE_ACTIVE)
            .and_then(|value| value.to_str().ok()),
        Some("true")
    );
    assert_eq!(
        chunk_resp
            .headers()
            .get(HEADER_CHUNKS_PROCESSED)
            .and_then(|value| value.to_str().ok()),
        Some("3")
    );
    let env_json: Value = serde_json::from_slice(
        &chunk_resp
            .into_body()
            .collect()
            .await
            .expect("chunk body")
            .to_bytes(),
    )
    .expect("decode json envelope");
    assert_eq!(env_json["schema_version"], OFFLOAD_SCHEMA_VERSION);
    assert_eq!(env_json["out_of_core_active"], true);
    assert_eq!(env_json["chunks_processed"], 3);
    assert_eq!(env_json["rows_out"], 5);
    assert_eq!(env_json["output_rows"][0]["name"], "A");
    assert_eq!(env_json["output_rows"][4]["name"], "E");

    // 3. Fail-closed on disallowed host filesystem paths in pipeline spec.
    let hostile_pipeline = r#"{
      version = "0.1.0",
      io = {
        input_files = ["/etc/passwd"],
        output_format = "csv"
      },
      pipeline = [
        { id = "n1", name = "Read Host", input_source = "original", transformations = [] }
      ]
    }"#;
    let hostile_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/offload/execute")
                .header("content-type", MIME_JSON)
                .body(Body::from(
                    json!({
                        "pipeline_source": hostile_pipeline,
                        "input_csv": "id\n1\n"
                    })
                    .to_string(),
                ))
                .expect("build hostile request"),
        )
        .await
        .expect("hostile response");
    assert_eq!(hostile_resp.status(), StatusCode::FORBIDDEN);

    // 4. Fail-closed on invalid chunk_rows header.
    let bad_chunk_resp = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/offload/execute")
                .header("content-type", MIME_CSV)
                .header(
                    HEADER_PIPELINE_BASE64,
                    encode_base64(UPPERCASE_PIPELINE.as_bytes()),
                )
                .header(HEADER_CHUNK_ROWS, "0")
                .body(Body::from("id,name\n1,a\n"))
                .expect("build bad chunk request"),
        )
        .await
        .expect("bad chunk response");
    assert_eq!(bad_chunk_resp.status(), StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn mcp_bridge_exposes_and_executes_all_three_workbench_tools() -> AgentResult<()> {
    let transport = InProcessRpcTransport {
        state: build_state(),
    };
    let mut counter: u64 = 0;

    // 1. tools/list contains all 3 closed-schema workbench tools.
    let list_reply = handle_mcp_jsonrpc_message(
        &transport,
        &mut counter,
        json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }),
    )
    .await?
    .expect("tools/list reply");
    let tool_names: Vec<&str> = list_reply["result"]["tools"]
        .as_array()
        .expect("tools array")
        .iter()
        .filter_map(|item| item.get("name").and_then(Value::as_str))
        .collect();
    assert!(tool_names.contains(&TOOL_PROFILE_SCHEMA));
    assert!(tool_names.contains(&TOOL_SYNTHESIZE_PIPELINE));
    assert!(tool_names.contains(&TOOL_DIFF_TABLES));

    // 2. Call seaglass_profile_schema and verify zero-PII redaction.
    let profile_reply = handle_mcp_jsonrpc_message(
        &transport,
        &mut counter,
        json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {
                "name": TOOL_PROFILE_SCHEMA,
                "arguments": { "input_csv": "id,secret\n1,MCP_CANARY_DO_NOT_LEAK\n" }
            }
        }),
    )
    .await?
    .expect("profile tool reply");
    let profile_text = profile_reply["result"]["content"][0]["text"]
        .as_str()
        .expect("profile text");
    assert!(!profile_text.contains("MCP_CANARY_DO_NOT_LEAK"));
    let profile_payload: SchemaProfileResponse =
        serde_json::from_str(profile_text).expect("parse profile tool json");
    assert_eq!(profile_payload.schema_version, SCHEMA_PROFILE_VERSION);
    assert!(profile_payload.values_redacted);

    // 3. Call seaglass_synthesize_pipeline.
    let synth_reply = handle_mcp_jsonrpc_message(
        &transport,
        &mut counter,
        json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": TOOL_SYNTHESIZE_PIPELINE,
                "arguments": {
                    "input_columns": ["id", "name"],
                    "operations": [{ "op": "uppercase", "column": "name" }]
                }
            }
        }),
    )
    .await?
    .expect("synth tool reply");
    assert_eq!(synth_reply["result"]["isError"], false);
    let synth_payload: SynthesizePipelineResponse = serde_json::from_str(
        synth_reply["result"]["content"][0]["text"]
            .as_str()
            .expect("synth text"),
    )
    .expect("parse synth tool json");
    assert!(synth_payload.validation_passed);

    // 4. Call seaglass_diff_tables and verify zero-PII redaction.
    let diff_reply = handle_mcp_jsonrpc_message(
        &transport,
        &mut counter,
        json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": {
                "name": TOOL_DIFF_TABLES,
                "arguments": {
                    "left": { "input_csv": "id,val\n1,SECRET_L\n" },
                    "right": { "input_csv": "id,val\n1,SECRET_R\n" },
                    "key_columns": ["id"]
                }
            }
        }),
    )
    .await?
    .expect("diff tool reply");
    let diff_text = diff_reply["result"]["content"][0]["text"]
        .as_str()
        .expect("diff text");
    assert!(!diff_text.contains("SECRET_L") && !diff_text.contains("SECRET_R"));
    let diff_payload: TableDiffResponse =
        serde_json::from_str(diff_text).expect("parse diff tool json");
    assert_eq!(diff_payload.modified_rows, 1);
    assert!(diff_payload.values_redacted);

    Ok(())
}
