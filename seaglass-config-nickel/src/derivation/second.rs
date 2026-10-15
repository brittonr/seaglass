const OMITTED_FIELDS: &[ContractField] = &[
    field("artifacts", FieldContract::NonNegativeInteger, true),
    field("audit_events", FieldContract::NonNegativeInteger, true),
    field("bytes", FieldContract::NonNegativeInteger, true),
    field("graph_nodes", FieldContract::NonNegativeInteger, true),
];
const SESSION_FIELDS: &[ContractField] = &[
    field("command_watermark", FieldContract::String, false),
    field("dirty", FieldContract::Bool, true),
    field(
        "omitted",
        FieldContract::Named("AgentObservationOmitted"),
        true,
    ),
    field("revision", FieldContract::String, false),
    field("session_id", FieldContract::String, false),
    field("summary", FieldContract::String, false),
];
const NODE_FIELDS: &[ContractField] = &[
    field("id", FieldContract::NonEmptyString, true),
    field("kind", FieldContract::String, false),
    field("name", FieldContract::String, false),
    field(
        "transformation_count",
        FieldContract::NonNegativeInteger,
        true,
    ),
    field("validation_count", FieldContract::NonNegativeInteger, true),
];
const GRAPH_FIELDS: &[ContractField] = &[
    field("edge_count", FieldContract::NonNegativeInteger, true),
    field("node_count", FieldContract::NonNegativeInteger, true),
    field("nodes", FieldContract::Array("NodeObservation"), true),
];
const PIPELINE_FIELDS: &[ContractField] = &[
    field("dirty_node_count", FieldContract::NonNegativeInteger, true),
    field("has_input_data", FieldContract::Bool, true),
    field("node_count", FieldContract::NonNegativeInteger, true),
    field("summary", FieldContract::String, false),
];
const VALIDATION_FIELDS: &[ContractField] = &[
    field("error_count", FieldContract::NonNegativeInteger, true),
    field("status", FieldContract::Enum(VALIDATION_STATUS), true),
    field("summary", FieldContract::String, false),
    field("warning_count", FieldContract::NonNegativeInteger, true),
];
const PROGRESS_FIELDS: &[ContractField] = &[
    field("completed_nodes", FieldContract::NonNegativeInteger, true),
    field("current_node_id", FieldContract::String, false),
    field("total_nodes", FieldContract::NonNegativeInteger, true),
];
const PROJECT_FIELDS: &[ContractField] = &[
    field("id", FieldContract::NonEmptyString, true),
    field("name", FieldContract::String, false),
    field("revision", FieldContract::String, false),
];
const SELECTED_NODE_FIELDS: &[ContractField] = &[
    field("downstream_node_ids", FieldContract::Array("String"), true),
    field("input_artifacts", FieldContract::Array("String"), true),
    field("latest_execution_state", FieldContract::String, false),
    field("node", FieldContract::Named("NodeObservation"), false),
    field("output_artifacts", FieldContract::Array("String"), true),
    field("upstream_node_ids", FieldContract::Array("String"), true),
];
const DENIED_ACTION_FIELDS: &[ContractField] = &[
    field("kind", FieldContract::Dyn, true),
    field("permission", FieldContract::Dyn, true),
    field("reason", FieldContract::String, true),
    field("trust_profile", FieldContract::Dyn, true),
];
const EVENT_CURSOR_FIELDS: &[ContractField] = &[
    field("has_more", FieldContract::Bool, true),
    field("next_sequence", FieldContract::NonNegativeInteger, true),
];
const ARTIFACT_FIELDS: &[ContractField] = &[
    field("byte_count", FieldContract::NonNegativeInteger, false),
    field("handle", FieldContract::NonEmptyString, true),
    field("kind", FieldContract::NonEmptyString, true),
    field("mime_type", FieldContract::MimeLike, false),
    field("node_id", FieldContract::String, false),
    field("row_count", FieldContract::NonNegativeInteger, false),
    field("summary", FieldContract::String, false),
];
const RUN_FIELDS: &[ContractField] = &[
    field("artifact_count", FieldContract::NonNegativeInteger, true),
    field(
        "artifacts",
        FieldContract::Array("AgentArtifactObservation"),
        false,
    ),
    field("progress", FieldContract::Named("AgentRunProgress"), false),
    field("scope", FieldContract::Dyn, false),
    field("run_id", FieldContract::String, false),
    field("status", FieldContract::Enum(AGENT_SESSION_STATUS), true),
    field("summary", FieldContract::String, false),
];
const EVENT_SUMMARY_FIELDS: &[ContractField] = &[
    field("kind", FieldContract::Dyn, true),
    field("message", FieldContract::String, true),
];
const AUDIT_FIELDS: &[ContractField] = &[
    field("has_more", FieldContract::Bool, true),
    field(
        "recent_events",
        FieldContract::Array("AgentEventSummary"),
        true,
    ),
];
const ACTION_FIELDS: &[ContractField] = &[
    field("description", FieldContract::String, true),
    field("kind", FieldContract::Dyn, true),
    field("permission", FieldContract::Dyn, true),
];
const POLICY_FIELDS: &[ContractField] = &[
    field(
        "allowed_actions",
        FieldContract::Array("AgentAvailableAction"),
        true,
    ),
    field("trust_mode", FieldContract::Dyn, true),
    field("trust_profile", FieldContract::Dyn, true),
];
const AGENT_OBSERVATION_FIELDS: &[ContractField] = &[
    field("audit", FieldContract::Named("AuditObservation"), true),
    field(
        "available_actions",
        FieldContract::Array("AgentAvailableAction"),
        true,
    ),
    field(
        "denied_actions",
        FieldContract::Array("AgentDeniedAction"),
        false,
    ),
    field(
        "event_cursor",
        FieldContract::Named("AgentEventCursor"),
        false,
    ),
    field("graph", FieldContract::Named("GraphObservation"), true),
    field("latest_run", FieldContract::Named("RunObservation"), false),
    field(
        "latest_validation",
        FieldContract::Named("ValidationObservation"),
        false,
    ),
    field(
        "pipeline",
        FieldContract::Named("PipelineObservation"),
        true,
    ),
    field("project", FieldContract::Named("ProjectObservation"), false),
    field("policy", FieldContract::Named("AgentPolicy"), true),
    field(
        "selected_node",
        FieldContract::Named("SelectedNodeObservation"),
        false,
    ),
    field("selected_node_id", FieldContract::String, false),
    field(
        "session",
        FieldContract::Named("AgentSessionObservation"),
        true,
    ),
];

const AGENT_CHANGED_ENTITY_FIELDS: &[ContractField] = &[
    field("change", FieldContract::NonEmptyString, true),
    field("entity_id", FieldContract::NonEmptyString, true),
    field("entity_type", FieldContract::NonEmptyString, true),
];
const AGENT_EVENT_FIELDS: &[ContractField] = &[
    field(
        "affected_entities",
        FieldContract::Array("AgentChangedEntity"),
        true,
    ),
    field("kind", FieldContract::Enum(AGENT_EVENT_KIND), true),
    field("message", FieldContract::NonEmptyString, true),
    field("revision", FieldContract::String, false),
    field("sequence", FieldContract::NonNegativeInteger, false),
];
const AGENT_SESSION_EVENT_FIELDS: &[ContractField] = &[
    field(
        "affected_entities",
        FieldContract::Array("AgentChangedEntity"),
        true,
    ),
    field("kind", FieldContract::Enum(AGENT_EVENT_KIND), true),
    field("resource_handles", FieldContract::Array("String"), true),
    field("revision", FieldContract::String, false),
    field("sequence", FieldContract::NonNegativeInteger, true),
    field("summary", FieldContract::NonEmptyString, true),
];
const AGENT_ERROR_FIELDS: &[ContractField] = &[
    field("entity", FieldContract::String, false),
    field("kind", FieldContract::Enum(AGENT_ERROR_KIND), true),
    field("message", FieldContract::String, true),
    field("path", FieldContract::String, false),
    field("retryable", FieldContract::Bool, true),
];

const AGENT_SESSION_DEFS: &[ContractDef] = &[
    def("AgentArtifactObservation", ARTIFACT_FIELDS),
    def("AgentChangedEntity", AGENT_CHANGED_ENTITY_FIELDS),
    def("AgentError", AGENT_ERROR_FIELDS),
    def("AgentEvent", AGENT_EVENT_FIELDS),
    def("AgentAvailableAction", ACTION_FIELDS),
    def("AgentDeniedAction", DENIED_ACTION_FIELDS),
    def("AgentEventCursor", EVENT_CURSOR_FIELDS),
    def("AgentEventSummary", EVENT_SUMMARY_FIELDS),
    def("AgentSessionEvent", AGENT_SESSION_EVENT_FIELDS),
    def("AgentObservation", AGENT_OBSERVATION_FIELDS),
    def("AgentObservationOmitted", OMITTED_FIELDS),
    def("AgentPolicy", POLICY_FIELDS),
    def("AgentRunProgress", PROGRESS_FIELDS),
    def("AgentSessionObservation", SESSION_FIELDS),
    def("AuditObservation", AUDIT_FIELDS),
    def("GraphObservation", GRAPH_FIELDS),
    def("NodeObservation", NODE_FIELDS),
    def("PipelineObservation", PIPELINE_FIELDS),
    def("ProjectObservation", PROJECT_FIELDS),
    def("RunObservation", RUN_FIELDS),
    def("SelectedNodeObservation", SELECTED_NODE_FIELDS),
    def("ValidationObservation", VALIDATION_FIELDS),
];
