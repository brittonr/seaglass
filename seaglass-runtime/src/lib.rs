#![allow(clippy::module_name_repetitions)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Supported Rust embedding facade for Seaglass pipeline execution.
//!
//! This crate is the product-facing integration surface for host applications
//! that want to execute Seaglass pipelines without depending on CLI, web, UI,
//! viewmodel, or document internals. It re-exports the durable pipeline
//! contract, runtime request/result/table/error types, and stable execution
//! entrypoints from the shared runtime facade.
//!
//! Host integrations implement `seaglass_registry_model::ProviderEndpointHost` and
//! pass its caller-owned `ProviderHostCapability` in `ExecutionOptions`. The pure
//! contract owns admission errors; the pipeline adapter preserves configuration
//! versus authority-boundary failures without exposing executor types to hosts.

pub mod adapters;
mod provenance;
mod run;
mod tabcompare;
pub mod diff {
    #[cfg(not(target_arch = "wasm32"))]
    pub use crate::tabcompare::diff_tabular_files;
    pub use crate::tabcompare::{
        diff_csv_bytes, diff_json_rows, diff_runtime_tables, CellChangeKind, ColumnTypeChange,
        TableDiffCellChange, TableDiffError, TableDiffOptions, TableDiffReport,
        DEFAULT_MAX_SAMPLE_CHANGES, MAX_CELL_PREVIEW_CHARS, MAX_SAMPLE_CHANGES_LIMIT,
        TABLE_DIFF_SCHEMA_VERSION,
    };
}
pub mod lineage {
    pub use crate::provenance::{
        evaluate_referential_contracts, ContractViolation, DatalogContractCheckResult, LineageEdge,
        LineageGraph, ReferentialContractRule, CONTRACT_REPORT_SCHEMA_VERSION,
    };
}
pub mod execution {
    pub use crate::run::first::{
        CacheConfig, ExecutionFacts, FactSource, FileArtifactDirection, FileArtifactFact,
        FileLoadPolicy, ParallelConfig, RuntimeExtensionPolicy, SteelRuntimePolicy,
        StreamingChunkEstimate, StreamingConfig, StreamingProgressEstimateMethod,
        StreamingProgressFacts,
    };
    pub use crate::run::fourth::{
        execute_file, execute_in_memory, execute_prepared_file, execute_spec_with_optional_input,
        preflight_file, preflight_in_memory, preflight_prepared_file, prepare_file_runtime_request,
        FileRuntimeRequest, InMemoryRuntimeRequest, PreparedFileRuntimeRequest, RuntimeFilePolicy,
    };
    pub use crate::run::second::ExecutionOptions;
    pub use crate::run::third::{
        DeterministicExecutionRequest, DeterministicExecutionRequestError,
    };
}
pub mod export;
#[cfg(not(target_arch = "wasm32"))]
mod native;
pub mod ports;
#[cfg(not(target_arch = "wasm32"))]
mod scan;
#[cfg(not(target_arch = "wasm32"))]
pub mod process_ports {
    pub use crate::native::{
        attach_authorized_process_ports_from_files, attach_process_ports_from_configs,
        attach_process_ports_from_files, canonicalize_authorized_config_paths,
        decode_process_port_config_file, ProcessPortSession,
    };
    pub use crate::scan::{
        discover_authorized_process_ports, inspect_process_port_config_file,
        ProcessPortAttestationStatus, ProcessPortDiscoveryEntry,
    };
    pub use seaglass_registry_model::{
        decode_process_port_host_config_json, process_port_blake3_hex, AbiDataType, AbiDiagnostic,
        EndpointMetadata, EndpointMode, FieldSchema, PluginManifest, ProcessPortHandoffTransport,
        ProcessPortHostConfig, ProcessPortSessionMode, ProviderAdapterKind, ProviderCapability,
        ProviderHostCapability, ProviderHostError, TableSchema, TableSchemaRef,
        PROCESS_PORT_HOST_CONFIG_SCHEMA_VERSION, PROCESS_PORT_PROTOCOL_VERSION,
    };
}
mod check;
pub mod validation {
    pub use crate::check::{
        load_and_validate_pipeline, load_and_validate_pipeline_with_paths, PipelineValidationError,
    };
}
#[cfg(target_arch = "wasm32")]
pub mod web_cache;

/// Backend-neutral runtime core port owner module.
pub mod core_port {
    pub use crate::ports::*;
}

/// Concrete runtime adapter owner module.
pub mod adapter_owner {
    pub use crate::adapters::*;
    pub use crate::export::{
        dataframe_to_xml, reapply_node_transformations_at, runtime_table_to_dataframe,
        save_runtime_table_output, RuntimeOutputError,
    };
}

pub use crate::execution::{
    execute_file, execute_in_memory, execute_prepared_file, execute_spec_with_optional_input,
    preflight_file, preflight_in_memory, preflight_prepared_file, prepare_file_runtime_request,
    CacheConfig, DeterministicExecutionRequest, DeterministicExecutionRequestError, ExecutionFacts,
    ExecutionOptions, FactSource, FileArtifactDirection, FileArtifactFact, FileLoadPolicy,
    FileRuntimeRequest, InMemoryRuntimeRequest, ParallelConfig, PreparedFileRuntimeRequest,
    RuntimeExtensionPolicy, RuntimeFilePolicy, SteelRuntimePolicy, StreamingChunkEstimate,
    StreamingConfig, StreamingProgressEstimateMethod, StreamingProgressFacts,
};
pub use crate::export::{save_runtime_table_output, RuntimeOutputError};
pub use crate::validation::{
    load_and_validate_pipeline, load_and_validate_pipeline_with_paths, PipelineValidationError,
};

pub use seaglass_pipeline::runtime::{
    bootstrap_runtime, RuntimeBackend, RuntimeColumn, RuntimeDataType, RuntimeError,
    RuntimeExecutionMetadata, RuntimeExecutionResult, RuntimePlanOutcome, RuntimePreflightMetadata,
    RuntimePreflightResult, RuntimeTable, RuntimeTableError, RuntimeValidationSummary,
    RuntimeValue,
};
pub type RuntimeValidationReport = seaglass_types::pipeline::ValidationReport;

/// Explicit compatibility exports for callers that still need executor-internal DTOs.
///
/// New embedding code should use crate-root runtime-owned DTOs and execution functions.
pub mod executor_compat {
    pub use seaglass_pipeline::cache::CacheConfig;
    pub use seaglass_pipeline::executor::audit_receipt::REDACTED_DIAGNOSTIC;
    pub use seaglass_pipeline::executor::data_loading::{
        blank_csv_record_warning, csv_header_name_warnings, csv_header_only_warning,
        csv_input_column_names, csv_sampled_input_schema, validate_csv_input_file,
        validate_input_file_paths, DEFAULT_WHOLE_FILE_READ_LIMIT_BYTES,
    };
    pub use seaglass_pipeline::executor::output_path_policy::validate_relative_output_path;
    pub use seaglass_pipeline::executor::planner::validate_node_roles;
    pub use seaglass_pipeline::executor::{
        parquet_input_column_names, parquet_input_schema, pipeline_csv_delimiter,
        validate_csv_input_header, validate_excel_input_file, validate_json_input_file,
        validate_parquet_input_file, validate_xml_input_file,
    };
    pub use seaglass_pipeline::executor::{
        AuditDigest, CacheDecision, CacheReasonCode, CacheStatusCode, DecisionDiagnostic,
        DecisionReportMode, ExecutionDecisionReport, ExecutionFacts, ExecutionFailure,
        ExecutionFailureReceipt, ExecutionOptions, ExecutionReceipt, FactSource,
        FactSourceDecision, FactSummary, InputProvenanceCode, MaterializationDecision,
        NodeActionCode, NodeDecision, NodeReasonCode, NodeSinkDecision, PlanDecision,
        PlanOutcomeDecision, ProviderDiagnosticReceipt, ProviderSinkReceipt, ProviderSourceReceipt,
        ProviderTransformReceipt, RuntimeExtensionPolicy, SchedulerDecision, SinkDecision,
        SteelRuntimePolicy, StreamingChunkEstimate, StreamingModeCode,
        StreamingProgressEstimateMethod, StreamingProgressFacts, ValidationDecision,
        ValidationStatusCode,
    };
    pub use seaglass_pipeline::lazy_execution::{
        first_missing_input_column, missing_validation_columns, sql_type_warnings,
        InputStepProblem, MissingInputColumn, MissingRuleColumn, SqlTypeWarning,
    };
    pub use seaglass_pipeline::parallel::ParallelConfig;
    pub use seaglass_pipeline::runtime::{
        execute_file, execute_in_memory, execute_prepared_file, prepare_file_runtime_request,
        FileRuntimeRequest, InMemoryRuntimeRequest, PreparedFileRuntimeRequest, RuntimeFilePolicy,
    };
    pub use seaglass_pipeline::streaming::StreamingConfig;
}

/// Explicit compatibility exports for callers that inspect Steel adapter internals.
///
/// New embedding code should prefer runtime-owned execution metadata from the crate root.
pub mod steel_compat {
    pub use seaglass_pipeline::runtime::steel_runtime_adapter::{
        RuntimeSteelDeclaredSchemaIdentity, RuntimeSteelTransformationIdentity,
    };
}

pub use seaglass_kernel::pipeline::{
    config::{OutputMode, TransformationSpec},
    input::InputSource,
    spec::{NodeSpec, PipelineSpec},
};
