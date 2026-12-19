
/// Contract family for a Rust-owned DTO group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContractFamily {
    pub id: &'static str,
    pub source_truth: &'static str,
    pub root_type: &'static str,
    pub rust_source_type: &'static str,
    pub rust_source_file: &'static str,
    pub generated_contract_path: &'static str,
    pub fixture_paths: &'static [&'static str],
    pub generation_command: &'static str,
    pub validation_command: &'static str,
    pub closed: bool,
    pub versioned: bool,
    pub definitions: &'static [ContractDef],
}

/// Domain-specific plan for a selected Rust-derived contract owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DomainArtifactPlan {
    pub domain_id: &'static str,
    pub owner_domain: &'static str,
    pub generated_contract_path: &'static str,
    pub fixture_paths: &'static [&'static str],
    pub generation_command: &'static str,
    pub validation_command: &'static str,
    pub compatibility_behavior: &'static str,
    pub failure_modes: &'static [&'static str],
    pub allowed_exceptions: &'static [&'static str],
}

/// Structured diagnostic for invalid selected-domain artifact plans.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContractDomainError {
    pub domain_id: String,
    pub detail: String,
}

#[derive(Clone, Copy)]
struct MissingFact<'a> {
    domain_id: &'a str,
    fact: &'a str,
}

struct RequiredFact<'a> {
    fact: MissingFact<'a>,
    value: &'a str,
}

struct RequiredFactSlice<'a> {
    fact: MissingFact<'a>,
    values: &'a [&'a str],
}

struct DomainCommand<'a> {
    fact: MissingFact<'a>,
    command: &'a str,
}

struct DomainMismatch<'a> {
    domain_id: &'a str,
    fact: &'a str,
    expected: &'a str,
    actual: &'a str,
}

impl ContractDomainError {
    fn new(domain_id: &str, detail: String) -> Self {
        Self {
            domain_id: domain_id.to_string(),
            detail,
        }
    }

    fn missing_plan(domain_id: &str) -> Self {
        Self::new(domain_id, "missing selected artifact plan".to_string())
    }

    fn missing_family(domain_id: &str) -> Self {
        Self::new(domain_id, "missing contract family for domain".to_string())
    }

    fn missing_fact(input: MissingFact<'_>) -> Self {
        Self::new(
            input.domain_id,
            format!("missing artifact-plan fact `{}`", input.fact),
        )
    }

    fn mismatch(input: DomainMismatch<'_>) -> Self {
        Self::new(
            input.domain_id,
            format!(
                "artifact-plan {} mismatch: expected `{}`, got `{}`",
                input.fact, input.expected, input.actual
            ),
        )
    }
}

impl std::fmt::Display for ContractDomainError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "rust-derived contract domain `{}`: {}",
            self.domain_id, self.detail
        )
    }
}

impl std::error::Error for ContractDomainError {}

/// Registry entry for surfaces intentionally not owned by Nickel contracts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NonCandidateSurface {
    pub id: &'static str,
    pub source_truth: &'static str,
    pub reason: &'static str,
}

/// One Nickel contract definition generated inside a family artifact.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContractDef {
    pub name: &'static str,
    pub fields: &'static [ContractField],
}

/// A Rust/Serde field exposed in a Nickel contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContractField {
    pub name: &'static str,
    pub contract: FieldContract,
    pub required: bool,
}

/// Reviewed exception for a generated field that intentionally remains dynamic.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DynFieldException {
    pub family_id: &'static str,
    pub type_name: &'static str,
    pub field_name: &'static str,
    pub source_truth_owner: &'static str,
    pub rationale: &'static str,
    pub next_tightening_gate: &'static str,
}

/// Approved dynamic-field budget for one generated contract family.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DynFieldBudget {
    pub family_id: &'static str,
    pub max_dynamic_fields: usize,
    pub selected_replacements: &'static [&'static str],
    pub next_review_gate: &'static str,
}

/// Bounded type algebra used to generate deterministic Nickel contracts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldContract {
    String,
    NonEmptyString,
    Bool,
    Number,
    NonNegativeInteger,
    Timestamp,
    Blake3Hex,
    UriLike,
    MimeLike,
    Dyn,
    ExactNumber(u32),
    Array(&'static str),
    Named(&'static str),
    Enum(&'static [&'static str]),
    /// Accepts `null` (the JSON `null` a Rust `Option` serializes) or the inner contract.
    Nullable(&'static FieldContract),
}

const MAX_GENERATED_CONTRACT_ARTIFACTS: usize = 16;
const REGISTRY_MANIFEST_ARTIFACT_COUNT: usize = 1;
const EXECUTION_RECEIPT_SCHEMA_VERSION: u32 = 3;
const BLAKE3_HEX_LENGTH: usize = 64;
const DEFAULT_RUST_DERIVED_GENERATION_COMMAND: &str =
    "cargo run -p seaglass-config-nickel --bin rust_derived_contracts";
const DEFAULT_RUST_DERIVED_VALIDATION_COMMAND: &str =
    "cargo test -p seaglass-config-nickel --test rust_derived_contracts";
const RECEIPT_DOMAIN_GENERATION_COMMAND: &str =
    "cargo run -p seaglass-config-nickel --bin rust_derived_contracts -- --domain receipt";
const RECEIPT_DOMAIN_VALIDATION_COMMAND: &str = "cargo test -p seaglass-config-nickel --test rust_derived_contracts receipt_domain_artifact_plan_is_explicit_and_scoped";
const RECEIPT_CONTRACT_PATH: &str = "seaglass-config-nickel/src/contracts/generated/receipt.ncl";
const REGISTRY_MANIFEST_CONTRACT_PATH: &str =
    "seaglass-config-nickel/src/contracts/generated/registry.ncl";
const EXECUTION_RECEIPT_FIXTURE_PATH: &str =
    "seaglass-config-nickel/tests/fixtures/rust-derived-contracts/execution-receipt.json";
const EXECUTION_FAILURE_RECEIPT_FIXTURE_PATH: &str =
    "seaglass-config-nickel/tests/fixtures/rust-derived-contracts/execution-failure-receipt.json";
const RECEIPT_FIXTURE_PATHS: &[&str] =
    &[EXECUTION_FAILURE_RECEIPT_FIXTURE_PATH, EXECUTION_RECEIPT_FIXTURE_PATH];
const RECEIPT_DOMAIN_OWNER: &str = "execution receipt domain";
const RECEIPT_COMPATIBILITY_BEHAVIOR: &str =
    "default all-domain generation still emits every Rust-derived contract artifact";
const RECEIPT_FAILURE_MODES: &[&str] = &[
    "missing generated file: receipt.ncl is compared by check mode and freshness tests",
    "malformed fixture: execution-receipt.json must parse before Nickel validation",
    "domain/artifact mismatch: receipt plan path must match the receipt family path",
    "invalid validation command: receipt plan must name the selected receipt domain",
    "stale generated contract: --check reports receipt.ncl drift",
];
const RECEIPT_ALLOWED_EXCEPTIONS: &[&str] = &[
    "default-command compatibility: the no-argument generator still covers all domains",
    "generated constraint: registry.ncl is refreshed with selected plan metadata",
];
const AGENT_SESSION_DYN_BUDGET_MAX: usize = 9;
const MCP_DYN_BUDGET_MAX: usize = 3;
const RECEIPT_DYN_BUDGET_MAX: usize = 5;
const RECEIPT_SELECTED_DYN_REPLACEMENTS: &[&str] = &["ExecutionFacts.streaming_chunk_estimate"];
const NO_SELECTED_DYN_REPLACEMENTS: &[&str] = &[];
const AGENT_SESSION_DYN_REVIEW_GATE: &str = "type AgentPermission, AgentActionKind, AgentTrustMode, and AgentTrustProfile aliases after wire compatibility fixtures are migrated";
const MCP_DYN_REVIEW_GATE: &str =
    "type MCP payload content only after tool/resource schemas become protocol-owned";
const RECEIPT_DYN_REVIEW_GATE: &str = "type execution plan/options/nodes after replay receipt structs are promoted to contract-owned records";

pub const DYN_FIELD_BUDGETS: &[DynFieldBudget] = &[
    DynFieldBudget {
        family_id: "agent-session",
        max_dynamic_fields: AGENT_SESSION_DYN_BUDGET_MAX,
        selected_replacements: NO_SELECTED_DYN_REPLACEMENTS,
        next_review_gate: AGENT_SESSION_DYN_REVIEW_GATE,
    },
    DynFieldBudget {
        family_id: "mcp",
        max_dynamic_fields: MCP_DYN_BUDGET_MAX,
        selected_replacements: NO_SELECTED_DYN_REPLACEMENTS,
        next_review_gate: MCP_DYN_REVIEW_GATE,
    },
    DynFieldBudget {
        family_id: "receipt",
        max_dynamic_fields: RECEIPT_DYN_BUDGET_MAX,
        selected_replacements: RECEIPT_SELECTED_DYN_REPLACEMENTS,
        next_review_gate: RECEIPT_DYN_REVIEW_GATE,
    },
];

const AGENT_SESSION_STATUS: &[&str] =
    &["Cancelled", "Failed", "NotStarted", "Running", "Succeeded"];
const VALIDATION_STATUS: &[&str] = &["Failed", "NotRun", "Passed", "Warning"];
const AGENT_EVENT_KIND: &[&str] = &[
    "ArtifactProduced",
    "CommandApplied",
    "Denied",
    "Failed",
    "GraphChanged",
    "Observed",
    "PatchCommitted",
    "PatchDiscarded",
    "PatchPreviewed",
    "PipelineRun",
    "SelectionChanged",
    "TransactionRolledBack",
    "ValidationRun",
];
const AGENT_ERROR_KIND: &[&str] = &[
    "Execution",
    "Internal",
    "PermissionDenied",
    "Serialization",
    "StaleState",
    "UnsupportedOperation",
    "Validation",
];
const MCP_ERROR_KIND: &[&str] = &[
    "Execution",
    "Internal",
    "PermissionDenied",
    "Serialization",
    "StaleState",
    "UnsupportedOperation",
    "Validation",
];
