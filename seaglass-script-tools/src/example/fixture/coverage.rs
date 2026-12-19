#[path = "coverage/parse.rs"]
mod parse;
#[path = "coverage/scan.rs"]
mod scan;
#[path = "coverage/validate.rs"]
mod validate;

#[cfg(test)]
#[path = "coverage/tests.rs"]
mod tests;

type PathSet = std::collections::BTreeSet<String>;
type OutcomeCounts = std::collections::BTreeMap<&'static str, usize>;
type OracleCounts = std::collections::BTreeMap<&'static str, usize>;
type DirEntry = std::fs::DirEntry;

const MANIFEST_PATH: &str = "docs/example-fixture-coverage.ncl";
const EXAMPLES_DIR: &str = "examples";
const NICKEL_EXTENSION: &str = "ncl";
const REPO_PATH_SEPARATOR: &str = "/";
const PATH_FIELD: &str = "path";
const COVERAGE_FIELD: &str = "coverage";
const EXPECTED_OUTCOME_FIELD: &str = "expected_outcome";
const EXECUTION_FIELD: &str = "execution";
const ORACLE_LEVEL_FIELD: &str = "oracle_level";
const RAIL_FIELD: &str = "rail";
const REASON_FIELD: &str = "reason";
const POSITIVE_OUTCOME: &str = "positive";
const NEGATIVE_OUTCOME: &str = "negative";
const INVENTORY_ONLY_OUTCOME: &str = "inventory-only";
const AUDIT_RECEIPT_EXAMPLES_EXECUTION: &str = "audit-receipt-examples";
const CLI_EXAMPLE_PIPELINES_EXECUTION: &str = "cli-example-pipelines";
const CLI_ROOT_EXAMPLES_EXECUTION: &str = "cli-root-examples";
const CONTRACT_ONLY_EXECUTION: &str = "contract-only";
const EXPECTED_RUNTIME_FAILURE_EXECUTION: &str = "expected-runtime-failure";
const INVENTORY_ONLY_EXECUTION: &str = "inventory-only";
const CONTRACT_ONLY_ORACLE: &str = "contract-only";
const EXPECTED_RUNTIME_FAILURE_ORACLE: &str = "expected-runtime-failure";
const INVENTORY_ONLY_ORACLE: &str = "inventory-only";
const OUTPUT_EXACT_ORACLE: &str = "output-exact";
const RUNTIME_SMOKE_ORACLE: &str = "runtime-smoke";
const ENTRY_LINE_PREFIX: &str = "{ path = ";
const FIRST_LINE_NUMBER: usize = 1;
const INITIAL_DIRECTORY_STACK_CAPACITY: usize = 8;

const REQUIRED_MANIFEST_TOKENS: &[&str] = &[
    "ExampleFixtureCoverageManifest",
    "FixtureCoverageEntry",
    "coverage =",
    "expected_outcome =",
    "execution =",
    "oracle_level =",
    "fixtures =",
];

const ALLOWED_COVERAGE_KINDS: &[&str] = &[
    "audit-receipt-negative",
    "audit-receipt-positive",
    "alternate-pipeline-schema-inventory",
    "mapping-contract",
    "mapping-expression-inventory",
    "pipeline-contract",
];

const ALLOWED_OUTCOMES: &[&str] = &[POSITIVE_OUTCOME, NEGATIVE_OUTCOME, INVENTORY_ONLY_OUTCOME];

const ALLOWED_EXECUTIONS: &[&str] = &[
    AUDIT_RECEIPT_EXAMPLES_EXECUTION,
    CLI_EXAMPLE_PIPELINES_EXECUTION,
    CLI_ROOT_EXAMPLES_EXECUTION,
    CONTRACT_ONLY_EXECUTION,
    EXPECTED_RUNTIME_FAILURE_EXECUTION,
    INVENTORY_ONLY_EXECUTION,
];

const ALLOWED_ORACLE_LEVELS: &[&str] = &[
    CONTRACT_ONLY_ORACLE,
    EXPECTED_RUNTIME_FAILURE_ORACLE,
    INVENTORY_ONLY_ORACLE,
    OUTPUT_EXACT_ORACLE,
    RUNTIME_SMOKE_ORACLE,
];

const EXECUTED_EXAMPLE_RAILS: &[&str] = &[
    AUDIT_RECEIPT_EXAMPLES_EXECUTION,
    CLI_EXAMPLE_PIPELINES_EXECUTION,
    CLI_ROOT_EXAMPLES_EXECUTION,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub discovered_fixtures: usize,
    pub manifest_entries: usize,
    pub coverage_kinds: usize,
    pub execution_kinds: usize,
    pub positive_fixtures: usize,
    pub negative_fixtures: usize,
    pub inventory_only_fixtures: usize,
    pub executed_fixtures: usize,
    pub expected_runtime_failures: usize,
    pub oracle_levels: usize,
    pub contract_only_oracles: usize,
    pub expected_runtime_failure_oracles: usize,
    pub inventory_only_oracles: usize,
    pub output_exact_oracles: usize,
    pub runtime_smoke_oracles: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    path: String,
    coverage: String,
    expected_outcome: String,
    execution: String,
    oracle_level: String,
    rail: String,
    reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CheckInput {
    discovered_paths: PathSet,
    entries: Vec<Entry>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("failed to read {path}: {source}")]
    ReadFile {
        path: &'static str,
        source: std::io::Error,
    },
    #[error("failed to read directory {path}: {source}")]
    ReadDir {
        path: std::path::PathBuf,
        source: std::io::Error,
    },
    #[error("failed to inspect directory entry {path}: {source}")]
    DirEntry {
        path: std::path::PathBuf,
        source: std::io::Error,
    },
    #[error("example fixture path is not valid UTF-8: {path}")]
    NonUtf8Path { path: std::path::PathBuf },
    #[error("example fixture manifest missing token: {token}")]
    MissingManifestToken { token: &'static str },
    #[error("example fixture coverage manifest has no fixture entries")]
    EmptyManifest,
    #[error("example fixture coverage line number overflowed")]
    LineNumberOverflow,
    #[error("example fixture coverage line {line} field {field} offset overflowed")]
    FieldOffsetOverflow { line: usize, field: &'static str },
    #[error("example fixture coverage line {line} missing field {field}")]
    MissingField { line: usize, field: &'static str },
    #[error("example fixture coverage line {line} field {field} is empty")]
    EmptyField { line: usize, field: &'static str },
    #[error("example fixture coverage manifest contains duplicate path: {path}")]
    DuplicatePath { path: String },
    #[error("example fixture coverage manifest omits discovered fixture: {path}")]
    MissingDiscoveredFixture { path: String },
    #[error("example fixture coverage manifest references missing fixture: {path}")]
    UnknownFixture { path: String },
    #[error("example fixture coverage manifest uses unknown coverage kind {coverage} for {path}")]
    UnknownCoverage { path: String, coverage: String },
    #[error(
        "example fixture coverage manifest uses unknown expected outcome {outcome} for {path}"
    )]
    UnknownOutcome { path: String, outcome: String },
    #[error("example fixture coverage manifest uses unknown execution {execution} for {path}")]
    UnknownExecution { path: String, execution: String },
    #[error(
        "example fixture coverage manifest uses unknown oracle level {oracle_level} for {path}"
    )]
    UnknownOracleLevel { path: String, oracle_level: String },
    #[error("example fixture coverage manifest must include at least one positive fixture")]
    MissingPositiveFixture,
    #[error("example fixture coverage manifest must include at least one negative fixture")]
    MissingNegativeFixture,
    #[error("example fixture coverage manifest must include at least one inventory-only fixture")]
    MissingInventoryOnlyFixture,
    #[error("example fixture coverage manifest must include at least one executed fixture")]
    MissingExecutedFixture,
    #[error(
        "example fixture coverage manifest must include at least one expected runtime failure fixture"
    )]
    MissingExpectedRuntimeFailureFixture,
    #[error("example fixture coverage manifest must include at least one output-exact oracle")]
    MissingOutputExactOracle,
    #[error(
        "example fixture coverage manifest must include at least one expected-runtime-failure oracle"
    )]
    MissingExpectedRuntimeFailureOracle,
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn run_check(repo_root: &std::path::Path) -> Result<Report> {
    debug_assert!(!repo_root.as_os_str().is_empty());
    debug_assert!(!MANIFEST_PATH.is_empty());
    debug_assert!(!EXAMPLES_DIR.is_empty());

    let manifest = parse::read_manifest(repo_root)?;
    let entries = parse::manifest_entries(&manifest)?;
    let discovered_paths = scan::discover_files(repo_root)?;
    validate::check(CheckInput {
        discovered_paths,
        entries,
    })
}
