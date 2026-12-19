const MCP_TOOL_CALL_FIELDS: &[ContractField] = &[
    field("arguments", FieldContract::Dyn, false),
    field("name", FieldContract::NonEmptyString, true),
];
const MCP_TOOL_RESPONSE_FIELDS: &[ContractField] = &[field("content", FieldContract::Dyn, true)];
const MCP_RESOURCE_RESPONSE_FIELDS: &[ContractField] = &[
    field("content", FieldContract::Dyn, true),
    field("mime_type", FieldContract::MimeLike, true),
    field("uri", FieldContract::UriLike, true),
];
const MCP_ERROR_FIELDS: &[ContractField] = &[
    field("entity", FieldContract::String, false),
    field("kind", FieldContract::Enum(MCP_ERROR_KIND), true),
    field("message", FieldContract::String, true),
    field("path", FieldContract::String, false),
    field("retryable", FieldContract::Bool, true),
];
const MCP_DEFS: &[ContractDef] = &[
    def("McpAgentError", MCP_ERROR_FIELDS),
    def("McpResourceResponse", MCP_RESOURCE_RESPONSE_FIELDS),
    def("McpToolCall", MCP_TOOL_CALL_FIELDS),
    def("McpToolResponse", MCP_TOOL_RESPONSE_FIELDS),
];

const RECEIPT_DIGEST_FIELDS: &[ContractField] = &[
    field("algorithm", FieldContract::Enum(&["blake3-256"]), true),
    field("hex", FieldContract::Blake3Hex, true),
];
const RECEIPT_CONTENT_ADDRESSED_DIGEST_FIELDS: &[ContractField] = &[
    field("algorithm", FieldContract::Enum(&["blake3-256"]), true),
    field("canonicalization", FieldContract::String, true),
    field("hex", FieldContract::Blake3Hex, true),
];
const STREAMING_CHUNK_ESTIMATE_KIND: &[&str] = &["known", "unknown"];
const STREAMING_CHUNK_ESTIMATE_FIELDS: &[ContractField] = &[
    field("chunks", FieldContract::NonNegativeInteger, false),
    field(
        "kind",
        FieldContract::Enum(STREAMING_CHUNK_ESTIMATE_KIND),
        true,
    ),
    field("reason", FieldContract::String, false),
];
/// A `null`-accepting contract for a Rust `Option` field.
///
/// Nullable fields are declared optional as well: `to_nickel` drops null object fields, so
/// a receipt validated through it shows the field as absent, while a null-preserving
/// renderer shows `null`. Requiring the field would reject the first path.
const NULLABLE_NON_NEGATIVE_INTEGER: FieldContract =
    FieldContract::Nullable(&FieldContract::NonNegativeInteger);
const NULLABLE_STRING: FieldContract = FieldContract::Nullable(&FieldContract::String);
const NULLABLE_AUDIT_DIGEST: FieldContract =
    FieldContract::Nullable(&FieldContract::Named("AuditDigest"));
const NULLABLE_REJECTED_OUTPUT: FieldContract =
    FieldContract::Nullable(&FieldContract::Named("RejectedOutput"));
const RECEIPT_FACTS_FIELDS: &[ContractField] = &[
    field(
        "file_artifacts",
        FieldContract::Array("FileArtifact"),
        true,
    ),
    field("first_input_file_size_bytes", NULLABLE_NON_NEGATIVE_INTEGER, false),
    field("first_input_file_size_source", FieldContract::String, true),
    field(
        "first_input_file_size_unavailable_reason",
        NULLABLE_STRING,
        false,
    ),
    field(
        "streaming_chunk_estimate",
        FieldContract::Named("StreamingChunkEstimate"),
        true,
    ),
    field(
        "streaming_progress",
        FieldContract::Named("StreamingProgressFacts"),
        true,
    ),
];
const RECEIPT_STREAMING_PROGRESS_FIELDS: &[ContractField] = &[
    field("approximate", FieldContract::Bool, true),
    field("chunk_row_count", NULLABLE_NON_NEGATIVE_INTEGER, false),
    field("estimate_method", FieldContract::String, true),
    field("row_count", NULLABLE_NON_NEGATIVE_INTEGER, false),
    field("source_byte_count", NULLABLE_NON_NEGATIVE_INTEGER, false),
    field("unknown_reason", NULLABLE_STRING, false),
];
const RECEIPT_FILE_ARTIFACT_FIELDS: &[ContractField] = &[
    field("artifact_identity", FieldContract::String, true),
    field("digest", NULLABLE_AUDIT_DIGEST, false),
    field("direction", FieldContract::String, true),
    field("format", FieldContract::String, true),
    field("platform", FieldContract::String, true),
    field("support_decision", FieldContract::String, true),
    field("unavailable_reason", NULLABLE_STRING, false),
];
const RECEIPT_EXPORT_EFFECT_FIELDS: &[ContractField] = &[
    field("chunk_index", FieldContract::NonNegativeInteger, true),
    field(
        "csv_formula_policy",
        FieldContract::Enum(&["escape", "preserve", "reject"]),
        false,
    ),
    field("format", FieldContract::String, true),
    field("node_id", FieldContract::String, true),
    field("node_index", FieldContract::NonNegativeInteger, true),
    field("transformation_index", FieldContract::NonNegativeInteger, true),
];
const EXECUTION_RECEIPT_FIELDS: &[ContractField] = &[
    field("cache_hits", FieldContract::NonNegativeInteger, true),
    field("cache_misses", FieldContract::NonNegativeInteger, true),
    field("diagnostics", FieldContract::Array("String"), true),
    field(
        "execution_options_digest",
        FieldContract::Named("ContentAddressedDigest"),
        true,
    ),
    field("execution_timestamp", FieldContract::Timestamp, true),
    field(
        "export_effects",
        FieldContract::Array("ExportEffect"),
        false,
    ),
    field("facts", FieldContract::Named("ExecutionFacts"), true),
    field("nodes", FieldContract::Array("Dyn"), true),
    field("options", FieldContract::Dyn, true),
    field("output_digest", FieldContract::Named("AuditDigest"), true),
    field(
        "pipeline_behavior_digest",
        FieldContract::Named("ContentAddressedDigest"),
        true,
    ),
    field("pipeline_digest", FieldContract::Named("AuditDigest"), true),
    field("plan", FieldContract::Dyn, true),
    field("rejected_output", NULLABLE_REJECTED_OUTPUT, false),
    field("run_id", FieldContract::String, true),
    field(
        "schema_version",
        FieldContract::ExactNumber(EXECUTION_RECEIPT_SCHEMA_VERSION),
        true,
    ),
];
const REJECTED_OUTPUT_FIELDS: &[ContractField] = &[
    field("digest", FieldContract::Named("AuditDigest"), true),
    field("rows", FieldContract::NonNegativeInteger, true),
];
const EXECUTION_FAILURE_RECEIPT_FIELDS: &[ContractField] = &[
    field("cache_hits", FieldContract::NonNegativeInteger, true),
    field("cache_misses", FieldContract::NonNegativeInteger, true),
    field("diagnostics", FieldContract::Array("String"), true),
    field("error", FieldContract::String, true),
    field(
        "execution_options_digest",
        FieldContract::Named("ContentAddressedDigest"),
        true,
    ),
    field("execution_timestamp", FieldContract::Timestamp, true),
    field(
        "export_effects",
        FieldContract::Array("ExportEffect"),
        false,
    ),
    field("facts", FieldContract::Named("ExecutionFacts"), true),
    field("failed_phase", FieldContract::String, true),
    field("nodes", FieldContract::Array("Dyn"), true),
    field("options", FieldContract::Dyn, true),
    field(
        "pipeline_behavior_digest",
        FieldContract::Named("ContentAddressedDigest"),
        true,
    ),
    field("pipeline_digest", FieldContract::Named("AuditDigest"), true),
    field(
        "schema_version",
        FieldContract::ExactNumber(EXECUTION_RECEIPT_SCHEMA_VERSION),
        true,
    ),
];
const RECEIPT_DEFS: &[ContractDef] = &[
    def("AuditDigest", RECEIPT_DIGEST_FIELDS),
    def("RejectedOutput", REJECTED_OUTPUT_FIELDS),
    def(
        "ContentAddressedDigest",
        RECEIPT_CONTENT_ADDRESSED_DIGEST_FIELDS,
    ),
    def("ExecutionFailureReceipt", EXECUTION_FAILURE_RECEIPT_FIELDS),
    def("ExecutionFacts", RECEIPT_FACTS_FIELDS),
    def("ExecutionReceipt", EXECUTION_RECEIPT_FIELDS),
    def("ExportEffect", RECEIPT_EXPORT_EFFECT_FIELDS),
    def("FileArtifact", RECEIPT_FILE_ARTIFACT_FIELDS),
    def("StreamingChunkEstimate", STREAMING_CHUNK_ESTIMATE_FIELDS),
    def("StreamingProgressFacts", RECEIPT_STREAMING_PROGRESS_FIELDS),
];

pub const CONTRACT_FAMILIES: &[ContractFamily] = &[
    ContractFamily {
        id: "agent-session",
        source_truth: "rust-derived",
        root_type: "AgentObservation",
        rust_source_type: "seaglass_agent_session::{AgentObservation,AgentEvent,AgentSessionEvent,AgentError}",
        rust_source_file: "seaglass-agent-session/src/lib.rs",
        generated_contract_path: "seaglass-config-nickel/src/contracts/generated/agent-session.ncl",
        fixture_paths: &[
            "seaglass-config-nickel/tests/fixtures/rust-derived-contracts/agent-session-observation.json",
            "seaglass-config-nickel/tests/fixtures/rust-derived-contracts/agent-event.json",
            "seaglass-config-nickel/tests/fixtures/rust-derived-contracts/agent-session-event.json",
            "seaglass-config-nickel/tests/fixtures/rust-derived-contracts/agent-error.json",
        ],
        generation_command: DEFAULT_RUST_DERIVED_GENERATION_COMMAND,
        validation_command: DEFAULT_RUST_DERIVED_VALIDATION_COMMAND,
        closed: true,
        versioned: false,
        definitions: AGENT_SESSION_DEFS,
    },
    ContractFamily {
        id: "mcp",
        source_truth: "rust-derived",
        root_type: "McpToolCall",
        rust_source_type: "seaglass_agent_session::mcp::{McpToolCall,McpResourceResponse,McpAgentError}",
        rust_source_file: "seaglass-agent-session/src/mcp.rs",
        generated_contract_path: "seaglass-config-nickel/src/contracts/generated/mcp.ncl",
        fixture_paths: &[
            "seaglass-config-nickel/tests/fixtures/rust-derived-contracts/mcp-resource-response.json",
            "seaglass-config-nickel/tests/fixtures/rust-derived-contracts/mcp-tool-call.json",
            "seaglass-config-nickel/tests/fixtures/rust-derived-contracts/mcp-error.json",
        ],
        generation_command: DEFAULT_RUST_DERIVED_GENERATION_COMMAND,
        validation_command: DEFAULT_RUST_DERIVED_VALIDATION_COMMAND,
        closed: true,
        versioned: false,
        definitions: MCP_DEFS,
    },
    ContractFamily {
        id: "receipt",
        source_truth: "rust-derived",
        root_type: "ExecutionReceipt",
        rust_source_type: "seaglass_pipeline::executor::audit_receipt::ExecutionReceipt",
        rust_source_file: "seaglass-pipeline/src/executor/audit_receipt.rs",
        generated_contract_path: RECEIPT_CONTRACT_PATH,
        fixture_paths: RECEIPT_FIXTURE_PATHS,
        generation_command: DEFAULT_RUST_DERIVED_GENERATION_COMMAND,
        validation_command: DEFAULT_RUST_DERIVED_VALIDATION_COMMAND,
        closed: true,
        versioned: true,
        definitions: RECEIPT_DEFS,
    },
];

pub const SELECTED_DOMAIN_ARTIFACT_PLANS: &[DomainArtifactPlan] = &[DomainArtifactPlan {
    domain_id: "receipt",
    owner_domain: RECEIPT_DOMAIN_OWNER,
    generated_contract_path: RECEIPT_CONTRACT_PATH,
    fixture_paths: RECEIPT_FIXTURE_PATHS,
    generation_command: RECEIPT_DOMAIN_GENERATION_COMMAND,
    validation_command: RECEIPT_DOMAIN_VALIDATION_COMMAND,
    compatibility_behavior: RECEIPT_COMPATIBILITY_BEHAVIOR,
    failure_modes: RECEIPT_FAILURE_MODES,
    allowed_exceptions: RECEIPT_ALLOWED_EXCEPTIONS,
}];

pub const NON_CANDIDATE_SURFACES: &[NonCandidateSurface] = &[
    NonCandidateSurface {
        id: "runtime-behavior",
        source_truth: "non-candidate",
        reason: "ordering, command behavior, permission transitions, and trust-mode decisions remain Rust runtime invariants",
    },
    NonCandidateSurface {
        id: "secrets-and-crypto",
        source_truth: "non-candidate",
        reason: "secret material, cryptographic internals, and wire discriminant ownership are not Nickel-owned validation surfaces",
    },
];
