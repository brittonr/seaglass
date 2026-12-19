//! Pipeline-backed agent artifact query adapter.
//!
//! This adapter owns the selected agent-host runtime/dataframe path: protocol
//! handlers ask for artifact payloads through a port, while dataframe lookup,
//! paging, and payload presentation stay here.

use crate::ports::agent_artifact_queries::AgentArtifactQueryPort;
use seaglass_agent_session::model_owner::{
    AgentArtifactColumn, AgentArtifactPayload, AgentArtifactQuery, AgentArtifactQueryMode,
    AgentError, AgentErrorKind, AgentResult, ValidatedAgentArtifactQuery,
};
use seaglass_dataframe_model::dataframe_conversions::{DataFrameConversions, PageRequest};
use seaglass_dataframe_model::shared_df::SharedDataFrame;
use seaglass_types::pipeline::node::Node;
use seaglass_types::pipeline::Pipeline;

const ARTIFACT_HANDLE_FIELD: &str = "handles";
const ARTIFACT_PAGE_PATH: &str = "artifact.page";
const ARTIFACT_ROWS_PATH: &str = "artifact.rows";
const ARTIFACT_ROW_LIMIT_FIELD: &str = "row_limit";
const ARTIFACT_BYTE_LIMIT_FIELD: &str = "byte_limit";
const DATAFRAME_MIME_TYPE: &str = "application/vnd.seaglass.dataframe+json";
const HANDLE_PREFIX_LATEST: &str = "latest";
const OUTPUT_ARTIFACT_KIND: &str = "output";
const SPLIT_UNMATCHED_ARTIFACT_KIND: &str = "split_unmatched";
const NODE_PAYLOAD_KIND_PREFIX: &str = "node_";
const MIN_PAGE_ROWS: usize = 1;
const PAGE_CURSOR_INCREMENT: usize = 1;

/// Adapter over an already-materialized pipeline runtime state.
#[derive(Debug, Clone, Copy)]
pub struct PipelineAgentArtifactAdapter<'a> {
    pipeline: &'a Pipeline,
}

impl<'a> PipelineAgentArtifactAdapter<'a> {
    pub fn new(pipeline: &'a Pipeline) -> Self {
        Self { pipeline }
    }
}

// r[impl mcp-integration.agent-artifact-query-contract-completion.scenario.empty-handles]
impl AgentArtifactQueryPort for PipelineAgentArtifactAdapter<'_> {
    fn query_artifacts(&self, query: AgentArtifactQuery) -> AgentResult<Vec<AgentArtifactPayload>> {
        let query = query.validate()?;
        if query.handles().is_empty() {
            return Ok(Vec::new());
        }

        let mut remaining_bytes = query.byte_limit();
        let mut payloads = Vec::with_capacity(query.handles().len());
        for handle in query.handles() {
            let payload = payload_for_artifact_handle(self.pipeline, &query, handle)?;
            consume_row_content_budget(&payload, &mut remaining_bytes)?;
            payloads.push(payload);
        }
        Ok(payloads)
    }
}

fn payload_for_artifact_handle(
    pipeline: &Pipeline,
    query: &ValidatedAgentArtifactQuery,
    handle: &str,
) -> AgentResult<AgentArtifactPayload> {
    let parsed_handle = parse_latest_handle(handle)?;
    assert!(!parsed_handle.node_id.is_empty());
    assert!(!parsed_handle.kind.is_empty());
    let node = find_artifact_node(pipeline, &parsed_handle.node_id)?;
    let lookup = ArtifactLookup {
        kind: &parsed_handle.kind,
        handle,
    };
    let dataframe = dataframe_for_artifact(node, lookup)?;
    let identity = ArtifactPayloadIdentity {
        handle,
        node_id: &parsed_handle.node_id,
        kind: &parsed_handle.kind,
    };
    let mut payload = base_artifact_payload(identity, dataframe);
    attach_sample_rows(&mut payload, query, dataframe)?;
    Ok(payload)
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ParsedArtifactHandle {
    node_id: String,
    kind: String,
}

struct ArtifactLookup<'a> {
    kind: &'a str,
    handle: &'a str,
}

struct ArtifactPayloadIdentity<'a> {
    handle: &'a str,
    node_id: &'a str,
    kind: &'a str,
}

fn find_artifact_node<'a>(pipeline: &'a Pipeline, node_id: &str) -> AgentResult<&'a Node> {
    pipeline
        .pipeline
        .iter()
        .find(|node| node.id == node_id)
        .ok_or_else(|| {
            AgentError::validation(
                format!("artifact node '{node_id}' was not found"),
                Some(ARTIFACT_HANDLE_FIELD),
            )
        })
}

fn dataframe_for_artifact<'a>(
    node: &'a Node,
    lookup: ArtifactLookup<'_>,
) -> AgentResult<&'a SharedDataFrame> {
    match lookup.kind {
        OUTPUT_ARTIFACT_KIND => node.output_df.as_ref(),
        SPLIT_UNMATCHED_ARTIFACT_KIND => node.split_unmatched_df.as_ref(),
        _ => None,
    }
    .ok_or_else(|| {
        AgentError::validation(
            format!("artifact '{}' has no dataframe payload", lookup.handle),
            Some(ARTIFACT_HANDLE_FIELD),
        )
    })
}

fn base_artifact_payload(
    identity: ArtifactPayloadIdentity<'_>,
    dataframe: &SharedDataFrame,
) -> AgentArtifactPayload {
    AgentArtifactPayload {
        handle: identity.handle.to_string(),
        kind: format!("{NODE_PAYLOAD_KIND_PREFIX}{}", identity.kind),
        summary: Some(format!(
            "{} dataframe for node '{}'",
            identity.kind, identity.node_id
        )),
        node_id: Some(identity.node_id.to_string()),
        mime_type: Some(DATAFRAME_MIME_TYPE.to_string()),
        query_mode: AgentArtifactQueryMode::Metadata,
        schema: dataframe
            .column_info()
            .into_iter()
            .map(|(name, data_type)| AgentArtifactColumn {
                name,
                data_type: data_type.to_string(),
                nullable: None,
            })
            .collect(),
        sample_rows: Vec::new(),
        stats: Vec::new(),
        validation_findings: Vec::new(),
        row_count: Some(saturating_u64(dataframe.height())),
        byte_count: None,
        truncated: false,
        next_cursor: None,
        content_available: true,
    }
}

fn attach_sample_rows(
    payload: &mut AgentArtifactPayload,
    query: &ValidatedAgentArtifactQuery,
    dataframe: &SharedDataFrame,
) -> AgentResult<()> {
    payload.query_mode = query.mode();
    assert!(!payload.handle.is_empty());
    assert!(query.row_limit() > 0);
    if !query.mode().reads_rows() {
        return Ok(());
    }

    let max_artifact_rows = usize::try_from(query.row_limit())
        .map_err(|error| AgentError::validation(error.to_string(), Some(ARTIFACT_ROW_LIMIT_FIELD)))?
        .max(MIN_PAGE_ROWS);
    let page_index = usize::try_from(query.page_index())
        .map_err(|error| AgentError::validation(error.to_string(), Some(ARTIFACT_PAGE_PATH)))?;
    if dataframe.height() == 0 && page_index > 0 {
        return Err(artifact_page_error(
            "page is out of range for an empty artifact",
        ));
    }
    let page_df = dataframe
        .get_page(PageRequest {
            page_index,
            rows_per_page: max_artifact_rows,
        })
        .map_err(|error| AgentError::validation(error.to_string(), Some(ARTIFACT_PAGE_PATH)))?;
    payload.sample_rows = page_df
        .to_row_maps()
        .map_err(|error| AgentError::validation(error.to_string(), Some(ARTIFACT_ROWS_PATH)))?
        .into_iter()
        .map(serde_json::to_value)
        .collect::<Result<Vec<_>, _>>()
        .map_err(artifact_rows_serialization_error)?;
    let next_page_index = page_index
        .checked_add(PAGE_CURSOR_INCREMENT)
        .ok_or_else(|| artifact_page_error("next page index overflowed"))?;
    let next_page_start = next_page_index
        .checked_mul(max_artifact_rows)
        .ok_or_else(|| artifact_page_error("next page offset overflowed"))?;
    if next_page_start < dataframe.height() {
        payload.truncated = true;
        payload.next_cursor = Some(next_page_index.to_string());
    }
    Ok(())
}

// r[impl mcp-integration.agent-artifact-query-contract-completion.scenario.byte-budget]
fn consume_row_content_budget(
    payload: &AgentArtifactPayload,
    remaining_bytes: &mut u64,
) -> AgentResult<()> {
    let content_bytes = serialized_row_content_bytes(&payload.sample_rows)?;
    if content_bytes > *remaining_bytes {
        return Err(AgentError::validation(
            format!(
                "artifact row content requires {content_bytes} bytes but only {} bytes remain",
                *remaining_bytes
            ),
            Some(ARTIFACT_BYTE_LIMIT_FIELD),
        ));
    }
    *remaining_bytes = remaining_bytes.checked_sub(content_bytes).ok_or_else(|| {
        AgentError::validation(
            "artifact byte budget underflowed",
            Some(ARTIFACT_BYTE_LIMIT_FIELD),
        )
    })?;
    Ok(())
}

/// Count UTF-8 bytes in each deterministic JSON row, without outer transport framing.
fn serialized_row_content_bytes(rows: &[serde_json::Value]) -> AgentResult<u64> {
    let mut total_bytes = 0_u64;
    for row in rows {
        let encoded = serde_json::to_vec(row).map_err(artifact_rows_serialization_error)?;
        let row_bytes = u64::try_from(encoded.len()).map_err(|error| {
            AgentError::validation(error.to_string(), Some(ARTIFACT_BYTE_LIMIT_FIELD))
        })?;
        total_bytes = total_bytes.checked_add(row_bytes).ok_or_else(|| {
            AgentError::validation(
                "artifact row-content byte count overflowed",
                Some(ARTIFACT_BYTE_LIMIT_FIELD),
            )
        })?;
    }
    Ok(total_bytes)
}

fn artifact_rows_serialization_error(error: serde_json::Error) -> AgentError {
    AgentError {
        kind: AgentErrorKind::Serialization,
        message: error.to_string(),
        path: Some(ARTIFACT_ROWS_PATH.to_string()),
        entity: None,
        retryable: false,
    }
}

fn artifact_page_error(message: &str) -> AgentError {
    AgentError::validation(message, Some(ARTIFACT_PAGE_PATH))
}

fn parse_latest_handle(handle: &str) -> AgentResult<ParsedArtifactHandle> {
    let parts = handle.split(':').collect::<Vec<_>>();
    match parts.as_slice() {
        [prefix, node_id, kind]
            if *prefix == HANDLE_PREFIX_LATEST && !node_id.is_empty() && !kind.is_empty() =>
        {
            Ok(ParsedArtifactHandle {
                node_id: (*node_id).to_string(),
                kind: (*kind).to_string(),
            })
        }
        _ => Err(AgentError::validation(
            format!("unsupported artifact handle '{handle}'"),
            Some(ARTIFACT_HANDLE_FIELD),
        )),
    }
}

fn saturating_u64(value: usize) -> u64 {
    match u64::try_from(value) {
        Ok(count) => count,
        Err(_) => u64::MAX,
    }
}

#[cfg(test)]
#[allow(unknown_lints)]
#[allow(
    no_unwrap,
    reason = "agent artifact adapter tests use concise fixture assertions"
)]
mod tests {
    use super::*;
    use polars::df;
    use seaglass_dataframe_model::shared_df::IntoSharedDataFrame;

    const SAMPLE_ROW_LIMIT: u32 = 2;
    const SAMPLE_ROW_LIMIT_USIZE: usize = 2;
    const SAMPLE_BYTE_LIMIT: u64 = 4096;
    const SAMPLE_NODE_ID: &str = "source";
    const OUTPUT_HANDLE: &str = "latest:source:output";
    const METADATA_ROW_LIMIT: u32 = 1;

    #[test]
    fn adapter_returns_sample_rows_for_pipeline_output() {
        let pipeline = Pipeline::with_nodes(vec![node_with_output_df()]);
        let adapter = PipelineAgentArtifactAdapter::new(&pipeline);

        let payloads = adapter
            .query_artifacts(AgentArtifactQuery {
                handles: vec![OUTPUT_HANDLE.to_string()],
                mode: AgentArtifactQueryMode::Sample,
                maximum_row_count: SAMPLE_ROW_LIMIT,
                byte_limit_bytes: SAMPLE_BYTE_LIMIT,
                cursor: None,
            })
            .expect("output artifact should be available");

        assert_eq!(payloads.len(), 1);
        assert_eq!(payloads[0].handle, OUTPUT_HANDLE);
        assert_eq!(payloads[0].sample_rows.len(), SAMPLE_ROW_LIMIT_USIZE);
        assert!(payloads[0].truncated);
    }

    #[test]
    fn adapter_accepts_empty_query_without_pipeline_lookup() {
        let pipeline = Pipeline::new();
        let adapter = PipelineAgentArtifactAdapter::new(&pipeline);

        let payloads = adapter
            .query_artifacts(AgentArtifactQuery::default())
            .expect("empty query should not inspect pipeline artifacts");

        assert!(payloads.is_empty());
    }

    #[test]
    fn adapter_returns_later_page_without_spurious_cursor() {
        let pipeline = Pipeline::with_nodes(vec![node_with_output_df()]);
        let adapter = PipelineAgentArtifactAdapter::new(&pipeline);

        let payloads = adapter
            .query_artifacts(AgentArtifactQuery {
                handles: vec![OUTPUT_HANDLE.to_string()],
                mode: AgentArtifactQueryMode::Page,
                maximum_row_count: SAMPLE_ROW_LIMIT,
                byte_limit_bytes: SAMPLE_BYTE_LIMIT,
                cursor: Some("1".to_string()),
            })
            .expect("later page should be available");

        assert_eq!(payloads.len(), 1);
        assert_eq!(payloads[0].sample_rows.len(), 1);
        assert_eq!(payloads[0].sample_rows[0]["name"], "carol");
        assert!(!payloads[0].truncated);
        assert_eq!(payloads[0].next_cursor, None);
    }

    #[test]
    fn adapter_rejects_malformed_and_out_of_range_cursors() {
        let pipeline = Pipeline::with_nodes(vec![node_with_output_df()]);
        let adapter = PipelineAgentArtifactAdapter::new(&pipeline);
        let malformed = adapter
            .query_artifacts(AgentArtifactQuery {
                handles: vec![OUTPUT_HANDLE.to_string()],
                mode: AgentArtifactQueryMode::Page,
                maximum_row_count: SAMPLE_ROW_LIMIT,
                byte_limit_bytes: SAMPLE_BYTE_LIMIT,
                cursor: Some("not-a-page".to_string()),
            })
            .expect_err("malformed cursor must not read page zero");

        assert_eq!(malformed.kind, AgentErrorKind::Validation);
        assert_eq!(malformed.path.as_deref(), Some("cursor"));
        assert!(!malformed.retryable);

        let out_of_range = adapter
            .query_artifacts(AgentArtifactQuery {
                handles: vec![OUTPUT_HANDLE.to_string()],
                mode: AgentArtifactQueryMode::Page,
                maximum_row_count: SAMPLE_ROW_LIMIT,
                byte_limit_bytes: SAMPLE_BYTE_LIMIT,
                cursor: Some("2".to_string()),
            })
            .expect_err("out-of-range cursor must fail");

        assert_eq!(out_of_range.kind, AgentErrorKind::Validation);
        assert_eq!(out_of_range.path.as_deref(), Some(ARTIFACT_PAGE_PATH));
        assert!(!out_of_range.retryable);
    }

    #[test]
    fn adapter_enforces_exact_row_content_byte_boundary() {
        let pipeline = Pipeline::with_nodes(vec![node_with_output_df()]);
        let adapter = PipelineAgentArtifactAdapter::new(&pipeline);
        let reference = adapter
            .query_artifacts(AgentArtifactQuery {
                handles: vec![OUTPUT_HANDLE.to_string()],
                mode: AgentArtifactQueryMode::Sample,
                maximum_row_count: SAMPLE_ROW_LIMIT,
                byte_limit_bytes: SAMPLE_BYTE_LIMIT,
                cursor: None,
            })
            .expect("reference page should serialize");
        let exact_bytes = serialized_row_content_bytes(&reference[0].sample_rows)
            .expect("reference row bytes should be countable");
        assert!(exact_bytes > 0);

        let exact = adapter
            .query_artifacts(AgentArtifactQuery {
                handles: vec![OUTPUT_HANDLE.to_string()],
                mode: AgentArtifactQueryMode::Sample,
                maximum_row_count: SAMPLE_ROW_LIMIT,
                byte_limit_bytes: exact_bytes,
                cursor: None,
            })
            .expect("exact byte budget should pass");
        assert_eq!(exact[0].sample_rows, reference[0].sample_rows);

        let error = adapter
            .query_artifacts(AgentArtifactQuery {
                handles: vec![OUTPUT_HANDLE.to_string()],
                mode: AgentArtifactQueryMode::Sample,
                maximum_row_count: SAMPLE_ROW_LIMIT,
                byte_limit_bytes: exact_bytes - 1,
                cursor: None,
            })
            .expect_err("one byte below the page size must fail");

        assert_eq!(error.kind, AgentErrorKind::Validation);
        assert_eq!(error.path.as_deref(), Some(ARTIFACT_BYTE_LIMIT_FIELD));
        assert!(!error.retryable);
    }

    #[test]
    fn adapter_enforces_one_aggregate_budget_across_handles() {
        let pipeline = Pipeline::with_nodes(vec![node_with_output_df()]);
        let adapter = PipelineAgentArtifactAdapter::new(&pipeline);
        let one = adapter
            .query_artifacts(AgentArtifactQuery {
                handles: vec![OUTPUT_HANDLE.to_string()],
                mode: AgentArtifactQueryMode::Sample,
                maximum_row_count: METADATA_ROW_LIMIT,
                byte_limit_bytes: SAMPLE_BYTE_LIMIT,
                cursor: None,
            })
            .expect("one handle should serialize");
        let one_handle_bytes = serialized_row_content_bytes(&one[0].sample_rows)
            .expect("one handle row bytes should be countable");
        let handles = vec![OUTPUT_HANDLE.to_string(), OUTPUT_HANDLE.to_string()];
        let handle_count = u64::try_from(handles.len()).expect("handle count should fit u64");
        let two_handle_bytes = one_handle_bytes
            .checked_mul(handle_count)
            .expect("test byte budget should fit");

        let payloads = adapter
            .query_artifacts(AgentArtifactQuery {
                handles: handles.clone(),
                mode: AgentArtifactQueryMode::Sample,
                maximum_row_count: METADATA_ROW_LIMIT,
                byte_limit_bytes: two_handle_bytes,
                cursor: None,
            })
            .expect("aggregate exact budget should pass");
        assert_eq!(payloads.len(), handles.len());

        let error = adapter
            .query_artifacts(AgentArtifactQuery {
                handles,
                mode: AgentArtifactQueryMode::Sample,
                maximum_row_count: METADATA_ROW_LIMIT,
                byte_limit_bytes: one_handle_bytes,
                cursor: None,
            })
            .expect_err("second handle must not exceed aggregate budget");

        assert_eq!(error.kind, AgentErrorKind::Validation);
        assert_eq!(error.path.as_deref(), Some(ARTIFACT_BYTE_LIMIT_FIELD));
        assert!(!error.retryable);
    }

    #[test]
    fn adapter_rejects_missing_dataframe_payload() {
        let pipeline = Pipeline::with_nodes(vec![Node::new(
            SAMPLE_NODE_ID.try_into().expect("valid fixture ID"),
            "Source",
        )]);
        let adapter = PipelineAgentArtifactAdapter::new(&pipeline);

        let error = adapter
            .query_artifacts(AgentArtifactQuery {
                handles: vec![OUTPUT_HANDLE.to_string()],
                mode: AgentArtifactQueryMode::Metadata,
                maximum_row_count: METADATA_ROW_LIMIT,
                byte_limit_bytes: SAMPLE_BYTE_LIMIT,
                cursor: None,
            })
            .expect_err("missing dataframe should fail explicitly");

        assert_eq!(error.kind, AgentErrorKind::Validation);
        assert_eq!(error.path.as_deref(), Some(ARTIFACT_HANDLE_FIELD));
        assert!(error.message.contains("no dataframe payload"));
    }

    #[test]
    fn adapter_rejects_malformed_artifact_handles() {
        let pipeline = Pipeline::with_nodes(vec![node_with_output_df()]);
        let adapter = PipelineAgentArtifactAdapter::new(&pipeline);

        let error = adapter
            .query_artifacts(AgentArtifactQuery {
                handles: vec!["latest::output".to_string()],
                mode: AgentArtifactQueryMode::Metadata,
                maximum_row_count: METADATA_ROW_LIMIT,
                byte_limit_bytes: SAMPLE_BYTE_LIMIT,
                cursor: None,
            })
            .expect_err("empty node id should fail explicitly");

        assert_eq!(error.kind, AgentErrorKind::Validation);
        assert_eq!(error.path.as_deref(), Some(ARTIFACT_HANDLE_FIELD));
    }

    fn node_with_output_df() -> Node {
        let mut node = Node::new(
            (SAMPLE_NODE_ID).try_into().expect("valid fixture ID"),
            "Source",
        );
        node.output_df = Some(
            df!("name" => &["alice", "bob", "carol"])
                .expect("dataframe fixture should build")
                .into_shared(),
        );
        node
    }
}
