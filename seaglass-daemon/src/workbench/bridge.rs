//! Async daemon services and closed-schema MCP tool descriptors for the AI workbench.

/// MCP tool name for zero-PII tabular schema profiling.
pub const TOOL_PROFILE_SCHEMA: &str = "seaglass_profile_schema";
/// MCP tool name for deterministic Nickel pipeline synthesis and strict validation.
pub const TOOL_SYNTHESIZE_PIPELINE: &str = "seaglass_synthesize_pipeline";
/// MCP tool name for zero-PII semantic table diffing.
pub const TOOL_DIFF_TABLES: &str = "seaglass_diff_tables";

/// Execute zero-PII schema profiling on a blocking worker thread.
pub async fn profile_schema_service(
    request: super::inspector::SchemaProfileRequest,
) -> Result<super::inspector::SchemaProfileResponse, seaglass_agent_session::model_owner::AgentError>
{
    tokio::task::spawn_blocking(move || super::inspector::profile_schema_request(&request))
        .await
        .map_err(|error| execution_agent_error(format!("schema profile task failed: {error}")))?
        .map_err(payload_error_to_agent)
}

/// Execute declarative Nickel pipeline synthesis and strict evaluation on a blocking worker thread.
pub async fn synthesize_pipeline_service(
    request: super::render::SynthesizePipelineRequest,
) -> Result<
    super::render::SynthesizePipelineResponse,
    seaglass_agent_session::model_owner::AgentError,
> {
    tokio::task::spawn_blocking(move || super::planner::synthesize_and_validate(&request))
        .await
        .map_err(|error| execution_agent_error(format!("pipeline synthesis task failed: {error}")))?
        .map_err(synthesis_error_to_agent)
}

/// Execute zero-PII semantic table diffing on a blocking worker thread.
pub async fn diff_tables_service(
    request: super::diffdto::TableDiffRequest,
) -> Result<super::diffdto::TableDiffResponse, seaglass_agent_session::model_owner::AgentError> {
    tokio::task::spawn_blocking(move || super::compare::diff_table_request(&request))
        .await
        .map_err(|error| execution_agent_error(format!("table diff task failed: {error}")))?
        .map_err(payload_error_to_agent)
}

/// Execute a hybrid browser-to-daemon offload request against `AppState`.
pub async fn execute_offload_service(
    state: &std::sync::Arc<crate::state::AppState>,
    pipeline_source: Option<String>,
    dataframe: polars::frame::DataFrame,
    budget: super::offloaddto::OffloadBudget,
    output_format: super::offloaddto::OffloadOutputFormat,
) -> Result<super::compute::OffloadExecOutput, super::offloaddto::OffloadError> {
    let pipeline = resolve_offload_pipeline(state, pipeline_source).await?;
    let provider_host = state
        .process_ports
        .read()
        .await
        .as_ref()
        .map(|attached| attached.capability());
    let execution_timestamp = offload_execution_timestamp();
    debug_assert!(budget.chunk_rows >= 1);
    debug_assert!(std::sync::Arc::strong_count(state) >= 1);

    let output = tokio::task::spawn_blocking(move || {
        super::compute::execute_offload_sync(super::compute::OffloadExecInput {
            pipeline: &pipeline,
            dataframe,
            budget,
            output_format,
            provider_host,
            execution_timestamp,
        })
    })
    .await
    .map_err(|error| super::offloaddto::OffloadError::Execution {
        reason: format!("offload task failed: {error}"),
    })??;
    state.increment_requests();
    Ok(output)
}

/// Build closed-schema MCP tool specs for the 3 AI Data Workbench tools.
pub fn ai_mcp_tool_specs() -> Vec<seaglass_agent_session::catalog_wire_owner::McpToolSpec> {
    vec![
        profile_schema_tool_spec(),
        synthesize_pipeline_tool_spec(),
        diff_tables_tool_spec(),
    ]
}

fn profile_schema_tool_spec() -> seaglass_agent_session::catalog_wire_owner::McpToolSpec {
    seaglass_agent_session::catalog_wire_owner::McpToolSpec {
        name: TOOL_PROFILE_SCHEMA.to_string(),
        description:
            "Compute a zero-PII column profile and BLAKE3 receipt over CSV, JSON rows, or Arrow IPC"
                .to_string(),
        input_schema: serde_json::json!({
            "type": "object",
            "additionalProperties": false,
            "properties": {
                "input_csv": { "type": "string" },
                "input_rows": { "type": "array", "items": { "type": "object" } },
                "arrow_ipc_base64": { "type": "string" }
            }
        }),
    }
}

fn synthesize_pipeline_tool_spec() -> seaglass_agent_session::catalog_wire_owner::McpToolSpec {
    seaglass_agent_session::catalog_wire_owner::McpToolSpec {
        name: TOOL_SYNTHESIZE_PIPELINE.to_string(),
        description:
            "Deterministically synthesize and strictly validate a Nickel (.ncl) pipeline recipe"
                .to_string(),
        input_schema: serde_json::json!({
            "type": "object",
            "additionalProperties": false,
            "required": ["input_columns"],
            "properties": {
                "input_columns": { "type": "array", "items": { "type": "string" }, "minItems": 1 },
                "operations": { "type": "array", "items": { "type": "object" } },
                "output_format": { "type": "string", "enum": ["csv", "json", "parquet", "arrow"] },
                "pipeline_name": { "type": "string" }
            }
        }),
    }
}

fn diff_tables_tool_spec() -> seaglass_agent_session::catalog_wire_owner::McpToolSpec {
    seaglass_agent_session::catalog_wire_owner::McpToolSpec {
        name: TOOL_DIFF_TABLES.to_string(),
        description:
            "Compare two bounded tables and emit a redacted-by-default BLAKE3-sealed diff receipt"
                .to_string(),
        input_schema: serde_json::json!({
            "type": "object",
            "additionalProperties": false,
            "required": ["left", "right"],
            "properties": {
                "left": { "type": "object" },
                "right": { "type": "object" },
                "key_columns": { "type": "array", "items": { "type": "string" } },
                "redact_values": { "type": "boolean", "default": true },
                "max_sample_changes": { "type": "integer", "minimum": 0, "maximum": 200 }
            }
        }),
    }
}

async fn resolve_offload_pipeline(
    state: &std::sync::Arc<crate::state::AppState>,
    pipeline_source: Option<String>,
) -> Result<seaglass_types::pipeline::Pipeline, super::offloaddto::OffloadError> {
    debug_assert!(std::sync::Arc::strong_count(state) >= 1);
    if let Some(source) = pipeline_source {
        debug_assert!(crate::pipeline_source::PIPELINE_SOURCE_MAX_BYTES > 0);
        return tokio::task::spawn_blocking(move || {
            let evaluator = crate::pipeline_source::NickelPipelineEvaluator;
            crate::pipeline_source::load_source_text(
                crate::pipeline_source::PipelineSourceText::new(source),
                &evaluator,
            )
            .map(|plan| plan.pipeline)
            .map_err(
                |error| super::offloaddto::OffloadError::PipelineEvaluation {
                    reason: error.to_string(),
                },
            )
        })
        .await
        .map_err(|error| super::offloaddto::OffloadError::Execution {
            reason: format!("pipeline evaluation task failed: {error}"),
        })?;
    }
    let guard = state.pipeline.read().await;
    guard
        .as_ref()
        .map(|loaded| loaded.pipeline.clone())
        .ok_or_else(|| super::offloaddto::OffloadError::InvalidInput {
            reason: "no pipeline loaded and no pipeline_source supplied".to_string(),
        })
}

fn payload_error_to_agent(
    error: super::codec::PayloadError,
) -> seaglass_agent_session::model_owner::AgentError {
    seaglass_agent_session::model_owner::AgentError::validation(error.to_string(), Some("input"))
}

fn synthesis_error_to_agent(
    error: super::render::SynthesisError,
) -> seaglass_agent_session::model_owner::AgentError {
    seaglass_agent_session::model_owner::AgentError::validation(
        error.to_string(),
        Some("operations"),
    )
}

fn execution_agent_error(message: String) -> seaglass_agent_session::model_owner::AgentError {
    seaglass_agent_session::model_owner::AgentError {
        kind: seaglass_agent_session::model_owner::AgentErrorKind::Execution,
        message,
        path: None,
        entity: None,
        retryable: false,
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_clock,
        reason = "daemon offload route shell captures semantic execution timestamp"
    )
)]
fn offload_execution_timestamp() -> chrono::DateTime<chrono::Utc> {
    chrono::Utc::now()
}
