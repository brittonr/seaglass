#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Unit tests for daemon route handlers.
//!
//! These test the axum handlers directly via `axum::test` without
//! starting an iroh endpoint — pure handler logic only.

use std::fmt::Display;
use std::future::Future;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, Response, StatusCode};
use axum::routing::{get, post, put};
use axum::Router;
use http_body_util::BodyExt;
use tower::ServiceExt;

use seaglass_daemon::pipeline_source::PIPELINE_SOURCE_MAX_BYTES;
use seaglass_daemon::routes::{health, pipeline, process};
use seaglass_daemon::state::{AppState, LoadedPipeline, PipelineMetadata};
use seaglass_test_time::merge_instant;

const TEST_NODE_ID: &str = "test-node-id";
const HEALTH_URI: &str = "/health";
const PIPELINE_URI: &str = "/pipeline";
const PROCESS_URI: &str = "/process";
const CSV_CONTENT_TYPE: &str = "text/csv";
const XML_CONTENT_TYPE: &str = "application/xml";
const PLAIN_TEXT_CONTENT_TYPE: &str = "text/plain";
const EMPTY_BODY: &str = "";
const INVALID_NICKEL_SOURCE: &str = "this is not valid nickel {{{";
const INVALID_UTF8_PIPELINE_BYTES: &[u8] = &[0xFF];
const OVERSIZED_PIPELINE_EXTRA_BYTES: usize = 1;
const OVERSIZED_BODY_FILL_BYTE: u8 = b'a';
const EXPECTED_UPPERCASE_NODE_COUNT: u32 = 1;
const UPPERCASE_INPUT_CSV: &str = "name,age\nalice,30\nbob,25";
const UPPERCASE_PIPELINE_SOURCE: &str = r#"{
  io = {
    delimiter = ",",
    has_header = true,
    input_files = [],
    input_format = "csv",
    output_format = "csv"
  },
  metadata = {
    author = "Test",
    created_at = "2025-01-01T00:00:00Z",
    description = "Test pipeline"
  },
  pipeline = [
    {
      id = "node_1",
      input_source = "original",
      name = "Uppercase Names",
      transformations = [
        {
          column = "name",
          description = "Convert to uppercase",
          enabled = true,
          index = 0,
          type = "UpperCase"
        }
      ]
    }
  ],
  version = "0.1.0"
}"#;

type TestResult<T> = Result<T, String>;

fn must_ok<T, E: Display>(result: Result<T, E>, context: &str) -> T {
    match result {
        Ok(value) => value,
        Err(error) => {
            assert!(false, "{context}: {error}");
            std::process::abort();
        }
    }
}

fn pipeline_node_count(pipeline: &seaglass_types::pipeline::Pipeline) -> u32 {
    match u32::try_from(pipeline.pipeline.len()) {
        Ok(node_count) => node_count,
        Err(_) => {
            assert!(false, "pipeline node count does not fit in u32");
            std::process::abort();
        }
    }
}

fn build_state() -> Arc<AppState> {
    Arc::new(AppState::new_at(TEST_NODE_ID.to_string(), merge_instant()))
}

fn build_current_thread_runtime() -> TestResult<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("current-thread runtime should build: {error}"))
}

fn build_multi_thread_runtime() -> TestResult<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("multi-thread runtime should build: {error}"))
}

fn run_async_test<F>(runtime: tokio::runtime::Runtime, future: F) -> TestResult<()>
where
    F: Future<Output = TestResult<()>>,
{
    runtime.block_on(future)
}

fn run_current_thread_test<F>(future: F) -> TestResult<()>
where
    F: Future<Output = TestResult<()>>,
{
    let runtime = build_current_thread_runtime()?;
    run_async_test(runtime, future)
}

fn run_multi_thread_test<F>(future: F) -> TestResult<()>
where
    F: Future<Output = TestResult<()>>,
{
    let runtime = build_multi_thread_runtime()?;
    run_async_test(runtime, future)
}

fn build_app_with_state(state: Arc<AppState>) -> Router {
    Router::new()
        .route(HEALTH_URI, get(health::health_handler))
        .route(PIPELINE_URI, put(pipeline::pipeline_handler))
        .route(PROCESS_URI, post(process::process_handler))
        .with_state(state)
}

fn build_app() -> Router {
    build_app_with_state(build_state())
}

struct RequestSpec<'a> {
    method: &'a str,
    uri: &'a str,
    content_type: Option<&'a str>,
    body: &'a str,
}

struct ProcessRequestSpec<'a> {
    content_type: &'a str,
    body: &'a str,
}

fn build_request(spec: RequestSpec<'_>) -> Request<Body> {
    let mut builder = Request::builder().method(spec.method).uri(spec.uri);
    if let Some(content_type_value) = spec.content_type {
        builder = builder.header("content-type", content_type_value);
    }
    must_ok(
        builder.body(Body::from(spec.body.to_owned())),
        "request should build",
    )
}

fn build_bytes_request(spec: RequestSpec<'_>, body: Vec<u8>) -> Request<Body> {
    let mut builder = Request::builder().method(spec.method).uri(spec.uri);
    if let Some(content_type_value) = spec.content_type {
        builder = builder.header("content-type", content_type_value);
    }
    must_ok(builder.body(Body::from(body)), "byte request should build")
}

fn health_request() -> Request<Body> {
    build_request(RequestSpec {
        method: "GET",
        uri: HEALTH_URI,
        content_type: None,
        body: EMPTY_BODY,
    })
}

fn pipeline_request(source: &str) -> Request<Body> {
    build_request(RequestSpec {
        method: "PUT",
        uri: PIPELINE_URI,
        content_type: None,
        body: source,
    })
}

fn pipeline_bytes_request(body: Vec<u8>) -> Request<Body> {
    build_bytes_request(
        RequestSpec {
            method: "PUT",
            uri: PIPELINE_URI,
            content_type: None,
            body: EMPTY_BODY,
        },
        body,
    )
}

fn oversized_pipeline_body() -> Vec<u8> {
    vec![OVERSIZED_BODY_FILL_BYTE; PIPELINE_SOURCE_MAX_BYTES + OVERSIZED_PIPELINE_EXTRA_BYTES]
}

fn process_request(spec: ProcessRequestSpec<'_>) -> Request<Body> {
    build_request(RequestSpec {
        method: "POST",
        uri: PROCESS_URI,
        content_type: Some(spec.content_type),
        body: spec.body,
    })
}

async fn send_request(app: &Router, request: Request<Body>, context: &str) -> Response<Body> {
    must_ok(app.clone().oneshot(request).await, context)
}

async fn response_bytes(response: Response<Body>, context: &str) -> Vec<u8> {
    let collected = must_ok(response.into_body().collect().await, context);
    collected.to_bytes().to_vec()
}

async fn response_json(response: Response<Body>, context: &str) -> serde_json::Value {
    let bytes = response_bytes(response, context).await;
    must_ok(
        serde_json::from_slice(bytes.as_slice()),
        "response body should parse as JSON",
    )
}

async fn response_text(response: Response<Body>, context: &str) -> String {
    let bytes = response_bytes(response, context).await;
    must_ok(String::from_utf8(bytes), "response body should be UTF-8")
}

fn assert_status(response: &Response<Body>, expected: StatusCode, context: &str) -> TestResult<()> {
    let actual = response.status();
    if actual == expected {
        Ok(())
    } else {
        Err(format!("{context}: expected {expected}, got {actual}"))
    }
}

fn assert_json_field_eq(
    json: &serde_json::Value,
    field: &str,
    expected: serde_json::Value,
    context: &str,
) -> TestResult<()> {
    let actual = json.get(field);
    if actual == Some(&expected) {
        Ok(())
    } else {
        Err(format!(
            "{context}: expected field `{field}` to be {expected}, got {actual:?}"
        ))
    }
}

struct ContainsAssertion<'a> {
    haystack: &'a str,
    needle: &'a str,
    context: &'a str,
}

fn assert_contains(assertion: ContainsAssertion<'_>) -> TestResult<()> {
    if assertion.haystack.contains(assertion.needle) {
        Ok(())
    } else {
        Err(format!(
            "{}: expected `{}` in `{}`",
            assertion.context, assertion.needle, assertion.haystack
        ))
    }
}

fn evaluate_pipeline(source: &str) -> seaglass_types::pipeline::Pipeline {
    must_ok(
        seaglass_config_nickel::evaluate_pipeline_strict_str(source),
        "Nickel pipeline should evaluate",
    )
}

fn debug_print_pipeline(pipeline: &seaglass_types::pipeline::Pipeline) {
    eprintln!("Pipeline nodes: {}", pipeline.pipeline.len());
    for node in &pipeline.pipeline {
        eprintln!(
            "  Node '{}' ({}): {} transforms",
            node.id,
            node.name,
            node.transformations.len()
        );
        for transformation in &node.transformations {
            eprintln!(
                "    type={}, column={}, enabled={}",
                transformation.type_name, transformation.column, transformation.enabled
            );
        }
    }
}

fn loaded_uppercase_pipeline() -> LoadedPipeline {
    let pipeline = evaluate_pipeline(UPPERCASE_PIPELINE_SOURCE);
    debug_print_pipeline(&pipeline);

    LoadedPipeline {
        metadata: PipelineMetadata {
            node_count: pipeline_node_count(&pipeline),
            input_columns: Vec::new(),
            output_columns: Vec::new(),
        },
        pipeline,
        source: UPPERCASE_PIPELINE_SOURCE.to_string(),
    }
}

async fn seed_uppercase_pipeline(state: &Arc<AppState>) {
    *state.pipeline.write().await = Some(loaded_uppercase_pipeline());
}

async fn assert_uppercase_process_response(app: &Router, context: &str) -> TestResult<()> {
    debug_assert_ne!(context, "", "assertion context must be set");
    debug_assert_ne!(
        UPPERCASE_INPUT_CSV, "",
        "uppercase input fixture must be set"
    );

    let response = send_request(
        app,
        process_request(ProcessRequestSpec {
            content_type: CSV_CONTENT_TYPE,
            body: UPPERCASE_INPUT_CSV,
        }),
        "process request should succeed",
    )
    .await;
    let status = response.status();
    if status != StatusCode::OK {
        let error_body = response_text(response, "process error response should be text").await;
        return Err(format!(
            "{context}: expected {}, got {status}: {error_body}",
            StatusCode::OK
        ));
    }

    let csv_output = response_text(response, "process response should be text").await;
    eprintln!("CSV output: {csv_output}");
    assert_contains(ContainsAssertion {
        haystack: &csv_output,
        needle: "ALICE",
        context,
    })?;
    assert_contains(ContainsAssertion {
        haystack: &csv_output,
        needle: "BOB",
        context,
    })
}

#[test]
fn test_health_returns_ok() -> TestResult<()> {
    run_current_thread_test(async {
        let app = build_app();
        let response = send_request(&app, health_request(), "health request should succeed").await;
        assert_status(&response, StatusCode::OK, "health should return OK")?;

        let json = response_json(response, "health response should be JSON").await;
        assert_json_field_eq(
            &json,
            "status",
            serde_json::Value::from("ok"),
            "health status",
        )?;
        assert_json_field_eq(
            &json,
            "node_id",
            serde_json::Value::from(TEST_NODE_ID),
            "health node_id",
        )?;
        assert_json_field_eq(
            &json,
            "pipeline_loaded",
            serde_json::Value::from(false),
            "health pipeline_loaded",
        )?;
        assert_json_field_eq(
            &json,
            "requests_processed",
            serde_json::Value::from(0),
            "health requests_processed",
        )
    })
}

#[test]
fn test_process_returns_400_when_no_pipeline() -> TestResult<()> {
    run_current_thread_test(async {
        let app = build_app();
        let response = send_request(
            &app,
            process_request(ProcessRequestSpec {
                content_type: CSV_CONTENT_TYPE,
                body: "name,age\nAlice,30\n",
            }),
            "process request without pipeline should succeed",
        )
        .await;

        assert_status(
            &response,
            StatusCode::BAD_REQUEST,
            "process without pipeline should return 400",
        )
    })
}

#[test]
fn test_process_returns_415_for_unsupported_content_type() -> TestResult<()> {
    run_current_thread_test(async {
        let app = build_app();
        let response = send_request(
            &app,
            process_request(ProcessRequestSpec {
                content_type: XML_CONTENT_TYPE,
                body: "<data/>",
            }),
            "process request with XML should succeed",
        )
        .await;

        assert_status(
            &response,
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "unsupported content type should return 415",
        )
    })
}

#[test]
fn test_pipeline_load_mutates_state_and_returns_response_fields() -> TestResult<()> {
    run_multi_thread_test(async {
        let state = build_state();
        let app = build_app_with_state(Arc::clone(&state));

        let response = send_request(
            &app,
            pipeline_request(UPPERCASE_PIPELINE_SOURCE),
            "pipeline load request should succeed",
        )
        .await;
        assert_status(&response, StatusCode::OK, "pipeline load should return OK")?;

        let json = response_json(response, "pipeline load response should be JSON").await;
        assert_json_field_eq(
            &json,
            "node_count",
            serde_json::Value::from(EXPECTED_UPPERCASE_NODE_COUNT),
            "pipeline load node_count",
        )?;
        assert_json_field_eq(
            &json,
            "input_columns",
            serde_json::Value::Array(Vec::new()),
            "pipeline load input columns",
        )?;
        assert_json_field_eq(
            &json,
            "output_columns",
            serde_json::Value::Array(Vec::new()),
            "pipeline load output columns",
        )?;

        let guard = state.pipeline.read().await;
        let loaded = guard
            .as_ref()
            .ok_or_else(|| "pipeline load should update daemon state".to_string())?;
        assert_eq!(loaded.source, UPPERCASE_PIPELINE_SOURCE);
        assert_eq!(loaded.metadata.node_count, EXPECTED_UPPERCASE_NODE_COUNT);
        Ok(())
    })
}

#[test]
fn test_pipeline_route_rejects_inline_credentials_without_replacing_loaded_pipeline(
) -> TestResult<()> {
    run_current_thread_test(async {
        let state = build_state();
        seed_uppercase_pipeline(&state).await;
        let app = build_app_with_state(Arc::clone(&state));
        let source = r#"{
          version = "0.1.0",
          io = { source_endpoint = {
            provider = "plugin:warehouse",
            endpoint = "incoming",
            params = { dsn_ref = "postgres://user:password@host/db" },
          } },
          pipeline = [],
        }"#;

        let response =
            send_request(&app, pipeline_request(source), "inline credential request").await;
        assert_status(
            &response,
            StatusCode::UNPROCESSABLE_ENTITY,
            "inline credential rejection",
        )?;
        let body = response_text(response, "rejection response should be UTF-8").await;
        assert!(body.contains("io.source_endpoint"), "{body}");
        assert!(!body.contains("user:password"), "{body}");

        let malformed_source = r#"{
          version = 2,
          io = { source_endpoint = {
            provider = "plugin:warehouse", endpoint = "incoming",
            params = { api_token = "violet-anvil" },
          } },
          pipeline = [],
        }"#;
        let response = send_request(
            &app,
            pipeline_request(malformed_source),
            "malformed credential request",
        )
        .await;
        assert_status(
            &response,
            StatusCode::UNPROCESSABLE_ENTITY,
            "malformed credential rejection",
        )?;
        let body = response_text(response, "malformed rejection response should be UTF-8").await;
        assert!(!body.contains("violet-anvil"), "{body}");

        let guard = state.pipeline.read().await;
        let loaded = guard
            .as_ref()
            .ok_or_else(|| "active pipeline was removed".to_string())?;
        assert_eq!(loaded.source, UPPERCASE_PIPELINE_SOURCE);
        Ok(())
    })
}

#[test]
fn test_pipeline_execute_uppercase() -> TestResult<()> {
    run_multi_thread_test(async {
        let app = build_app();

        let load_response = send_request(
            &app,
            pipeline_request(UPPERCASE_PIPELINE_SOURCE),
            "pipeline load request should succeed",
        )
        .await;
        assert_status(
            &load_response,
            StatusCode::OK,
            "pipeline load should return OK",
        )?;

        assert_uppercase_process_response(&app, "pipeline execute uppercase").await
    })
}

#[test]
fn test_pipeline_startup_load_then_process() -> TestResult<()> {
    run_multi_thread_test(async {
        let state = build_state();
        seed_uppercase_pipeline(&state).await;
        let app = build_app_with_state(state);

        assert_uppercase_process_response(&app, "startup-loaded pipeline should uppercase").await
    })
}

#[test]
fn test_pipeline_returns_413_for_oversized_body_without_state_change() -> TestResult<()> {
    run_current_thread_test(async {
        let state = build_state();
        let app = build_app_with_state(Arc::clone(&state));
        let response = send_request(
            &app,
            pipeline_bytes_request(oversized_pipeline_body()),
            "oversized pipeline request should complete",
        )
        .await;

        assert_status(
            &response,
            StatusCode::PAYLOAD_TOO_LARGE,
            "oversized pipeline should return 413",
        )?;
        assert!(state.pipeline.read().await.is_none());
        Ok(())
    })
}

#[test]
fn test_pipeline_returns_422_for_invalid_utf8_without_state_change() -> TestResult<()> {
    run_current_thread_test(async {
        let state = build_state();
        let app = build_app_with_state(Arc::clone(&state));
        let response = send_request(
            &app,
            pipeline_bytes_request(INVALID_UTF8_PIPELINE_BYTES.to_vec()),
            "invalid UTF-8 pipeline request should complete",
        )
        .await;

        assert_status(
            &response,
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid UTF-8 should return 422",
        )?;
        let json = response_json(response, "invalid UTF-8 response should be JSON").await;
        let error = json
            .get("error")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| "invalid UTF-8 response should include error".to_string())?;
        assert_contains(ContainsAssertion {
            haystack: error,
            needle: "invalid UTF-8",
            context: "invalid UTF-8 route error",
        })?;
        assert!(state.pipeline.read().await.is_none());
        Ok(())
    })
}

#[test]
fn test_pipeline_returns_422_for_invalid_nickel() -> TestResult<()> {
    run_current_thread_test(async {
        let app = build_app();
        let response = send_request(
            &app,
            build_request(RequestSpec {
                method: "PUT",
                uri: PIPELINE_URI,
                content_type: Some(PLAIN_TEXT_CONTENT_TYPE),
                body: INVALID_NICKEL_SOURCE,
            }),
            "invalid Nickel request should succeed",
        )
        .await;

        assert_status(
            &response,
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid Nickel should return 422",
        )
    })
}
