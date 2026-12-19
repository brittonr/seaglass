//! Public facade re-exporting hybrid Browser <-> Daemon Arrow IPC offload policy, client, and mappers.

pub use crate::services::hybrid::bridge::{
    build_offload_endpoint_url, decode_diff_response, decode_offload_response,
    decode_profile_response, decode_synthesize_response, diff_tables, execute_offload,
    profile_schema, synthesize_pipeline, EndpointRouteSpec, OffloadClientError,
    OffloadResponseHeaders, ROUTE_AI_PROFILE, ROUTE_AI_SYNTHESIZE, ROUTE_OFFLOAD_EXECUTE,
    ROUTE_TABLE_DIFF,
};
pub use crate::services::hybrid::mapping::{
    build_datalog_summary_from_preview, map_diff_response_to_studio, map_offload_status_to_studio,
    map_offload_streaming_telemetry, map_viewmodel_lineage_contracts_to_studio,
    map_viewmodel_table_diff_to_studio,
};
pub use crate::services::hybrid::routing::{
    decide_execution_target, validate_loopback_base_url, ExecutionTarget, LoopbackUrlError,
    OffloadDecision, OffloadMode, OffloadPolicy, DEFAULT_OFFLOAD_THRESHOLD_BYTES,
};
pub use crate::services::hybrid::wire::{
    DaemonColumnProfileEntryDto, DaemonOffloadColumnSummaryDto, DaemonOffloadExecuteRequestDto,
    DaemonOffloadExecuteResponseDto, DaemonOffloadOutputFormatDto, DaemonSchemaProfileRequestDto,
    DaemonSchemaProfileResponseDto, DaemonSynthesisOperationDto,
    DaemonSynthesizePipelineRequestDto, DaemonSynthesizePipelineResponseDto,
    DaemonTableDiffCellChangeDto, DaemonTableDiffRequestDto, DaemonTableDiffResponseDto,
    DaemonTableDiffTypeChangeDto, DaemonTabularInputDto,
};
