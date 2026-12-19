//! Verifiable AI Data Workbench services (profile, synthesize, diff) and Arrow IPC offload.

pub mod b64;
pub mod bridge;
pub mod codec;
pub mod compare;
pub mod compute;
pub mod diffdto;
pub mod guards;
pub mod httphelp;
pub mod inspector;
pub mod offloaddto;
pub mod planner;
pub mod render;
pub mod wire;

pub use b64::{decode_base64_strict, encode_base64};
pub use bridge::{
    ai_mcp_tool_specs, diff_tables_service, execute_offload_service, profile_schema_service,
    synthesize_pipeline_service, TOOL_DIFF_TABLES, TOOL_PROFILE_SCHEMA, TOOL_SYNTHESIZE_PIPELINE,
};
pub use codec::{
    canonical_blake3_hex, decode_arrow_ipc_bytes, decode_csv_bytes, decode_json_rows,
    decode_tabular_input, encode_arrow_ipc_bytes, PayloadError, TabularInput,
    MAX_WORKBENCH_PAYLOAD_BYTES, MIME_ARROW_FILE, MIME_ARROW_STREAM, MIME_CSV, MIME_JSON,
};
pub use compare::{diff_dataframes, diff_table_request};
pub use compute::{execute_offload_sync, OffloadExecInput, OffloadExecOutput};
pub use diffdto::{
    ColumnTypeChange, TableDiffCellChange, TableDiffRequest, TableDiffResponse,
    DEFAULT_MAX_SAMPLE_CHANGES, HARD_MAX_SAMPLE_CHANGES, TABLE_DIFF_VERSION,
};
pub use inspector::{
    profile_dataframe, profile_raw_http_bytes, profile_schema_request, ColumnProfileEntry,
    SchemaProfileRequest, SchemaProfileResponse, SCHEMA_PROFILE_VERSION,
};
pub use offloaddto::{
    resolve_output_format, validate_budget, validate_offload_pipeline_paths, OffloadBudget,
    OffloadColumnSummary, OffloadError, OffloadExecuteRequest, OffloadExecuteResponse,
    OffloadOutputFormat, DEFAULT_OFFLOAD_CHUNK_ROWS, HEADER_CHUNKS_PROCESSED, HEADER_CHUNK_ROWS,
    HEADER_MAX_MEMORY_BYTES, HEADER_OUT_OF_CORE_ACTIVE, HEADER_PIPELINE_BASE64,
    HEADER_RECEIPT_DIGEST, HEADER_ROWS_OUT, MAX_OFFLOAD_CHUNK_ROWS, MAX_OFFLOAD_MEMORY_BYTES,
    MAX_OFFLOAD_REQUEST_BYTES, MIN_OFFLOAD_MEMORY_BYTES, OFFLOAD_SCHEMA_VERSION,
};
pub use planner::synthesize_and_validate;
pub use render::{
    SynthesisError, SynthesisOperation, SynthesizePipelineRequest, SynthesizePipelineResponse,
    SYNTHESIS_SCHEMA_VERSION,
};
