//! Replayable dependency/import guard for modularity boundaries.
//!
//! Functional core: `classify_edge` maps an in-memory edge into a boundary
//! classification. Imperative shell: `check` reads Cargo/source files and feeds
//! facts to that classifier.

const FIRST_LINE_NUMBER: usize = 1;
const FILE_WALK_CAPACITY: usize = 1024;
const EDGE_CAPACITY: usize = 512;
const MAX_RENDERED_FINDINGS: usize = 40;
const RUST_EXTENSION: &str = "rs";
const CARGO_TOML: &str = "Cargo.toml";
const CARGO_PACKAGE_KEY: &str = "package";
const CARGO_DEPENDENCY_TABLE_PREFIXES: &[&str] = &[
    "dependencies.",
    "dev-dependencies.",
    "build-dependencies.",
    "workspace.dependencies.",
    "workspace.dev-dependencies.",
    "workspace.build-dependencies.",
];

const AUDITED_CRATES: &[AuditCrate] = &[
    AuditCrate {
        name: "seaglass-web",
        role: CrateRole::Shell,
    },
    AuditCrate {
        name: "seaglass-viewmodel",
        role: CrateRole::Viewmodel,
    },
    AuditCrate {
        name: "seaglass-pipeline",
        role: CrateRole::Executor,
    },
    AuditCrate {
        name: "seaglass-cli",
        role: CrateRole::Shell,
    },
    AuditCrate {
        name: "seaglass-mapping",
        role: CrateRole::Adapter,
    },
    AuditCrate {
        name: "seaglass-validation",
        role: CrateRole::CompatibilityFacade,
    },
    AuditCrate {
        name: "seaglass-transformations",
        role: CrateRole::CompatibilityFacade,
    },
    AuditCrate {
        name: "seaglass-ui",
        role: CrateRole::Shell,
    },
    AuditCrate {
        name: "seaglass-dataframe-display-adapter",
        role: CrateRole::Adapter,
    },
];

const TRACKED_TARGETS: &[TrackedTarget] = &[
    TrackedTarget::new("seaglass-types", TargetFamily::BroadFacade),
    TrackedTarget::new("seaglass-validation", TargetFamily::BroadFacade),
    TrackedTarget::new("seaglass-transformations", TargetFamily::BroadFacade),
    TrackedTarget::new("seaglass-pipeline", TargetFamily::BackendInternal),
    TrackedTarget::new("seaglass-document", TargetFamily::BackendInternal),
    TrackedTarget::new("seaglass-runtime", TargetFamily::RuntimeFacade),
    TrackedTarget::new("seaglass-viewmodel", TargetFamily::ViewmodelPort),
    TrackedTarget::new("seaglass-validation-core", TargetFamily::OwnerCrate),
    TrackedTarget::new("seaglass-validation-io", TargetFamily::OwnerCrate),
    TrackedTarget::new("seaglass-validation-viewmodel", TargetFamily::OwnerCrate),
    TrackedTarget::new("seaglass-registry-model", TargetFamily::OwnerCrate),
    TrackedTarget::new("seaglass-display-model", TargetFamily::OwnerCrate),
    TrackedTarget::new("seaglass-command-model", TargetFamily::OwnerCrate),
    TrackedTarget::new("seaglass-ui-model", TargetFamily::OwnerCrate),
    TrackedTarget::new("seaglass-data-io", TargetFamily::OwnerCrate),
    TrackedTarget::new("seaglass-dataframe-model", TargetFamily::OwnerCrate),
    TrackedTarget::new("seaglass-sample-data-provider", TargetFamily::OwnerCrate),
    TrackedTarget::new(
        "seaglass-dataframe-display-adapter",
        TargetFamily::OwnerCrate,
    ),
    TrackedTarget::new("seaglass-platform", TargetFamily::PlatformProvider),
    // Portable contracts belong to their pure owner, not the effectful platform adapter.
    TrackedTarget::new("seaglass-platform-core", TargetFamily::OwnerCrate),
    TrackedTarget::new("polars", TargetFamily::BackendInternal),
    TrackedTarget::new("polars-io", TargetFamily::BackendInternal),
    TrackedTarget::new("polars-lazy", TargetFamily::BackendInternal),
    TrackedTarget::new("dioxus", TargetFamily::ShellFramework),
    TrackedTarget::new("web-sys", TargetFamily::ShellFramework),
    TrackedTarget::new("wasm-bindgen", TargetFamily::ShellFramework),
];

const WEB_TYPES_BROAD_FACADE_BASELINE: usize = 142;
const VIEWMODEL_POLARS_BACKEND_BASELINE: usize = 5;
const VIEWMODEL_DIOXUS_SHELL_FRAMEWORK_BASELINE: usize = 3;
const VIEWMODEL_DOCUMENT_BACKEND_BASELINE: usize = 2;
const VIEWMODEL_TYPES_BROAD_FACADE_BASELINE: usize = 62;
const CLI_PIPELINE_BACKEND_BASELINE: usize = 28;
const CLI_POLARS_BACKEND_BASELINE: usize = 3;
const CLI_TYPES_BROAD_FACADE_BASELINE: usize = 36;
const PIPELINE_TYPES_BROAD_FACADE_BASELINE: usize = 85;

const REVIEWED_COMPLETION_BUDGETS: &[BoundaryBudget] = &[
    BoundaryBudget::budgeted(
        "seaglass-web",
        "seaglass-types",
        TargetFamily::BroadFacade,
        WEB_TYPES_BROAD_FACADE_BASELINE,
        "reviewed web broad-facade completion limit",
    ),
    BoundaryBudget::budgeted(
        "seaglass-cli",
        "seaglass-pipeline",
        TargetFamily::BackendInternal,
        CLI_PIPELINE_BACKEND_BASELINE,
        "reviewed CLI backend completion limit",
    ),
];

const SELECTED_BOUNDARY_BUDGETS: &[BoundaryBudget] = &[
    BoundaryBudget::budgeted(
        "seaglass-web",
        "seaglass-types",
        TargetFamily::BroadFacade,
        WEB_TYPES_BROAD_FACADE_BASELINE,
        "current web broad-facade debt from the guard-ratchet baseline",
    ),
    BoundaryBudget::budgeted(
        "seaglass-viewmodel",
        "polars",
        TargetFamily::BackendInternal,
        VIEWMODEL_POLARS_BACKEND_BASELINE,
        "current viewmodel backend-internal Polars debt from the guard-ratchet baseline",
    ),
    BoundaryBudget::budgeted(
        "seaglass-viewmodel",
        "dioxus",
        TargetFamily::ShellFramework,
        VIEWMODEL_DIOXUS_SHELL_FRAMEWORK_BASELINE,
        "current viewmodel shell-framework debt from the guard-ratchet baseline",
    ),
    BoundaryBudget::budgeted(
        "seaglass-viewmodel",
        "seaglass-document",
        TargetFamily::BackendInternal,
        VIEWMODEL_DOCUMENT_BACKEND_BASELINE,
        "document adapter extraction limit for the viewmodel compatibility facade",
    ),
    BoundaryBudget::budgeted(
        "seaglass-viewmodel",
        "seaglass-types",
        TargetFamily::BroadFacade,
        VIEWMODEL_TYPES_BROAD_FACADE_BASELINE,
        "viewmodel broad-facade limit after outward document adapter extraction",
    ),
    BoundaryBudget::budgeted(
        "seaglass-cli",
        "seaglass-pipeline",
        TargetFamily::BackendInternal,
        CLI_PIPELINE_BACKEND_BASELINE,
        "current CLI pipeline backend-internal debt from the guard-ratchet baseline",
    ),
    BoundaryBudget::budgeted(
        "seaglass-cli",
        "polars",
        TargetFamily::BackendInternal,
        CLI_POLARS_BACKEND_BASELINE,
        "CLI Polars limit after runtime display-port completion",
    ),
    BoundaryBudget::budgeted(
        "seaglass-cli",
        "seaglass-types",
        TargetFamily::BroadFacade,
        CLI_TYPES_BROAD_FACADE_BASELINE,
        "CLI broad-facade limit after runtime display-port completion",
    ),
    BoundaryBudget::budgeted(
        "seaglass-pipeline",
        "seaglass-types",
        TargetFamily::BroadFacade,
        PIPELINE_TYPES_BROAD_FACADE_BASELINE,
        "pipeline broad-facade limit after runtime-state owner extraction",
    ),
    BoundaryBudget::unbudgeted(
        "seaglass-web",
        "seaglass-pipeline",
        TargetFamily::BackendInternal,
        "no current web direct pipeline dependency is reviewed for this ratchet",
    ),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrateRole {
    Shell,
    Viewmodel,
    Executor,
    Adapter,
    CompatibilityFacade,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeKind {
    DirectDependency,
    SourceImport,
}

impl EdgeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DirectDependency => "direct-dependency",
            Self::SourceImport => "source-import",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetFamily {
    OwnerCrate,
    ViewmodelPort,
    RuntimeFacade,
    PlatformProvider,
    ShellFramework,
    BackendInternal,
    BroadFacade,
}

impl TargetFamily {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::OwnerCrate => "owner-crate",
            Self::ViewmodelPort => "viewmodel-port",
            Self::RuntimeFacade => "runtime-facade",
            Self::PlatformProvider => "platform-provider",
            Self::ShellFramework => "shell-framework",
            Self::BackendInternal => "backend-internal",
            Self::BroadFacade => "broad-facade",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BoundaryClass {
    OwnerOwned,
    ShellOwned,
    CompatibilityOnly,
    TestOnly,
    Unallowlisted,
}

impl BoundaryClass {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::OwnerOwned => "owner-owned",
            Self::ShellOwned => "shell-owned",
            Self::CompatibilityOnly => "compatibility-only",
            Self::TestOnly => "test-only",
            Self::Unallowlisted => "unallowlisted",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edge {
    pub dependent: String,
    pub dependent_role: CrateRole,
    pub target: String,
    pub target_family: TargetFamily,
    pub kind: EdgeKind,
    pub path: String,
    pub line: usize,
    pub text: String,
    pub test_only: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassifiedEdge {
    pub edge: Edge,
    pub class: BoundaryClass,
    pub reason: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub edges: Vec<ClassifiedEdge>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoundaryBudget {
    pub dependent: &'static str,
    pub target: &'static str,
    pub target_family: TargetFamily,
    allowed_count: Option<usize>,
    pub reason: &'static str,
}

impl BoundaryBudget {
    pub const fn budgeted(
        dependent: &'static str,
        target: &'static str,
        target_family: TargetFamily,
        allowed_count: usize,
        reason: &'static str,
    ) -> Self {
        Self {
            dependent,
            target,
            target_family,
            allowed_count: Some(allowed_count),
            reason,
        }
    }

    pub const fn unbudgeted(
        dependent: &'static str,
        target: &'static str,
        target_family: TargetFamily,
        reason: &'static str,
    ) -> Self {
        Self {
            dependent,
            target,
            target_family,
            allowed_count: None,
            reason,
        }
    }

    pub fn allowed_count(self) -> usize {
        self.allowed_count.unwrap_or(0)
    }

    pub fn is_unbudgeted(self) -> bool {
        self.allowed_count.is_none()
    }

    fn matches(self, edge: &ClassifiedEdge) -> bool {
        edge.edge.dependent == self.dependent
            && edge.edge.target == self.target
            && edge.edge.target_family == self.target_family
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BudgetStatus {
    WithinBudget,
    OverBudget,
    NewlyUnallowlisted,
}

impl BudgetStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::WithinBudget => "within-budget",
            Self::OverBudget => "over-budget",
            Self::NewlyUnallowlisted => "newly-unallowlisted",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BudgetFinding {
    pub status: BudgetStatus,
    pub dependent: String,
    pub target: String,
    pub target_family: TargetFamily,
    pub kind: EdgeKind,
    pub path: String,
    pub line: usize,
    pub reason: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundaryBudgetEntry {
    pub budget: BoundaryBudget,
    pub count: usize,
    pub status: BudgetStatus,
    pub findings: Vec<BudgetFinding>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BudgetReport {
    pub entries: Vec<BoundaryBudgetEntry>,
}

impl BudgetReport {
    pub fn is_success(&self) -> bool {
        self.entries
            .iter()
            .all(|entry| entry.status == BudgetStatus::WithinBudget)
    }

    pub fn regression_count(&self) -> usize {
        self.entries.iter().map(|entry| entry.findings.len()).sum()
    }
}

impl Report {
    pub fn is_success(&self) -> bool {
        self.unallowlisted().is_empty()
    }

    pub fn unallowlisted(&self) -> Vec<&ClassifiedEdge> {
        self.edges
            .iter()
            .filter(|edge| edge.class == BoundaryClass::Unallowlisted)
            .collect()
    }

    pub fn counts_by_class(&self) -> std::collections::BTreeMap<&'static str, usize> {
        let mut counts = std::collections::BTreeMap::new();
        for edge in &self.edges {
            *counts.entry(edge.class.as_str()).or_insert(0) += 1;
        }
        counts
    }

    pub fn unallowlisted_counts_by_dependent_and_target(
        &self,
    ) -> std::collections::BTreeMap<(String, String, &'static str), usize> {
        let mut counts = std::collections::BTreeMap::new();
        for edge in self.unallowlisted() {
            let key = (
                edge.edge.dependent.clone(),
                edge.edge.target.clone(),
                edge.edge.target_family.as_str(),
            );
            *counts.entry(key).or_insert(0) += 1;
        }
        counts
    }
}

#[derive(Debug)]
pub enum Error {
    ReadDir {
        path: String,
        source: std::io::Error,
    },
    ReadDirEntry {
        path: String,
        source: std::io::Error,
    },
    ReadFile {
        path: String,
        source: std::io::Error,
    },
    LineNumberOverflow {
        path: String,
    },
}

impl std::fmt::Display for Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ReadDir { path, source } => {
                write!(formatter, "could not read directory {path}: {source}")
            }
            Self::ReadDirEntry { path, source } => {
                write!(
                    formatter,
                    "could not read directory entry under {path}: {source}"
                )
            }
            Self::ReadFile { path, source } => {
                write!(formatter, "could not read {path}: {source}")
            }
            Self::LineNumberOverflow { path } => {
                write!(formatter, "line number overflow while scanning {path}")
            }
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::ReadDir { source, .. }
            | Self::ReadDirEntry { source, .. }
            | Self::ReadFile { source, .. } => Some(source),
            Self::LineNumberOverflow { .. } => None,
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

struct AuditCrate {
    name: &'static str,
    role: CrateRole,
}

struct TrackedTarget {
    cargo_name: &'static str,
    family: TargetFamily,
}

impl TrackedTarget {
    const fn new(cargo_name: &'static str, family: TargetFamily) -> Self {
        Self { cargo_name, family }
    }
}

/// Classify an already collected dependency/import edge.
pub fn classify_edge(edge: Edge) -> ClassifiedEdge {
    let (class, reason) = if is_test_only_edge(&edge) {
        (BoundaryClass::TestOnly, "test fixture or test module edge")
    } else {
        classify_production_edge(&edge)
    };

    ClassifiedEdge {
        edge,
        class,
        reason,
    }
}

fn classify_production_edge(edge: &Edge) -> (BoundaryClass, &'static str) {
    if is_pipeline_download_platform_edge(edge) {
        return (
            BoundaryClass::ShellOwned,
            "pipeline download compatibility shell delegates browser effects to the platform adapter",
        );
    }

    if edge.dependent_role != CrateRole::CompatibilityFacade
        && is_physically_owned_source_import(edge)
    {
        return (
            BoundaryClass::OwnerOwned,
            "source imports an implementation or model physically defined by this crate",
        );
    }

    match (edge.dependent_role, edge.target_family) {
        (CrateRole::CompatibilityFacade, _) => (
            BoundaryClass::CompatibilityOnly,
            "compatibility facade delegates or re-exports owner behavior",
        ),
        (_, TargetFamily::OwnerCrate) => (
            BoundaryClass::OwnerOwned,
            "direct owner crate import is the preferred narrow boundary",
        ),
        (_, TargetFamily::ViewmodelPort) => (
            BoundaryClass::OwnerOwned,
            "viewmodel port import keeps reusable UI decisions out of shells",
        ),
        (_, TargetFamily::RuntimeFacade) => (
            BoundaryClass::OwnerOwned,
            "runtime facade is the supported execution boundary",
        ),
        (CrateRole::Shell, TargetFamily::ShellFramework) => (
            BoundaryClass::ShellOwned,
            "shell crate owns rendering, CLI, browser, or process framework effects",
        ),
        (CrateRole::Shell, TargetFamily::PlatformProvider) => (
            BoundaryClass::ShellOwned,
            "shell crate owns platform-provider wiring",
        ),
        (CrateRole::Executor, TargetFamily::BackendInternal) => (
            BoundaryClass::OwnerOwned,
            "executor owns backend execution internals for selected paths",
        ),
        (CrateRole::Adapter, TargetFamily::BackendInternal) => (
            BoundaryClass::OwnerOwned,
            "named adapter owns concrete backend conversion",
        ),
        (_, TargetFamily::BroadFacade) => (
            BoundaryClass::Unallowlisted,
            "broad compatibility facade import requires an owner reason",
        ),
        (_, TargetFamily::BackendInternal) => (
            BoundaryClass::Unallowlisted,
            "backend/internal import requires an adapter or owner boundary",
        ),
        (_, TargetFamily::ShellFramework | TargetFamily::PlatformProvider) => (
            BoundaryClass::Unallowlisted,
            "non-shell crate imported shell/platform framework dependency",
        ),
    }
}

// Reviewed declaration paths, not crate or module prefixes. Add a symbol only
// after checking its defining source; new reexports fail closed by default.
const TYPES_OWNER_SYMBOLS: &[&str] = &[
    "cache_config::CacheConfig",
    "cache_config::get_storage_limits",
    "cache_config::StorageLimits",
    "cache_config::StorageUsage",
    "cache_config::WebCacheBackend",
    "cache_config::WebCacheConfig",
    "cache_config::WebCacheConfigError",
    "common_errors::CommonError",
    "common_errors::ServiceError",
    "errors::ParamValidationError",
    "errors::SchemaError",
    "mapping_schema::DataEndpoint",
    "mapping_schema::DataFormat",
    "mapping_schema::ErrorHandling",
    "mapping_schema::FieldMapping",
    "mapping_schema::FieldReference",
    "mapping_schema::MappingCheckType",
    "mapping_schema::MappingDocument",
    "mapping_schema::MappingDocumentBuilder",
    "mapping_schema::MappingJsonMap",
    "mapping_schema::MappingMetadata",
    "mapping_schema::SchemaBuilderError",
    "mapping_schema::ValidationConfig",
    "mapping_schema::ValidationRule",
    "mapping_schema::json_params_to_string",
    "parsed::ParseError",
    "parsed::SemVer",
    "parsed::TransformationType",
    "pipeline::ContentFingerprint",
    "pipeline::DiscoveryTableSchema",
    "pipeline::Node",
    "pipeline::NodeConnectionCandidate",
    "pipeline::NodeExecutionState",
    "pipeline::NodeLookupError",
    "pipeline::NodeRoleAuthority",
    "pipeline::NodeRoleFacts",
    "pipeline::NodeRoleMetadata",
    "pipeline::NodeRoleOutputPolicy",
    "pipeline::NodeRolePlan",
    "pipeline::NodeRoleSchema",
    "pipeline::NodeSourceOption",
    "pipeline::OutputMode",
    "pipeline::Pipeline",
    "pipeline::PipelineIdentity",
    "pipeline::ProducedTableDiscoveryRecord",
    "pipeline::SchemaTypeDiscoveryCatalog",
    "pipeline::TranscriptExampleDiscoveryRecord",
    "pipeline::Transformation",
    "pipeline::config::ExecutionConfig",
    "pipeline::config::ValidationConfig",
    "pipeline::config::ValidationFailureMode",
    "pipeline::TransformationDiscoveryRecord",
    "pipeline::Validation",
    "pipeline::ValidationErrorRecord",
    "pipeline::ValidationReport",
    "pipeline::ValidationRuleDiscoveryRecord",
    "pipeline::available_input_source_options_from_nodes",
    "pipeline::available_input_sources_from_nodes",
    "pipeline::decode_schema_type_discovery_catalog_preserves",
    "pipeline::display_name_to_source_id_from_nodes",
    "pipeline::input_source_candidates_from_nodes",
    "pipeline::resolve_input_source_name_from_nodes",
    "pipeline::resolve_input_source_option_from_nodes",
    "pipeline::source_selection_to_input_source_from_nodes",
    "pipeline::stable_source_value_from_input_source",
    "pipeline::node_role_facts",
    "pipeline::plan_role_connection",
    "pipeline::config::ExecutionConfig",
    "pipeline::config::Metadata",
    "pipeline::config::ValidationConfig",
    "pipeline::constants::DEFAULT_VERSION",
    "pipeline::constants::DEFAULT_NODE_SPACING",
    "pipeline::constants::DEFAULT_START_X",
    "pipeline::constants::DEFAULT_START_Y",
    "pipeline::constants::DEFAULT_BATCH_SIZE",
    "pipeline::constants::DEFAULT_MEMORY_LIMIT",
    "pipeline::constants::DEFAULT_TIMEOUT",
    "pipeline::constants::DEFAULT_MAX_ERRORS",
    "pipeline::constants::DEFAULT_MAX_WARNINGS",
    "pipeline::constants::SUPPORTED_INPUT_FORMATS",
    "pipeline::constants::SUPPORTED_OUTPUT_FORMATS",
    "pipeline::constants::DEFAULT_CSV_DELIMITER",
    "pipeline::constants::DEFAULT_LOG_LEVEL",
    "pipeline::constants::DEBUG_SAMPLE_ROW_INDICES",
    "pipeline::constants::SAMPLE_DATA_ROW_INDICES",
    "pipeline::dag::NodeGroup",
    "pipeline::dag::topological_order",
    "pipeline::dag::PipelineDag",
    "pipeline::dag::has_cycle",
    "pipeline::editor_graph::EditorGraph",
    "pipeline::editor_group::EditorNodeGroup",
    "pipeline::editor_group::GroupLayoutBounds",
    "pipeline::editor_group::EditorNodeGroupError",
    "pipeline::editor_group::EditorNodeGroupOperation",
    "pipeline::editor_group::EditorNodeGroupCommandPlan",
    "pipeline::editor_group::validate_editor_node_groups",
    "pipeline::editor_group::plan_editor_node_group_operation",
    "pipeline::editor_layout::apply_editor_layout_placements",
    "pipeline::editor_layout::auto_layout",
    "pipeline::editor_layout::editor_layout_graph_facts",
    "pipeline::editor_layout::try_auto_layout",
    "pipeline::execution_capabilities::ExecutionCapability",
    "pipeline::execution_capabilities::ExecutionCapabilityAuditError",
    "pipeline::execution_capabilities::ExecutionCapabilityStatus",
    "pipeline::execution_capabilities::ExecutionCapabilitySurface",
    "pipeline::execution_capabilities::canonical_execution_capabilities",
    "pipeline::execution_capabilities::execution_capability_inventory",
    "pipeline::execution_capabilities::validate_execution_capability_inventory",
    "pipeline::editor_viewport::EditorViewport",
    "pipeline::editor_viewport::MIN_ZOOM",
    "pipeline::editor_viewport::MAX_ZOOM",
    "pipeline::editor_viewport::ZOOM_STEP",
    "pipeline::execution_state::NodeExecutionState",
    "pipeline::fingerprint::ContentFingerprint",
    "pipeline::fingerprint::NodeFingerprint",
    "pipeline::fingerprint::PipelineIdentity",
    "pipeline::fingerprint::ValidationFingerprint",
    "pipeline::node::Node",
    "pipeline::node::MAX_NESTED_DIGEST_DTYPE_DEPTH",
    "pipeline::node::MAX_NESTED_DIGEST_VALUE_DEPTH",
    "pipeline::node::MAX_NESTED_DIGEST_TOTAL_VALUES",
    "pipeline::node::MAX_NESTED_DIGEST_COLLECTION_LENGTH",
    "pipeline::node::MAX_NESTED_DIGEST_DTYPE_NODES",
    "pipeline::node::DataFrameDigestError",
    "pipeline::node::DataFrameDigestLimits",
    "pipeline::node::dataframe_content_digest",
    "pipeline::node::dataframe_content_digest_with_limits",
    "pipeline::node::try_hash_dataframe",
    "pipeline::node::hash_dataframe",
    "pipeline::node::stable_dataframe_dtype_label",
    "pipeline::node_comparison::ComparisonLevel",
    "pipeline::node_comparison::NodeComparisonResult",
    "pipeline::node_comparison::compare_nodes",
    "pipeline::node_comparison::NodeDataHistory",
    "pipeline::node_comparison::DataSnapshot",
    "pipeline::node_comparison::DataFrameDigestError",
    "pipeline::node_comparison::DataFrameDigestLimits",
    "pipeline::node_comparison::dataframe_content_digest",
    "pipeline::node_comparison::dataframe_content_digest_with_limits",
    "pipeline::node_comparison::hash_dataframe",
    "pipeline::node_comparison::stable_dataframe_dtype_label",
    "pipeline::node_comparison::try_hash_dataframe",
    "pipeline::node_lookup::NodeConnectionCandidate",
    "pipeline::node_lookup::NodeConnectionRejectionReason",
    "pipeline::node_lookup::NodeLookupError",
    "pipeline::node_lookup::NodeSourceOption",
    "pipeline::node_lookup::available_input_source_options_from_nodes",
    "pipeline::node_lookup::available_input_sources_from_nodes",
    "pipeline::node_lookup::can_use_as_input_source_from_nodes",
    "pipeline::node_lookup::connection_candidate_from_input_source",
    "pipeline::node_lookup::display_name_to_source_id_from_nodes",
    "pipeline::node_lookup::execution_order_indices_from_nodes",
    "pipeline::node_lookup::input_source_candidates_from_nodes",
    "pipeline::node_lookup::resolve_input_source_name_from_nodes",
    "pipeline::node_lookup::resolve_input_source_option_from_nodes",
    "pipeline::node_lookup::source_selection_to_input_source_from_nodes",
    "pipeline::node_lookup::stable_source_value_from_input_source",
    "pipeline::node_lookup::stable_source_value_to_input_source_from_nodes",
    "pipeline::node_role::NodeRoleAuthority",
    "pipeline::node_role::NodeRoleDiagnostic",
    "pipeline::node_role::NodeRoleError",
    "pipeline::node_role::NodeRoleFacts",
    "pipeline::node_role::NodeRoleMetadata",
    "pipeline::node_role::NodeRoleOutputPolicy",
    "pipeline::node_role::NodeRolePlan",
    "pipeline::node_role::NodeRoleSchema",
    "pipeline::node_role::node_role_diagnostic",
    "pipeline::node_role::node_role_diagnostics",
    "pipeline::node_role::node_role_facts",
    "pipeline::node_role::plan_role_connection",
    "pipeline::position::PositionCalculator",
    "pipeline::pipeline::Pipeline",
    "pipeline::pipeline_index::PipelineIndex",
    "pipeline::pipeline_state::PipelineState",
    "pipeline::pipeline_validation::PipelineValidator",
    "pipeline::refactor_session::CompatibilityNote",
    "pipeline::refactor_session::REFACTOR_SESSION_SCHEMA_VERSION",
    "pipeline::refactor_session::RefactorDiagnostic",
    "pipeline::refactor_session::RefactorDiagnosticSeverity",
    "pipeline::refactor_session::RefactorExecutionDisposition",
    "pipeline::refactor_session::RefactorOperation",
    "pipeline::refactor_session::RefactorReference",
    "pipeline::refactor_session::RefactorReferenceKind",
    "pipeline::refactor_session::RefactorReferenceMigration",
    "pipeline::refactor_session::RefactorScope",
    "pipeline::refactor_session::RefactorSessionKind",
    "pipeline::refactor_session::RefactorSessionRecord",
    "pipeline::refactor_session::RefactorSessionRecordError",
    "pipeline::refactor_session::UnresolvedRefactorReason",
    "pipeline::refactor_session::UnresolvedRefactorReference",
    "pipeline::remote_dependency_sync::HashAddressedDependencyFingerprint",
    "pipeline::remote_dependency_sync::HashAddressedRemoteDependency",
    "pipeline::remote_dependency_sync::REMOTE_DEPENDENCY_SYNC_SCHEMA_VERSION",
    "pipeline::remote_dependency_sync::RemoteDependencyAvailability",
    "pipeline::remote_dependency_sync::RemoteDependencyKind",
    "pipeline::remote_dependency_sync::RemoteDependencySyncError",
    "pipeline::remote_dependency_sync::RemoteDependencySyncPreconditions",
    "pipeline::schema_type_discovery::DiscoveryColumn",
    "pipeline::schema_type_discovery::DiscoverySchemaCompatibility",
    "pipeline::schema_type_discovery::DiscoveryTableSchema",
    "pipeline::schema_type_discovery::ProducedTableDiscoveryRecord",
    "pipeline::schema_type_discovery::SCHEMA_TYPE_DISCOVERY_PRESERVES_KIND",
    "pipeline::schema_type_discovery::SCHEMA_TYPE_DISCOVERY_PRESERVES_SCHEMA",
    "pipeline::schema_type_discovery::SCHEMA_TYPE_DISCOVERY_PRESERVES_VERSION",
    "pipeline::schema_type_discovery::SCHEMA_TYPE_DISCOVERY_SCHEMA_VERSION",
    "pipeline::schema_type_discovery::SchemaTypeDiscoveryCatalog",
    "pipeline::schema_type_discovery::SchemaTypeDiscoveryError",
    "pipeline::schema_type_discovery::SchemaTypeDiscoveryPreservesError",
    "pipeline::schema_type_discovery::TranscriptExampleDiscoveryRecord",
    "pipeline::schema_type_discovery::TransformationDiscoveryRecord",
    "pipeline::schema_type_discovery::ValidationRuleDiscoveryRecord",
    "pipeline::schema_type_discovery::decode_schema_type_discovery_catalog_preserves",
    "pipeline::schema_type_discovery::encode_schema_type_discovery_catalog_preserves",
    "pipeline::schema_type_discovery::validate_schema_type_discovery_preserves_schema",
    "pipeline::transformation_parallel_plan::ParallelSafety",
    "pipeline::transformation_parallel_plan::ParallelTransformDowngradeReason",
    "pipeline::transformation_parallel_plan::ParallelTransformGroup",
    "pipeline::transformation_parallel_plan::ParallelTransformGroupKind",
    "pipeline::transformation_parallel_plan::ParallelTransformOptions",
    "pipeline::transformation_parallel_plan::TransformParallelFacts",
    "pipeline::transformation_parallel_plan::plan_parallel_transform_groups",
    "pipeline::transformation::OutputMode",
    "pipeline::transformation::Transformation",
    "pipeline::transformation::additional_table_mappings",
    "pipeline::transformation::additional_table_node_ids",
    "pipeline::validation_error::PipelineValidationError",
    "pipeline::validation_error::RowLevelErrorParams",
    "pipeline::validation_error::AggregateLevelErrorParams",
    "pipeline::validation_error::ValidationErrorRecord",
    "pipeline::validation_item::Validation",
    "pipeline::validation_item::TagColorMap",
    "pipeline::validation_report::format_failed_row_warning",
    "pipeline::validation_report::parse_failed_row_warning",
    "pipeline::validation_item::filter_validations_by_tag",
    "pipeline::validation_item::filter_validations_by_tags",
    "pipeline::validation_item::get_validation_summary_by_tag",
    "pipeline::validation_item::apply_tag_colors",
    "pipeline::validation_item::colors::CRITICAL",
    "pipeline::validation_item::colors::WARNING",
    "pipeline::validation_item::colors::INFO",
    "pipeline::validation_item::colors::SUCCESS",
    "pipeline::validation_item::colors::DATA_QUALITY",
    "pipeline::validation_item::colors::BUSINESS_RULE",
    "pipeline::validation_item::colors::PII",
    "pipeline::validation_item::colors::SECURITY",
    "pipeline::validation_item::tags::CRITICAL",
    "pipeline::validation_item::tags::DATA_QUALITY",
    "pipeline::validation_item::tags::BUSINESS_RULE",
    "pipeline::validation_item::tags::PII",
    "pipeline::validation_item::tags::SECURITY",
    "pipeline::validation_item::tags::REQUIRED",
    "pipeline::validation_item::tags::FORMAT",
    "pipeline::validation_item::tags::RANGE",
    "pipeline::validation_item::tags::COMPLETENESS",
    "pipeline::validation_item::tags::get_tag_color",
    "pipeline::validation_report::ValidationReport",
    "pipeline::validation_report::LogLevel",
    "pipeline::validation_report::LogEntry",
    "pipeline::validation_report::ValidationReportBoundaryOwner",
    "pipeline::validation_report::ValidationReportBoundaryError",
    "pipeline::validation_report::ValidationReportIssueCounts",
    "pipeline::validation_report::ValidationReportSummaryFacts",
    "registry::ArcTransformation",
    "registry::BoxedTransformation",
    "registry::TransformationDefinition",
    "registry::TransformationRegistry",
    "service_errors::CommonServiceError",
    "validation::ValidationMode",
];

const TRANSFORMATIONS_OWNER_SYMBOLS: &[&str] = &[
    "execution::try_get_available_transformation_names",
    "factory::TransformationFactory",
    "factory::TransformationFactoryError",
    "init::try_init_builtin_transformations",
    "registry::GlobalTransformationRegistryProvider",
    "registry::TransformationRegistryProvider",
    "registry::get_transformation",
    "registry::list_transformations",
    "registry::list_transformations_by_category",
    "registry::register_transformation",
    "wasm_registry::TransformationService",
];

// seaglass-types still physically defines its Polars-rich pipeline models and
// parsed/validation DTOs. Kernel specs and owner-crate reexports have different
// provenance; a dependency on this package alone never proves ownership.
fn is_physically_owned_source_import(edge: &Edge) -> bool {
    if edge.kind != EdgeKind::SourceImport {
        return false;
    }
    let (crate_path, reviewed_symbols): (&str, &[&str]) = match edge.target.as_str() {
        "seaglass-types" => ("seaglass_types::", TYPES_OWNER_SYMBOLS),
        "seaglass-transformations" => (
            "seaglass_transformations::",
            TRANSFORMATIONS_OWNER_SYMBOLS,
        ),
        _ => return false,
    };
    let mut paths = edge.text.split(crate_path).skip(1);
    let Some(first) = paths.next() else {
        return false;
    };
    is_reviewed_owner_path(first, reviewed_symbols)
        && paths.all(|path| is_reviewed_owner_path(path, reviewed_symbols))
}

fn is_reviewed_owner_path(path: &str, reviewed_symbols: &[&str]) -> bool {
    if path.contains("::*") {
        return false;
    }
    if let Some((prefix, grouped)) = path.split_once("::{") {
        let Some((members, suffix)) = grouped.split_once('}') else {
            return false;
        };
        if !suffix.trim_start().starts_with(';') {
            return false;
        }
        let mut members = members.split(',').map(str::trim).filter(|member| !member.is_empty());
        let Some(first) = members.next() else {
            return false;
        };
        return is_reviewed_group_member(prefix, first, reviewed_symbols)
            && members.all(|member| is_reviewed_group_member(prefix, member, reviewed_symbols));
    }
    let path = path
        .split(|character: char| {
            !character.is_ascii_alphanumeric() && character != '_' && character != ':'
        })
        .next()
        .unwrap_or_default();
    reviewed_symbols.iter().any(|symbol| {
        path == *symbol
            || path
                .strip_prefix(symbol)
                .is_some_and(|suffix| suffix.starts_with("::"))
    })
}

fn is_reviewed_group_member(prefix: &str, member: &str, reviewed_symbols: &[&str]) -> bool {
    if member.is_empty()
        || !member
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_')
    {
        return false;
    }
    reviewed_symbols.iter().any(|symbol| {
        symbol
            .strip_prefix(prefix)
            .and_then(|suffix| suffix.strip_prefix("::"))
            == Some(member)
    })
}

fn is_pipeline_download_platform_edge(edge: &Edge) -> bool {
    if edge.dependent != "seaglass-pipeline" || edge.target != "seaglass-platform" {
        return false;
    }

    edge.path == "seaglass-pipeline/Cargo.toml"
        || edge.path.ends_with("/services/pipeline/io/service.rs")
}

fn is_test_only_edge(edge: &Edge) -> bool {
    edge.test_only || edge.path.contains("/tests/") || edge.path.ends_with("/tests.rs")
}

/// Read the repository and classify audited dependency/import edges.
pub fn check(repo_root: &std::path::Path) -> Result<Report> {
    let mut edges = Vec::with_capacity(EDGE_CAPACITY);
    for audited in AUDITED_CRATES {
        edges.extend(cargo_edges(repo_root, audited)?);
        edges.extend(source_edges(repo_root, audited)?);
    }
    let mut report = Report {
        edges: edges.into_iter().map(classify_edge).collect(),
    };
    for index in 0..report.edges.len() {
        let entry = &report.edges[index];
        if entry.edge.target_family == TargetFamily::BroadFacade
            && entry.class != BoundaryClass::TestOnly
            && is_verified_owner_manifest(&report, &entry.edge)
        {
            report.edges[index].class = BoundaryClass::OwnerOwned;
            report.edges[index].reason =
                "every production import from this dependency has a physically owned source";
        }
    }
    Ok(report)
}

// r[impl testing.architecture-dependency-enforcement-completion.scenario.baseline]
pub fn render_report(report: &Report) -> String {
    let mut output = String::new();
    output.push_str("architecture dependency guard\n");
    output.push_str(&format!("edges: {}\n", report.edges.len()));
    for (class, count) in report.counts_by_class() {
        output.push_str(&format!("{class}: {count}\n"));
    }
    output.push_str(&render_budget_report(&selected_budget_report(report)));
    let unallowlisted = report.unallowlisted();
    if unallowlisted.is_empty() {
        output.push_str("unallowlisted: none\n");
        return output;
    }
    output.push_str("unallowlisted by dependent and target:\n");
    for ((dependent, target, family), count) in
        report.unallowlisted_counts_by_dependent_and_target()
    {
        output.push_str(&format!("{dependent} -> {target} [{family}]: {count}\n"));
    }
    output.push_str("unallowlisted findings:\n");
    for edge in unallowlisted.iter().take(MAX_RENDERED_FINDINGS) {
        output.push_str(&format!(
            "{}:{}: {} -> {} ({})\n",
            edge.edge.path, edge.edge.line, edge.edge.dependent, edge.edge.target, edge.reason
        ));
    }
    if unallowlisted.len() > MAX_RENDERED_FINDINGS {
        let remaining = unallowlisted.len().saturating_sub(MAX_RENDERED_FINDINGS);
        output.push_str(&format!("... {remaining} more unallowlisted finding(s)\n"));
    }
    output
}

pub fn selected_boundary_budgets() -> &'static [BoundaryBudget] {
    SELECTED_BOUNDARY_BUDGETS
}

// r[impl testing.architecture-dependency-enforcement-completion.scenario.selected-budgets]
pub fn selected_budget_report(report: &Report) -> BudgetReport {
    compare_report_to_budgets(report, selected_boundary_budgets())
}

// r[impl testing.architecture-dependency-enforcement-completion.scenario.no-policy-bypass]
pub fn selected_policy_issues(report: &Report, budgets: &[BoundaryBudget]) -> Vec<String> {
    let mut issues = Vec::new();

    for reviewed in REVIEWED_COMPLETION_BUDGETS {
        let matching_budgets: Vec<&BoundaryBudget> = budgets
            .iter()
            .filter(|budget| {
                budget.dependent == reviewed.dependent
                    && budget.target == reviewed.target
                    && budget.target_family == reviewed.target_family
            })
            .collect();
        if matching_budgets.len() != 1 {
            issues.push(format!(
                "selected policy must define exactly one {} -> {} [{}] budget",
                reviewed.dependent,
                reviewed.target,
                reviewed.target_family.as_str()
            ));
            continue;
        }
        let proposed_limit = matching_budgets[0].allowed_count;
        let keeps_or_lowers_limit =
            proposed_limit.is_some_and(|limit| limit <= reviewed.allowed_count());
        if !keeps_or_lowers_limit {
            issues.push(format!(
                "selected policy cannot raise or remove the reviewed {} -> {} [{}] limit of {}",
                reviewed.dependent,
                reviewed.target,
                reviewed.target_family.as_str(),
                reviewed.allowed_count()
            ));
        }
    }

    for edge in &report.edges {
        let is_reviewed_boundary = REVIEWED_COMPLETION_BUDGETS
            .iter()
            .any(|reviewed| reviewed.matches(edge));
        let is_counted_class = edge.class != BoundaryClass::TestOnly;
        // The reviewed ratchet covers facade and backend shortcuts, not the
        // concrete Node/Pipeline model still physically owned by seaglass-types.
        if is_reviewed_boundary
            && is_counted_class
            && !is_physically_owned_source_import(&edge.edge)
            && !is_verified_owner_manifest(report, &edge.edge)
            && edge.class != BoundaryClass::Unallowlisted
        {
            issues.push(format!(
                "{}:{}: selected {} -> {} [{}] edge must remain unallowlisted until it moves to its owner",
                edge.edge.path,
                edge.edge.line,
                edge.edge.dependent,
                edge.edge.target,
                edge.edge.target_family.as_str()
            ));
        }
    }

    issues
}

fn is_verified_owner_manifest(report: &Report, manifest: &Edge) -> bool {
    if manifest.dependent_role == CrateRole::CompatibilityFacade
        || manifest.kind != EdgeKind::DirectDependency
        || !matches!(manifest.target.as_str(), "seaglass-types" | "seaglass-transformations")
    {
        return false;
    }
    let mut sources = report.edges.iter().filter(|entry| {
        entry.edge.dependent == manifest.dependent
            && entry.edge.target == manifest.target
            && entry.edge.kind == EdgeKind::SourceImport
            && entry.class != BoundaryClass::TestOnly
    });
    let Some(first) = sources.next() else { return false };
    is_physically_owned_source_import(&first.edge)
        && sources.all(|entry| is_physically_owned_source_import(&entry.edge))
}

// r[impl testing.architecture-dependency-enforcement-completion.scenario.regression]
pub fn compare_report_to_budgets(report: &Report, budgets: &[BoundaryBudget]) -> BudgetReport {
    let entries = budgets
        .iter()
        .map(|budget| budget_entry(report, *budget))
        .collect();
    BudgetReport { entries }
}

fn budget_entry(report: &Report, budget: BoundaryBudget) -> BoundaryBudgetEntry {
    let matching_edges: Vec<&ClassifiedEdge> = report
        .unallowlisted()
        .into_iter()
        .filter(|edge| budget.matches(edge))
        .collect();
    let count = matching_edges.len();
    let status = budget_status(budget, count);
    let findings = if status == BudgetStatus::WithinBudget {
        Vec::new()
    } else {
        matching_edges
            .into_iter()
            .map(|edge| budget_finding(status, edge))
            .collect()
    };
    BoundaryBudgetEntry {
        budget,
        count,
        status,
        findings,
    }
}

fn budget_status(budget: BoundaryBudget, count: usize) -> BudgetStatus {
    if count <= budget.allowed_count() {
        BudgetStatus::WithinBudget
    } else if budget.is_unbudgeted() {
        BudgetStatus::NewlyUnallowlisted
    } else {
        BudgetStatus::OverBudget
    }
}

fn budget_finding(status: BudgetStatus, edge: &ClassifiedEdge) -> BudgetFinding {
    BudgetFinding {
        status,
        dependent: edge.edge.dependent.clone(),
        target: edge.edge.target.clone(),
        target_family: edge.edge.target_family,
        kind: edge.edge.kind,
        path: edge.edge.path.clone(),
        line: edge.edge.line,
        reason: edge.reason,
    }
}

fn render_budget_report(report: &BudgetReport) -> String {
    let mut output = String::new();
    output.push_str("selected architecture budgets:\n");
    for entry in &report.entries {
        output.push_str(&render_budget_entry(entry));
    }
    if report.is_success() {
        return output;
    }
    output.push_str("selected architecture budget regressions:\n");
    for entry in &report.entries {
        for finding in &entry.findings {
            output.push_str(&render_budget_finding(entry, finding));
        }
    }
    output
}

fn render_budget_entry(entry: &BoundaryBudgetEntry) -> String {
    let allowed = if entry.budget.is_unbudgeted() {
        "unbudgeted".to_string()
    } else {
        entry.budget.allowed_count().to_string()
    };
    format!(
        "{} -> {} [{}]: {}/{} {} ({})\n",
        entry.budget.dependent,
        entry.budget.target,
        entry.budget.target_family.as_str(),
        entry.count,
        allowed,
        entry.status.as_str(),
        entry.budget.reason
    )
}

fn render_budget_finding(entry: &BoundaryBudgetEntry, finding: &BudgetFinding) -> String {
    format!(
        "{}:{}: {} -> {} [{}/{}] {} ({}; budget: {})\n",
        finding.path,
        finding.line,
        finding.dependent,
        finding.target,
        finding.target_family.as_str(),
        finding.kind.as_str(),
        finding.status.as_str(),
        finding.reason,
        entry.budget.reason
    )
}

fn cargo_edges(repo_root: &std::path::Path, audited: &AuditCrate) -> Result<Vec<Edge>> {
    let path = repo_root.join(audited.name).join(CARGO_TOML);
    if !path.is_file() {
        return Ok(Vec::new());
    }
    let content = read_to_string(&path)?;
    let relative = normalize_relative_path(repo_root, &path);
    let mut edges = Vec::with_capacity(EDGE_CAPACITY);
    let mut dev_dependency_section = false;
    for (line_index, line) in content.lines().enumerate() {
        let code = toml_line_without_comment(line).trim();
        if code.starts_with('[') && code.ends_with(']') {
            dev_dependency_section = is_dev_dependency_table(code);
        }
        let Some(target) = cargo_target_for_line(line) else {
            continue;
        };
        edges.push(Edge {
            dependent: audited.name.to_string(),
            dependent_role: audited.role,
            target: target.cargo_name.to_string(),
            target_family: target.family,
            kind: EdgeKind::DirectDependency,
            path: relative.clone(),
            line: source_line_number(&relative, line_index)?,
            text: line.trim().to_string(),
            test_only: dev_dependency_section,
        });
    }
    Ok(edges)
}

fn is_dev_dependency_table(table: &str) -> bool {
    let name = table.trim_start_matches('[').trim_end_matches(']');
    name == "dev-dependencies"
        || name.starts_with("dev-dependencies.")
        || name.ends_with(".dev-dependencies")
        || name.contains(".dev-dependencies.")
}

fn source_edges(repo_root: &std::path::Path, audited: &AuditCrate) -> Result<Vec<Edge>> {
    let root = repo_root.join(audited.name).join("src");
    if !root.is_dir() {
        return Ok(Vec::new());
    }
    let mut edges = Vec::with_capacity(EDGE_CAPACITY);
    for file in rust_files(&root)? {
        edges.extend(source_file_edges(repo_root, audited, &file)?);
    }
    Ok(edges)
}

fn rust_files(root: &std::path::Path) -> Result<Vec<std::path::PathBuf>> {
    let mut walker = RustWalker::new(root);
    walker.finish()
}

struct RustWalker {
    pending: Vec<std::path::PathBuf>,
    files: Vec<std::path::PathBuf>,
}

impl RustWalker {
    fn new(root: &std::path::Path) -> Self {
        let mut pending = Vec::with_capacity(FILE_WALK_CAPACITY);
        pending.push(root.to_path_buf());
        Self {
            pending,
            files: Vec::with_capacity(FILE_WALK_CAPACITY),
        }
    }

    fn finish(&mut self) -> Result<Vec<std::path::PathBuf>> {
        while let Some(path) = self.pending.pop() {
            self.collect_dir(&path)?;
        }
        self.files.sort();
        Ok(std::mem::take(&mut self.files))
    }

    fn collect_dir(&mut self, path: &std::path::Path) -> Result<()> {
        let entries = std::fs::read_dir(path).map_err(|source| Error::ReadDir {
            path: path.display().to_string(),
            source,
        })?;
        for entry in entries {
            let entry = entry.map_err(|source| Error::ReadDirEntry {
                path: path.display().to_string(),
                source,
            })?;
            self.collect_entry(entry, path)?;
        }
        Ok(())
    }

    fn collect_entry(&mut self, entry: std::fs::DirEntry, parent: &std::path::Path) -> Result<()> {
        let path = entry.path();
        let file_type = entry.file_type().map_err(|source| Error::ReadDirEntry {
            path: parent.display().to_string(),
            source,
        })?;
        if file_type.is_dir() {
            self.pending.push(path);
        } else if file_type.is_file() && path.extension().is_some_and(|ext| ext == RUST_EXTENSION) {
            self.files.push(path);
        }
        Ok(())
    }
}

fn source_file_edges(
    repo_root: &std::path::Path,
    audited: &AuditCrate,
    path: &std::path::Path,
) -> Result<Vec<Edge>> {
    let content = read_to_string(path)?;
    let relative = normalize_relative_path(repo_root, path);
    let mut edges = Vec::with_capacity(EDGE_CAPACITY);
    let mut test_context = TestContext::default();
    // A wrapped `use a::b::{c, d};` is one import; keeping only its first physical line
    // would make the grouped allowlist unreachable and report it unallowlisted.
    let mut pending_import: Option<(usize, String)> = None;
    for (line_index, line) in content.lines().enumerate() {
        test_context.observe(line);
        if let Some((start_index, mut text)) = pending_import.take() {
            text.push(' ');
            text.push_str(line.trim());
            if !text.contains(';') {
                pending_import = Some((start_index, text));
                continue;
            }
            if let Some(target) = rust_target_for_line(&text) {
                edges.push(Edge {
                    dependent: audited.name.to_string(),
                    dependent_role: audited.role,
                    target: target.cargo_name.to_string(),
                    target_family: target.family,
                    kind: EdgeKind::SourceImport,
                    path: relative.clone(),
                    line: source_line_number(&relative, start_index)?,
                    text,
                    test_only: test_context.in_test_module,
                });
            }
            continue;
        }
        if is_comment(line) {
            continue;
        }
        let trimmed = line.trim();
        if (trimmed.starts_with("use ") || trimmed.starts_with("pub use "))
            && !trimmed.contains(';')
        {
            pending_import = Some((line_index, trimmed.to_string()));
            continue;
        }
        let Some(target) = rust_target_for_line(line) else {
            continue;
        };
        edges.push(Edge {
            dependent: audited.name.to_string(),
            dependent_role: audited.role,
            target: target.cargo_name.to_string(),
            target_family: target.family,
            kind: EdgeKind::SourceImport,
            path: relative.clone(),
            line: source_line_number(&relative, line_index)?,
            text: line.trim().to_string(),
            test_only: test_context.in_test_module,
        });
    }
    Ok(edges)
}

#[derive(Debug, Default)]
struct TestContext {
    cfg_test_pending: bool,
    in_test_module: bool,
}

impl TestContext {
    fn observe(&mut self, line: &str) {
        if line.contains("#[cfg(test)]") {
            self.cfg_test_pending = true;
        }
        if self.cfg_test_pending && line.contains("mod tests") {
            self.in_test_module = true;
            self.cfg_test_pending = false;
        }
    }
}

fn cargo_target_for_line(line: &str) -> Option<&'static TrackedTarget> {
    let code = toml_line_without_comment(line).trim();
    if code.is_empty() {
        return None;
    }
    cargo_table_target(code).or_else(|| cargo_assignment_target(code))
}

fn toml_line_without_comment(line: &str) -> &str {
    let mut in_string = false;
    let mut escaped = false;
    for (index, character) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match character {
            '\\' if in_string => escaped = true,
            '"' => in_string = !in_string,
            '#' if !in_string => return &line[..index],
            _ => {}
        }
    }
    line
}

fn cargo_table_target(line: &str) -> Option<&'static TrackedTarget> {
    let table = line.strip_prefix('[')?.strip_suffix(']')?;
    for prefix in CARGO_DEPENDENCY_TABLE_PREFIXES {
        let Some(target_name) = table.strip_prefix(prefix) else {
            continue;
        };
        return cargo_target_by_name(normalize_toml_key(target_name));
    }
    None
}

fn cargo_assignment_target(line: &str) -> Option<&'static TrackedTarget> {
    let (key, value) = line.split_once('=')?;
    let key = normalize_toml_key(key);
    if key == CARGO_PACKAGE_KEY {
        return cargo_string_target(value);
    }
    cargo_target_by_name(key).or_else(|| cargo_inline_package_target(value))
}

fn normalize_toml_key(key: &str) -> &str {
    let trimmed = key.trim();
    trimmed
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
        .unwrap_or(trimmed)
}

fn cargo_inline_package_target(value: &str) -> Option<&'static TrackedTarget> {
    for segment in value.split(',') {
        let candidate = segment
            .trim()
            .trim_start_matches('{')
            .trim_end_matches('}')
            .trim();
        let Some((key, raw_value)) = candidate.split_once('=') else {
            continue;
        };
        if normalize_toml_key(key) != CARGO_PACKAGE_KEY {
            continue;
        }
        return cargo_string_target(raw_value);
    }
    None
}

fn cargo_string_target(value: &str) -> Option<&'static TrackedTarget> {
    cargo_target_by_name(toml_string_literal(value)?)
}

fn toml_string_literal(value: &str) -> Option<&str> {
    let trimmed = value
        .trim()
        .trim_end_matches('}')
        .trim_end_matches(',')
        .trim();
    let string_body = trimmed.strip_prefix('"')?;
    let (literal, _) = string_body.split_once('"')?;
    Some(literal)
}

fn cargo_target_by_name(name: &str) -> Option<&'static TrackedTarget> {
    TRACKED_TARGETS
        .iter()
        .find(|target| target.cargo_name == name)
}

fn rust_target_for_line(line: &str) -> Option<&'static TrackedTarget> {
    TRACKED_TARGETS
        .iter()
        .filter(|target| rust_line_mentions_target(line, target))
        .max_by_key(|target| target.cargo_name.len())
}

fn rust_line_mentions_target(line: &str, target: &TrackedTarget) -> bool {
    let rust_name = target.cargo_name.replace('-', "_");
    rust_token_occurs(line, &rust_name)
}

fn rust_token_occurs(line: &str, token: &str) -> bool {
    debug_assert!(!token.is_empty());
    let mut search_offset_bytes = 0;
    while let Some(relative_start_bytes) = line[search_offset_bytes..].find(token) {
        let Some(start_bytes) = search_offset_bytes.checked_add(relative_start_bytes) else {
            return false;
        };
        let Some(end_bytes) = start_bytes.checked_add(token.len()) else {
            return false;
        };
        if rust_token_has_boundaries(line, start_bytes, end_bytes) {
            return true;
        }
        search_offset_bytes = end_bytes;
    }
    false
}

fn rust_token_has_boundaries(line: &str, start: usize, end: usize) -> bool {
    let previous = line[..start].chars().next_back();
    let next = line[end..].chars().next();
    is_rust_token_boundary(previous) && is_rust_token_boundary(next)
}

fn is_rust_token_boundary(character: Option<char>) -> bool {
    match character {
        Some(character) => !is_rust_identifier_character(character),
        None => true,
    }
}

fn is_rust_identifier_character(character: char) -> bool {
    character == '_' || character.is_ascii_alphanumeric()
}

fn is_comment(line: &str) -> bool {
    line.trim_start().starts_with("//")
}

fn source_line_number(path: &str, line_index: usize) -> Result<usize> {
    line_index
        .checked_add(FIRST_LINE_NUMBER)
        .ok_or_else(|| Error::LineNumberOverflow {
            path: path.to_string(),
        })
}

fn normalize_relative_path(repo_root: &std::path::Path, path: &std::path::Path) -> String {
    let relative = path.strip_prefix(repo_root).unwrap_or(path);
    relative.to_string_lossy().replace('\\', "/")
}

fn read_to_string(path: &std::path::Path) -> Result<String> {
    std::fs::read_to_string(path).map_err(|source| Error::ReadFile {
        path: path.display().to_string(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const WEB: &str = "seaglass-web";
    const UI: &str = "seaglass-ui";
    const VIEWMODEL: &str = "seaglass-viewmodel";
    const CLI: &str = "seaglass-cli";
    const DATAFRAME_DISPLAY_ADAPTER: &str = "seaglass-dataframe-display-adapter";
    const VALIDATION_FACADE: &str = "seaglass-validation";
    const SRC_DIR: &str = "src";
    const LIB_RS: &str = "lib.rs";
    const LOWERED_WEB_TYPES_LIMIT: usize = WEB_TYPES_BROAD_FACADE_BASELINE - 1;
    const RAISED_WEB_TYPES_LIMIT: usize = WEB_TYPES_BROAD_FACADE_BASELINE + 1;
    const CARGO_BODY: &str = "[package]\nname = \"fixture\"\n\n[dependencies]\n";
    const FIRST_FIXTURE_REGRESSION_LINE: usize = 7;
    const SECOND_FIXTURE_REGRESSION_LINE: usize = 8;
    const THIRD_FIXTURE_REGRESSION_LINE: usize = 9;
    const SINGLE_ALLOWED_FINDING: usize = 1;

    #[test]
    fn accepts_shell_framework_dependency() {
        let temp = tempfile::tempdir().expect("tempdir");
        seed_crate(temp.path(), WEB, "dioxus = \"0.7\"\n", "pub fn view() {}\n");

        let report = check(temp.path()).expect("guard report");

        assert!(report.edges.iter().any(|edge| {
            edge.edge.dependent == WEB
                && edge.edge.target == "dioxus"
                && edge.class == BoundaryClass::ShellOwned
        }));
        assert!(report.is_success());
    }

    #[test]
    fn accepts_named_adapter_backend_dependency() {
        let temp = tempfile::tempdir().expect("tempdir");
        seed_crate(
            temp.path(),
            DATAFRAME_DISPLAY_ADAPTER,
            "polars = \"0.53\"\nseaglass-display-model = { path = \"../seaglass-display-model\" }\n",
            "use polars::prelude::DataFrame;\npub fn adapt(_: &DataFrame) {}\n",
        );

        let report = check(temp.path()).expect("guard report");

        assert!(has_classified_edge(
            &report,
            DATAFRAME_DISPLAY_ADAPTER,
            "polars",
            BoundaryClass::OwnerOwned
        ));
        assert!(report.is_success());
    }

    #[test]
    fn accepts_owner_metadata_import() {
        let temp = tempfile::tempdir().expect("tempdir");
        seed_crate(
            temp.path(),
            UI,
            "seaglass-registry-model = { path = \"../seaglass-registry-model\" }\n",
            "use seaglass_registry_model::ParameterDef;\n",
        );

        let report = check(temp.path()).expect("guard report");

        assert!(report.edges.iter().any(|edge| {
            edge.edge.dependent == UI
                && edge.edge.target == "seaglass-registry-model"
                && edge.class == BoundaryClass::OwnerOwned
        }));
        assert!(report.is_success());
    }

    #[test]
    fn rejects_web_backend_import() {
        let temp = tempfile::tempdir().expect("tempdir");
        seed_crate(
            temp.path(),
            WEB,
            "seaglass-pipeline = { path = \"../seaglass-pipeline\" }\n",
            "use seaglass_pipeline::executor::ExecutionOptions;\n",
        );

        let report = check(temp.path()).expect("guard report");

        assert!(!report.is_success());
        assert!(report
            .unallowlisted()
            .iter()
            .any(|edge| { edge.edge.dependent == WEB && edge.edge.target == "seaglass-pipeline" }));
    }

    #[test]
    fn allows_only_the_pipeline_download_platform_boundary() {
        let manifest_edge = classified_fixture_edge(
            "seaglass-pipeline",
            CrateRole::Executor,
            "seaglass-platform",
            TargetFamily::PlatformProvider,
            EdgeKind::DirectDependency,
            "seaglass-pipeline/Cargo.toml",
            FIRST_FIXTURE_REGRESSION_LINE,
        );
        let download_edge = classified_fixture_edge(
            "seaglass-pipeline",
            CrateRole::Executor,
            "seaglass-platform",
            TargetFamily::PlatformProvider,
            EdgeKind::SourceImport,
            "seaglass-pipeline/src/services/pipeline/io/service.rs",
            SECOND_FIXTURE_REGRESSION_LINE,
        );
        let unrelated_edge = classified_fixture_edge(
            "seaglass-pipeline",
            CrateRole::Executor,
            "seaglass-platform",
            TargetFamily::PlatformProvider,
            EdgeKind::SourceImport,
            "seaglass-pipeline/src/executor/mod.rs",
            THIRD_FIXTURE_REGRESSION_LINE,
        );

        assert_eq!(manifest_edge.class, BoundaryClass::ShellOwned);
        assert_eq!(download_edge.class, BoundaryClass::ShellOwned);
        assert_eq!(unrelated_edge.class, BoundaryClass::Unallowlisted);
    }

    #[test]
    fn classifies_broad_facade_fixtures_as_unallowlisted() {
        let temp = tempfile::tempdir().expect("tempdir");
        seed_crate(
            temp.path(),
            WEB,
            "seaglass-types = { path = \"../seaglass-types\" }\nsg_validation = { package = \"seaglass-validation\", path = \"../seaglass-validation\" }\n",
            "use seaglass_types::flow::UiPoint;\nuse seaglass_validation::ValidationResult;\n",
        );

        let report = check(temp.path()).expect("guard report");

        assert!(!report.is_success());
        assert!(has_classified_edge(
            &report,
            WEB,
            "seaglass-types",
            BoundaryClass::Unallowlisted
        ));
        assert!(has_classified_edge(
            &report,
            WEB,
            "seaglass-validation",
            BoundaryClass::Unallowlisted
        ));
    }

    #[test]
    fn physically_defined_pipeline_models_keep_their_owner_boundary() {
        let temp = tempfile::tempdir().expect("tempdir");
        seed_crate(
            temp.path(),
            WEB,
            "seaglass-types = { path = \"../seaglass-types\" }\n",
            "use seaglass_types::pipeline::Node;\nuse seaglass_types::pipeline::Pipeline;\n",
        );

        let report = check(temp.path()).expect("guard report");
        assert!(report.is_success());
        assert_eq!(
            report.edges.iter().filter(|entry| {
                entry.edge.target == "seaglass-types" && entry.class == BoundaryClass::OwnerOwned
            }).count(),
            3,
        );
        assert!(selected_policy_issues(&report, selected_boundary_budgets()).is_empty());
    }

    #[test]
    fn unknown_nested_reexports_groups_and_wildcards_fail_closed() {
        let mut edge = classified_fixture_edge(
            WEB,
            CrateRole::Shell,
            "seaglass-types",
            TargetFamily::BroadFacade,
            EdgeKind::SourceImport,
            "seaglass-web/src/lib.rs",
            FIRST_FIXTURE_REGRESSION_LINE,
        ).edge;
        for import in [
            "use seaglass_types::pipeline::new_reexport::Thing;",
            "use seaglass_types::pipeline::node_lookup::NewForwardedType;",
            "use seaglass_types::pipeline::{Node, InputSource};",
            "use seaglass_types::pipeline::node_lookup::{NodeLookupError, NewForwardedType};",
            "pub use seaglass_types::pipeline::*;",
            "pub use seaglass_types::mapping_schema::*;",
            "use seaglass_types::pipeline::node_lookup;",
            "use seaglass_types::parsed::ParsedFileFormat;",
            "use seaglass_types::pipeline::config::IoConfig;",
            "use seaglass_types::pipeline::NodeRoleKind;",
            "use seaglass_types::pipeline::node_role::NodeRoleKind;",
            "fn mixed(_: seaglass_types::pipeline::Node) -> seaglass_types::pipeline::InputSource {",
        ] {
            edge.text = import.to_string();
            assert_eq!(classify_edge(edge.clone()).class, BoundaryClass::Unallowlisted);
        }
        for import in [
            "use seaglass_types::pipeline::{Node, Pipeline};",
            "fn identity(node: seaglass_types::pipeline::Node) -> seaglass_types::pipeline::Node {",
        ] {
            edge.text = import.to_string();
            assert_eq!(classify_edge(edge.clone()).class, BoundaryClass::OwnerOwned);
        }
    }

    #[test]
    fn a_wrapped_grouped_import_is_audited_as_one_statement() {
        let temp = tempfile::tempdir().expect("tempdir");
        seed_crate(
            temp.path(),
            WEB,
            "seaglass-types = { path = \"../seaglass-types\" }\n",
            "use seaglass_types::pipeline::{\n    Node,\n    Pipeline,\n};\n",
        );

        let report = check(temp.path()).expect("guard report");
        let edge = report
            .edges
            .iter()
            .find(|entry| {
                entry.edge.target == "seaglass-types" && entry.edge.kind == EdgeKind::SourceImport
            })
            .expect("wrapped import should produce an edge");
        assert_eq!(edge.class, BoundaryClass::OwnerOwned);
        assert_eq!(edge.edge.text, "use seaglass_types::pipeline::{ Node, Pipeline, };");
        assert_eq!(edge.edge.line, 1);
    }

    #[test]
    fn facade_reexport_prevents_manifest_from_claiming_owner_status() {
        let temp = tempfile::tempdir().expect("tempdir");
        seed_crate(
            temp.path(),
            WEB,
            "seaglass-types = { path = \"../seaglass-types\" }\n",
            "use seaglass_types::pipeline::Node;\nuse seaglass_types::flow::UiPoint;\n",
        );

        let report = check(temp.path()).expect("guard report");
        assert!(!report.is_success());
        assert_eq!(
            report.unallowlisted().iter().filter(|entry| entry.edge.target == "seaglass-types").count(),
            2,
        );
        let mut bypassed = report.clone();
        for entry in &mut bypassed.edges {
            if entry.edge.text.contains("flow::UiPoint") {
                entry.class = BoundaryClass::OwnerOwned;
            }
        }
        assert!(selected_policy_issues(&bypassed, selected_boundary_budgets())
            .iter()
            .any(|issue| issue.contains("must remain unallowlisted")));
    }

    #[test]
    fn reexported_pipeline_type_and_unused_manifest_cannot_bypass_the_ratchet() {
        let temp = tempfile::tempdir().expect("tempdir");
        seed_crate(
            temp.path(),
            WEB,
            "seaglass-types = { path = \"../seaglass-types\" }\n",
            "use seaglass_types::pipeline::InputSource;\n",
        );
        let report = check(temp.path()).expect("guard report");
        assert_eq!(report.unallowlisted().len(), 2);

        let empty = tempfile::tempdir().expect("tempdir");
        seed_crate(
            empty.path(),
            WEB,
            "seaglass-types = { path = \"../seaglass-types\" }\n",
            "pub fn unused_dependency() {}\n",
        );
        let report = check(empty.path()).expect("guard report");
        assert_eq!(report.unallowlisted().len(), 1);
        let mut bypassed = report.clone();
        bypassed.edges[0].class = BoundaryClass::OwnerOwned;
        assert!(!selected_policy_issues(&bypassed, selected_boundary_budgets()).is_empty());
    }

    #[test]
    fn rendering_shell_owns_dioxus_but_pure_viewmodel_does_not() {
        let temp = tempfile::tempdir().expect("tempdir");
        seed_crate(temp.path(), UI, "dioxus = \"0.7\"\n", "use dioxus::prelude::*;\n");
        seed_crate(
            temp.path(),
            VIEWMODEL,
            "dioxus = \"0.7\"\n",
            "use dioxus::prelude::*;\n",
        );
        let report = check(temp.path()).expect("guard report");
        assert!(has_classified_edge(&report, UI, "dioxus", BoundaryClass::ShellOwned));
        assert!(has_classified_edge(&report, VIEWMODEL, "dioxus", BoundaryClass::Unallowlisted));
    }

    #[test]
    fn executor_uses_pure_platform_contracts_but_not_effectful_adapters() {
        let temp = tempfile::tempdir().expect("tempdir");
        seed_crate(
            temp.path(),
            "seaglass-pipeline",
            "seaglass-platform-core = { path = \"../seaglass-platform-core\" }\nseaglass-platform = { path = \"../seaglass-platform\" }\n",
            "use seaglass_platform_core::traits::FileOperations;\nuse seaglass_platform::NativePlatform;\n",
        );
        let report = check(temp.path()).expect("guard report");
        assert!(has_classified_edge(
            &report,
            "seaglass-pipeline",
            "seaglass-platform-core",
            BoundaryClass::OwnerOwned
        ));
        assert!(report.unallowlisted().iter().any(|edge| {
            edge.edge.target == "seaglass-platform" && edge.edge.kind == EdgeKind::SourceImport
        }));
    }

    #[test]
    fn transformation_registry_implementation_does_not_exempt_metadata_reexports() {
        let temp = tempfile::tempdir().expect("tempdir");
        seed_crate(
            temp.path(),
            WEB,
            "seaglass-transformations = { path = \"../seaglass-transformations\" }\n",
            "use seaglass_transformations::registry::get_transformation;\nuse seaglass_transformations::registry::TransformationMetadata;\n",
        );
        let report = check(temp.path()).expect("guard report");
        assert_eq!(
            report.edges.iter().filter(|entry| entry.class == BoundaryClass::OwnerOwned).count(),
            1,
        );
        assert_eq!(report.unallowlisted().len(), 2);
    }

    #[test]
    fn dev_dependencies_are_test_only_but_production_manifest_remains_guarded() {
        let temp = tempfile::tempdir().expect("tempdir");
        seed_crate(
            temp.path(),
            VIEWMODEL,
            "seaglass-types = { path = \"../seaglass-types\" }\n[dev-dependencies]\npolars = \"0.53\"\n",
            "use seaglass_types::flow::UiPoint;\n",
        );

        let report = check(temp.path()).expect("guard report");
        assert!(!report.is_success());
        assert!(has_classified_edge(&report, VIEWMODEL, "polars", BoundaryClass::TestOnly));
        assert!(has_classified_edge(&report, VIEWMODEL, "seaglass-types", BoundaryClass::Unallowlisted));
    }

    #[test]
    fn rejects_prefix_collision_false_positives() {
        let temp = tempfile::tempdir().expect("tempdir");
        seed_crate(
            temp.path(),
            WEB,
            "# seaglass-validation = \"comment\"\nseaglass-pipeline-io = { path = \"../seaglass-pipeline-io\" }\nseaglass-validation-core = { path = \"../seaglass-validation-core\" }\nvalidation_alias = { package = \"seaglass-validation-core\", path = \"../seaglass-validation-core\" }\n[dependencies.seaglass-validation-viewmodel]\npath = \"../seaglass-validation-viewmodel\"\n",
            "use seaglass_pipeline_io::pipeline_format::PipelineFormat;\nuse seaglass_validation_core::advanced::AdvancedValidationRule;\npub use seaglass_validation_viewmodel::validation_service_types::ValidationTemplate;\nlet seaglass_validation_core_value = ();\n",
        );

        let report = check(temp.path()).expect("guard report");

        assert!(report.is_success());
        assert!(!has_target(&report, "seaglass-pipeline"));
        assert!(!has_target(&report, "seaglass-validation"));
        assert!(has_classified_edge(
            &report,
            WEB,
            "seaglass-validation-core",
            BoundaryClass::OwnerOwned
        ));
        assert!(has_classified_edge(
            &report,
            WEB,
            "seaglass-validation-viewmodel",
            BoundaryClass::OwnerOwned
        ));
    }

    #[test]
    fn classifies_test_imports_as_test_only() {
        let temp = tempfile::tempdir().expect("tempdir");
        seed_crate(
            temp.path(),
            WEB,
            "",
            "#[cfg(test)]\nmod tests { use seaglass_pipeline::executor::ExecutionOptions; }\n",
        );

        let report = check(temp.path()).expect("guard report");

        assert!(report
            .edges
            .iter()
            .any(|edge| edge.class == BoundaryClass::TestOnly));
        assert!(report.is_success());
    }

    #[test]
    fn selected_budget_accepts_allowed_boundary_classes() {
        let temp = tempfile::tempdir().expect("tempdir");
        seed_crate(
            temp.path(),
            WEB,
            "seaglass-registry-model = { path = \"../seaglass-registry-model\" }\ndioxus = \"0.7\"\n",
            "use seaglass_registry_model::ParameterDef;\nuse dioxus::prelude::*;\n",
        );
        seed_crate(
            temp.path(),
            VALIDATION_FACADE,
            "seaglass-types = { path = \"../seaglass-types\" }\n",
            "pub use seaglass_types::pipeline::Pipeline;\n",
        );

        let report = check(temp.path()).expect("guard report");
        let budget_report = selected_budget_report(&report);

        assert!(report.is_success());
        assert!(budget_report.is_success());
        assert!(has_classified_edge(
            &report,
            WEB,
            "seaglass-registry-model",
            BoundaryClass::OwnerOwned
        ));
        assert!(has_classified_edge(
            &report,
            WEB,
            "dioxus",
            BoundaryClass::ShellOwned
        ));
        assert!(has_classified_edge(
            &report,
            VALIDATION_FACADE,
            "seaglass-types",
            BoundaryClass::CompatibilityOnly
        ));
    }

    #[test]
    fn selected_budget_accepts_reviewed_baseline_counts() {
        let report = report_at_selected_budget_limits();

        let budget_report = selected_budget_report(&report);
        let policy_issues = selected_policy_issues(&report, selected_boundary_budgets());

        assert!(budget_report.is_success());
        assert!(policy_issues.is_empty());
        assert!(budget_report
            .entries
            .iter()
            .all(|entry| entry.status == BudgetStatus::WithinBudget));
    }

    #[test]
    fn selected_policy_accepts_a_lower_reviewed_limit() {
        let report = Report { edges: Vec::new() };
        let mut budgets = selected_boundary_budgets().to_vec();
        let web_budget = budgets
            .iter_mut()
            .find(|budget| budget.dependent == WEB && budget.target == "seaglass-types")
            .expect("reviewed web budget");
        web_budget.allowed_count = Some(LOWERED_WEB_TYPES_LIMIT);

        let issues = selected_policy_issues(&report, &budgets);

        assert!(issues.is_empty());
    }

    #[test]
    fn selected_policy_rejects_a_raised_reviewed_limit() {
        let report = Report { edges: Vec::new() };
        let budgets = [BoundaryBudget::budgeted(
            WEB,
            "seaglass-types",
            TargetFamily::BroadFacade,
            RAISED_WEB_TYPES_LIMIT,
            "fixture raised limit",
        )];

        let issues = selected_policy_issues(&report, &budgets);

        assert_eq!(issues.len(), REVIEWED_COMPLETION_BUDGETS.len());
        assert!(issues.iter().any(|issue| issue.contains("cannot raise")));
        assert!(issues.iter().any(|issue| issue.contains(CLI)));
    }

    #[test]
    fn selected_policy_rejects_a_broad_allow_classification() {
        let mut edge = classified_fixture_edge(
            WEB,
            CrateRole::Shell,
            "seaglass-types",
            TargetFamily::BroadFacade,
            EdgeKind::SourceImport,
            "seaglass-web/src/lib.rs",
            FIRST_FIXTURE_REGRESSION_LINE,
        );
        edge.class = BoundaryClass::CompatibilityOnly;
        edge.reason = "fixture broad allow entry";
        let report = Report { edges: vec![edge] };

        let issues = selected_policy_issues(&report, selected_boundary_budgets());

        assert_eq!(issues.len(), 1);
        assert!(issues[0].contains("must remain unallowlisted"));
        assert!(issues[0].contains("move"));
    }

    #[test]
    fn selected_budget_rejects_representative_regressions() {
        let budgets = [
            BoundaryBudget::budgeted(
                WEB,
                "seaglass-types",
                TargetFamily::BroadFacade,
                SINGLE_ALLOWED_FINDING,
                "fixture broad facade budget",
            ),
            BoundaryBudget::unbudgeted(
                VIEWMODEL,
                "polars",
                TargetFamily::BackendInternal,
                "fixture viewmodel backend-internal guard",
            ),
            BoundaryBudget::unbudgeted(
                VIEWMODEL,
                "dioxus",
                TargetFamily::ShellFramework,
                "fixture non-shell framework guard",
            ),
            BoundaryBudget::unbudgeted(
                WEB,
                "seaglass-pipeline",
                TargetFamily::BackendInternal,
                "fixture unbudgeted pipeline dependency guard",
            ),
        ];
        let report = Report {
            edges: vec![
                classified_fixture_edge(
                    WEB,
                    CrateRole::Shell,
                    "seaglass-types",
                    TargetFamily::BroadFacade,
                    EdgeKind::SourceImport,
                    "seaglass-web/src/lib.rs",
                    FIRST_FIXTURE_REGRESSION_LINE,
                ),
                classified_fixture_edge(
                    WEB,
                    CrateRole::Shell,
                    "seaglass-types",
                    TargetFamily::BroadFacade,
                    EdgeKind::SourceImport,
                    "seaglass-web/src/other.rs",
                    SECOND_FIXTURE_REGRESSION_LINE,
                ),
                classified_fixture_edge(
                    VIEWMODEL,
                    CrateRole::Viewmodel,
                    "polars",
                    TargetFamily::BackendInternal,
                    EdgeKind::SourceImport,
                    "seaglass-viewmodel/src/lib.rs",
                    FIRST_FIXTURE_REGRESSION_LINE,
                ),
                classified_fixture_edge(
                    VIEWMODEL,
                    CrateRole::Viewmodel,
                    "dioxus",
                    TargetFamily::ShellFramework,
                    EdgeKind::SourceImport,
                    "seaglass-viewmodel/src/lib.rs",
                    SECOND_FIXTURE_REGRESSION_LINE,
                ),
                classified_fixture_edge(
                    WEB,
                    CrateRole::Shell,
                    "seaglass-pipeline",
                    TargetFamily::BackendInternal,
                    EdgeKind::DirectDependency,
                    "seaglass-web/Cargo.toml",
                    FIRST_FIXTURE_REGRESSION_LINE,
                ),
            ],
        };

        let budget_report = compare_report_to_budgets(&report, &budgets);

        assert!(!budget_report.is_success());
        assert!(has_budget_status(
            &budget_report,
            WEB,
            "seaglass-types",
            BudgetStatus::OverBudget
        ));
        assert!(has_budget_status(
            &budget_report,
            VIEWMODEL,
            "polars",
            BudgetStatus::NewlyUnallowlisted
        ));
        assert!(has_budget_status(
            &budget_report,
            VIEWMODEL,
            "dioxus",
            BudgetStatus::NewlyUnallowlisted
        ));
        assert!(has_budget_status(
            &budget_report,
            WEB,
            "seaglass-pipeline",
            BudgetStatus::NewlyUnallowlisted
        ));
    }

    #[test]
    fn over_budget_finding_reports_required_metadata() {
        let budgets = [BoundaryBudget::budgeted(
            WEB,
            "seaglass-types",
            TargetFamily::BroadFacade,
            SINGLE_ALLOWED_FINDING,
            "fixture broad facade budget",
        )];
        let report = Report {
            edges: vec![
                classified_fixture_edge(
                    WEB,
                    CrateRole::Shell,
                    "seaglass-types",
                    TargetFamily::BroadFacade,
                    EdgeKind::SourceImport,
                    "seaglass-web/src/lib.rs",
                    FIRST_FIXTURE_REGRESSION_LINE,
                ),
                classified_fixture_edge(
                    WEB,
                    CrateRole::Shell,
                    "seaglass-types",
                    TargetFamily::BroadFacade,
                    EdgeKind::SourceImport,
                    "seaglass-web/src/other.rs",
                    SECOND_FIXTURE_REGRESSION_LINE,
                ),
            ],
        };

        let budget_report = compare_report_to_budgets(&report, &budgets);
        let finding = first_regression_finding(&budget_report);

        assert_eq!(finding.dependent, WEB);
        assert_eq!(finding.target, "seaglass-types");
        assert_eq!(finding.target_family, TargetFamily::BroadFacade);
        assert_eq!(finding.kind, EdgeKind::SourceImport);
        assert_eq!(finding.path, "seaglass-web/src/lib.rs");
        assert_eq!(finding.line, FIRST_FIXTURE_REGRESSION_LINE);
        assert_eq!(
            finding.reason,
            "broad compatibility facade import requires an owner reason"
        );
        assert_eq!(finding.status, BudgetStatus::OverBudget);
        let expected_rendered_finding = format!(
            "seaglass-web/src/lib.rs:{}: seaglass-web -> seaglass-types [broad-facade/source-import] over-budget",
            FIRST_FIXTURE_REGRESSION_LINE
        );
        assert!(render_budget_report(&budget_report).contains(&expected_rendered_finding));
    }

    #[test]
    fn render_report_limits_unallowlisted_findings() {
        let edge = fixture_edge(BoundaryClass::Unallowlisted);
        let rendered_finding_count = MAX_RENDERED_FINDINGS.saturating_add(1);
        let report = Report {
            edges: vec![edge; rendered_finding_count],
        };

        let rendered = render_report(&report);

        assert!(rendered.contains("unallowlisted by dependent and target:"));
        assert!(rendered.contains("more unallowlisted"));
    }

    fn seed_crate(root: &std::path::Path, name: &str, cargo_deps: &str, source: &str) {
        let crate_root = root.join(name);
        let src_root = crate_root.join(SRC_DIR);
        std::fs::create_dir_all(&src_root).expect("src root");
        std::fs::write(
            crate_root.join(CARGO_TOML),
            format!("{CARGO_BODY}{cargo_deps}"),
        )
        .expect("cargo fixture");
        std::fs::write(src_root.join(LIB_RS), source).expect("source fixture");
    }

    fn has_target(report: &Report, target: &str) -> bool {
        report.edges.iter().any(|edge| edge.edge.target == target)
    }

    fn has_classified_edge(
        report: &Report,
        dependent: &str,
        target: &str,
        class: BoundaryClass,
    ) -> bool {
        report.edges.iter().any(|edge| {
            edge.edge.dependent == dependent && edge.edge.target == target && edge.class == class
        })
    }

    fn has_budget_status(
        report: &BudgetReport,
        dependent: &str,
        target: &str,
        status: BudgetStatus,
    ) -> bool {
        report.entries.iter().any(|entry| {
            entry.budget.dependent == dependent
                && entry.budget.target == target
                && entry.status == status
        })
    }

    fn first_regression_finding(report: &BudgetReport) -> &BudgetFinding {
        report
            .entries
            .iter()
            .flat_map(|entry| entry.findings.iter())
            .next()
            .expect("regression finding")
    }

    fn report_at_selected_budget_limits() -> Report {
        let mut edges = Vec::with_capacity(EDGE_CAPACITY);
        for budget in selected_boundary_budgets() {
            let Some(allowed_count) = budget.allowed_count else {
                continue;
            };
            for index in 0..allowed_count {
                edges.push(classified_fixture_edge(
                    budget.dependent,
                    role_for_dependent(budget.dependent),
                    budget.target,
                    budget.target_family,
                    EdgeKind::SourceImport,
                    "baseline/src/lib.rs",
                    FIRST_LINE_NUMBER.saturating_add(index),
                ));
            }
        }
        Report { edges }
    }

    fn role_for_dependent(dependent: &str) -> CrateRole {
        match dependent {
            WEB | CLI => CrateRole::Shell,
            VIEWMODEL | UI => CrateRole::Viewmodel,
            "seaglass-pipeline" => CrateRole::Executor,
            VALIDATION_FACADE => CrateRole::CompatibilityFacade,
            _ => CrateRole::Shell,
        }
    }

    fn classified_fixture_edge(
        dependent: &str,
        dependent_role: CrateRole,
        target: &str,
        target_family: TargetFamily,
        kind: EdgeKind,
        path: &str,
        line: usize,
    ) -> ClassifiedEdge {
        classify_edge(Edge {
            dependent: dependent.to_string(),
            dependent_role,
            target: target.to_string(),
            target_family,
            kind,
            path: path.to_string(),
            line,
            text: format!("use {}::Fixture;", target.replace('-', "_")),
            test_only: false,
        })
    }

    fn fixture_edge(class: BoundaryClass) -> ClassifiedEdge {
        ClassifiedEdge {
            edge: Edge {
                dependent: WEB.to_string(),
                dependent_role: CrateRole::Shell,
                target: "seaglass-pipeline".to_string(),
                target_family: TargetFamily::BackendInternal,
                kind: EdgeKind::SourceImport,
                path: "seaglass-web/src/lib.rs".to_string(),
                line: FIRST_LINE_NUMBER,
                text: "use seaglass_pipeline::executor::ExecutionOptions;".to_string(),
                test_only: false,
            },
            class,
            reason: "fixture",
        }
    }
}
