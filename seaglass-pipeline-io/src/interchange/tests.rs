use super::*;

const CREATED_AT: &str = "2026-04-25T00:00:00Z";
const FAKE_CODEC_BYTES: &[u8] = b"fake-sg-document";
const FAKE_NICKEL_TEXT: &str = "# fake nickel pipeline";
const INVALID_JSON_TEXT: &str = "{not-json";
const INVALID_UTF8_BYTES: &[u8] = &[u8::MAX];
const LOG_LEVEL_DEBUG: &str = "debug";
const SELECTED_NODE_ID: &str = "ui-selected-node";
const TINY_PAYLOAD_LIMIT_BYTES: usize = 4;
const UNSUPPORTED_PRESERVES_SCHEMA_VERSION: &str = "seaglass.pipeline-spec.v1";
#[cfg(feature = "document-codec")]
const CORRUPT_DOCUMENT_BYTES: &[u8] = b"not-an-automerge-document";
const FAKE_CODEC_FAILURE: &str = "codec unavailable";
const FAKE_NICKEL_FAILURE: &str = "nickel evaluator unavailable";

fn sample_pipeline_spec() -> seaglass_kernel::pipeline::PipelineSpec {
    let mut spec = seaglass_kernel::pipeline::PipelineSpec::new(CREATED_AT.to_string());
    spec.execution.log_level = LOG_LEVEL_DEBUG.to_string();
    spec
}

mod basics;
mod codecs;
mod durable;
mod limits;
