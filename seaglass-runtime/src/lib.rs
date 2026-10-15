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

pub mod adapters;
pub mod execution;
pub mod export;
pub mod ports;
pub mod validation;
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
    execute_file, execute_in_memory, execute_prepared_file, preflight_file, preflight_in_memory,
    preflight_prepared_file, prepare_file_runtime_request, CacheConfig,
    DeterministicExecutionRequest, DeterministicExecutionRequestError, ExecutionFacts,
    ExecutionOptions, FactSource, FileArtifactDirection, FileArtifactFact, FileLoadPolicy,
    FileRuntimeRequest, InMemoryRuntimeRequest, ParallelConfig, PreparedFileRuntimeRequest,
    RuntimeExtensionPolicy, RuntimeFilePolicy, SteelRuntimePolicy, StreamingChunkEstimate,
    StreamingConfig, StreamingProgressEstimateMethod, StreamingProgressFacts,
};
pub use crate::export::{save_runtime_table_output, RuntimeOutputError};
pub use crate::validation::{load_and_validate_pipeline, PipelineValidationError};

pub use seaglass_pipeline::runtime::{
    bootstrap_runtime, RuntimeBackend, RuntimeColumn, RuntimeDataType, RuntimeError,
    RuntimeExecutionMetadata, RuntimeExecutionResult, RuntimePlanOutcome, RuntimePreflightMetadata,
    RuntimePreflightResult, RuntimeTable, RuntimeTableError, RuntimeValidationSummary,
    RuntimeValue,
};
pub use seaglass_types::pipeline::ValidationReport as RuntimeValidationReport;

/// Explicit compatibility exports for callers that still need executor-internal DTOs.
///
/// New embedding code should use crate-root runtime-owned DTOs and execution functions.
pub mod executor_compat {
    pub use seaglass_pipeline::cache::CacheConfig;
    pub use seaglass_pipeline::executor::{
        AuditDigest, CacheDecision, CacheReasonCode, CacheStatusCode, DecisionDiagnostic,
        DecisionReportMode, ExecutionDecisionReport, ExecutionFacts, ExecutionFailure,
        ExecutionFailureReceipt, ExecutionOptions, ExecutionReceipt, FactSource,
        FactSourceDecision, FactSummary, InputProvenanceCode, MaterializationDecision,
        NodeActionCode, NodeDecision, NodeReasonCode, NodeSinkDecision, PlanDecision,
        PlanOutcomeDecision, RuntimeExtensionPolicy, SchedulerDecision, SinkDecision,
        SteelRuntimePolicy, StreamingChunkEstimate, StreamingProgressEstimateMethod,
        StreamingProgressFacts, ValidationDecision, ValidationStatusCode,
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
