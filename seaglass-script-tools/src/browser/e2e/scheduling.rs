use std::collections::BTreeSet;

const TESTS_DIR: &str = "seaglass-test-harness/tests";
const RUST_EXTENSION: &str = "rs";
const IGNORE_ATTRIBUTE_PREFIX: &str = "#[ignore";
const IGNORE_REASON_NEEDLE: &str = "#[ignore =";
const TEST_ATTRIBUTE: &str = "#[test]";
const TOKIO_TEST_ATTRIBUTE: &str = "#[tokio::test]";
const FUNCTION_NEEDLE: &str = "fn ";
const ASYNC_FUNCTION_NEEDLE: &str = "async fn ";
const SHARED_SESSION_TOKEN: &str = "SharedSession::get";
const SHARED_SESSION_HELPER_TOKEN: &str = "session().await";
const FRESH_TAB_TOKEN: &str = "TestIsolationMode::FreshTab";
const FRESH_STORAGE_TOKEN: &str = "TestIsolationMode::FreshStorage";
const SEEDED_STORAGE_TOKEN: &str = "TestIsolationMode::SeededStorage";
const RESET_APP_STATE_TOKEN: &str = "TestIsolationMode::ResetAppState";
const FILE_PICKER_INPUT_TOKEN: &str = "file-picker-input";
const FILE_UPLOAD_TOKEN: &str = "upload_text_file_to_input";
const VISUAL_TEST_PREFIX: &str = "visual_";
const SAVE_PIPELINE_TOKEN: &str = "save_pipeline";
const LOAD_PIPELINE_TOKEN: &str = "load_pipeline";
const EXPORT_PIPELINE_TOKEN: &str = "export_pipeline";
const LOCAL_STORAGE_TOKEN: &str = "localStorage";
const BROWSER_PROJECT_TOKEN: &str = "BROWSER_PROJECT";
const PRESS_KEY_TOKEN: &str = "press_key";
const DRIVER_MUTATION_TOKEN: &str = "driver().";
const BROWSER_REASON_TOKEN: &str = "browser";
const LIVE_REASON_TOKEN: &str = "live";
const HOST_OWNED_REASON_TOKEN: &str = "host-owned";
const POSTGRES_REASON_TOKEN: &str = "postgres";
const S3_REASON_TOKEN: &str = "s3";
const HTTP_REASON_TOKEN: &str = "http";
const HUMAN_LINE_OFFSET: usize = 1;
const MAX_TEST_NAME_LOOKAHEAD_LINES: usize = 8;
const GROUP_CAPACITY: usize = 12;
const FILTER_COMMAND_PREFIX: &str =
    "env CARGO_TARGET_DIR=target RUSTC_WRAPPER= cargo nextest run -p seaglass-test-harness -E '";
const FILTER_COMMAND_SUFFIX_PARALLEL: &str = "' --run-ignored all --no-fail-fast";
const FILTER_COMMAND_SUFFIX_SERIAL: &str = "' --run-ignored all --test-threads 1 --no-fail-fast";
const SCOPE_WARNING: &str = "Advisory browser scheduling metadata only; no generated group is a default-local or release-readiness claim.";
const SCHEDULED_RAIL_SCOPE_WARNING: &str = "Operator-invoked scheduled browser UI rail; dry-run evidence is not a default-local or release-readiness claim.";
const DEFAULT_SCHEDULED_RAIL_ARTIFACT_DIR: &str = "target/browser-e2e-scheduled-rail";
const SCHEDULED_RAIL_PLAN_ARTIFACT: &str = "scheduled-rail-plan.md";
const SCHEDULED_RAIL_COVERAGE_ARTIFACT: &str = "scheduled-rail-coverage.md";
const SCHEDULED_RAIL_PLAN_JSON_ARTIFACT: &str = "scheduled-rail-plan.json";
const LIVE_EXCLUSION_REASON: &str = "live/default-off prerequisite not enabled";
const INCLUDED_REASON: &str = "scheduled";
const CARGO_COMMAND: &str = "cargo";
const NEXTEST_COMMAND: &str = "nextest";
const RUN_COMMAND: &str = "run";
const PACKAGE_FLAG: &str = "-p";
const TEST_HARNESS_PACKAGE: &str = "seaglass-test-harness";
const FILTER_FLAG: &str = "-E";
const RUN_IGNORED_FLAG: &str = "--run-ignored";
const RUN_IGNORED_ALL: &str = "all";
const TEST_THREADS_FLAG: &str = "--test-threads";
const ONE_TEST_THREAD: &str = "1";
const NO_FAIL_FAST_FLAG: &str = "--no-fail-fast";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
pub enum IsolationMode {
    SharedSessionReadOnly,
    SharedSessionBrowserGlobal,
    FreshTab,
    FreshStorage,
    SeededStorage,
    ResetAppState,
    LiveDefaultOff,
    Missing,
}

impl IsolationMode {
    fn label(self) -> &'static str {
        match self {
            Self::SharedSessionReadOnly => "shared-session-read-only",
            Self::SharedSessionBrowserGlobal => "shared-session-browser-global",
            Self::FreshTab => "fresh-tab",
            Self::FreshStorage => "fresh-storage",
            Self::SeededStorage => "seeded-storage-isolated-origin",
            Self::ResetAppState => "reset-app-state",
            Self::LiveDefaultOff => "live-default-off",
            Self::Missing => "missing",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
pub enum IsolationRequirement {
    ReadOnlySharedSession,
    FreshTab,
    StorageMutation,
    SeededOrigin,
    AppReset,
    FilePicker,
    VisualBaseline,
    LiveConnector,
    BrowserGlobalState,
}

impl IsolationRequirement {
    fn label(self) -> &'static str {
        match self {
            Self::ReadOnlySharedSession => "read-only-shared-session",
            Self::FreshTab => "fresh-tab",
            Self::StorageMutation => "storage-mutation",
            Self::SeededOrigin => "seeded-origin",
            Self::AppReset => "app-reset",
            Self::FilePicker => "file-picker",
            Self::VisualBaseline => "visual-baseline",
            Self::LiveConnector => "live-connector",
            Self::BrowserGlobalState => "browser-global-state",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum SchedulingIntent {
    CandidateParallel,
    ConservativeSerial,
    MissingMetadata,
}

impl SchedulingIntent {
    fn label(self) -> &'static str {
        match self {
            Self::CandidateParallel => "candidate-parallel",
            Self::ConservativeSerial => "conservative-serial",
            Self::MissingMetadata => "missing-metadata",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct BrowserTestFact {
    pub name: String,
    pub source_path: String,
    pub line: usize,
    pub ignore_reason: String,
    pub isolation: IsolationMode,
    pub requirements: Vec<IsolationRequirement>,
    pub intent: SchedulingIntent,
    pub rationale: String,
}

impl BrowserTestFact {
    fn has_requirement(&self, requirement: IsolationRequirement) -> bool {
        self.requirements.contains(&requirement)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestFile {
    pub path: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct IgnoredTest {
    name: String,
    line: usize,
    reason: String,
    body: String,
    source_path: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum ExecutionMode {
    Parallel,
    Serial,
}

impl ExecutionMode {
    fn label(self) -> &'static str {
        match self {
            Self::Parallel => "parallel",
            Self::Serial => "serial",
        }
    }

    fn command_suffix(self) -> &'static str {
        match self {
            Self::Parallel => FILTER_COMMAND_SUFFIX_PARALLEL,
            Self::Serial => FILTER_COMMAND_SUFFIX_SERIAL,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ScheduleGroup {
    pub id: String,
    pub execution: ExecutionMode,
    pub reason: String,
    pub nextest_command: String,
    pub tests: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Schedule {
    pub scope_warning: String,
    pub groups: Vec<ScheduleGroup>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ScheduledRailOptions {
    pub artifact_dir: String,
    pub include_live: bool,
    pub expected_tests: Vec<String>,
}

impl Default for ScheduledRailOptions {
    fn default() -> Self {
        Self {
            artifact_dir: DEFAULT_SCHEDULED_RAIL_ARTIFACT_DIR.to_string(),
            include_live: false,
            expected_tests: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ScheduledRailPlan {
    pub scope_warning: String,
    pub artifact_dir: String,
    pub report_path: String,
    pub coverage_path: String,
    pub plan_json_path: String,
    pub coverage: ScheduledRailCoverage,
    pub groups: Vec<ScheduledRailGroup>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ScheduledRailCoverage {
    pub included: Vec<ScheduledRailCoverageEntry>,
    pub excluded: Vec<ScheduledRailCoverageEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ScheduledRailCoverageEntry {
    pub test: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ScheduledRailGroup {
    pub id: String,
    pub execution: ExecutionMode,
    pub reason: String,
    pub command: Vec<String>,
    pub command_display: String,
    pub log_path: String,
    pub status_path: String,
    pub tests_path: String,
    pub tests: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct GroupPolicy {
    id: &'static str,
    execution: ExecutionMode,
    reason: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum DiagnosticCode {
    MissingMetadata,
    DuplicateTest,
    StaleScheduleEntry,
    UnsafeGroupMix,
    ParallelStorageMutation,
    ParallelVisualBaseline,
    ParallelFilePicker,
    ParallelLiveConnector,
    ParallelBrowserGlobalState,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Diagnostic {
    pub code: DiagnosticCode,
    pub test: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct RunOutput {
    pub facts: Vec<BrowserTestFact>,
    pub schedule: Schedule,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("failed to read browser test directory {path}: {source}")]
    ReadDir {
        path: &'static str,
        source: std::io::Error,
    },
    #[error("failed to read browser test file {path}: {source}")]
    ReadFile {
        path: String,
        source: std::io::Error,
    },
    #[error("browser E2E scheduling metadata failed closed:\n{summary}")]
    InvalidSchedule { summary: String },
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn run_check(repo_root: &std::path::Path) -> Result<RunOutput> {
    let files = read_browser_test_files(repo_root)?;
    let facts = discover_facts(&files);
    let schedule = build_schedule(&facts).map_err(|diagnostics| Error::InvalidSchedule {
        summary: render_diagnostics(&diagnostics),
    })?;
    Ok(RunOutput { facts, schedule })
}

pub fn plan_scheduled_rail(
    repo_root: &std::path::Path,
    options: ScheduledRailOptions,
) -> Result<ScheduledRailPlan> {
    let files = read_browser_test_files(repo_root)?;
    let facts = discover_facts(&files);
    build_scheduled_rail_plan(&facts, options).map_err(|diagnostics| Error::InvalidSchedule {
        summary: render_diagnostics(&diagnostics),
    })
}

pub fn discover_facts(files: &[TestFile]) -> Vec<BrowserTestFact> {
    let mut facts = Vec::new();
    for file in files {
        facts.extend(discover_file_facts(file));
    }
    facts.sort_by(|left, right| {
        left.source_path
            .cmp(&right.source_path)
            .then(left.name.cmp(&right.name))
    });
    facts
}

pub fn build_schedule(facts: &[BrowserTestFact]) -> std::result::Result<Schedule, Vec<Diagnostic>> {
    let diagnostics = validate_facts(facts);
    if !diagnostics.is_empty() {
        return Err(diagnostics);
    }

    let mut group_entries: Vec<(GroupPolicy, Vec<String>)> = Vec::with_capacity(GROUP_CAPACITY);
    for fact in facts {
        let policy = group_policy(fact);
        push_group_entry(&mut group_entries, policy, fact.name.clone());
    }

    let mut groups = Vec::with_capacity(group_entries.len());
    for (policy, mut tests) in group_entries {
        tests.sort();
        groups.push(ScheduleGroup {
            id: policy.id.to_string(),
            execution: policy.execution,
            reason: policy.reason.to_string(),
            nextest_command: nextest_command(policy.execution, &tests),
            tests,
        });
    }
    groups.sort_by(|left, right| left.id.cmp(&right.id));

    Ok(Schedule {
        scope_warning: SCOPE_WARNING.to_string(),
        groups,
    })
}

pub fn build_scheduled_rail_plan(
    facts: &[BrowserTestFact],
    options: ScheduledRailOptions,
) -> std::result::Result<ScheduledRailPlan, Vec<Diagnostic>> {
    let diagnostics = validate_scheduled_rail_facts(facts, &options);
    if !diagnostics.is_empty() {
        return Err(diagnostics);
    }

    let (included_facts, excluded) = scheduled_rail_selection(facts, options.include_live);
    let schedule = build_schedule(&included_facts)?;
    let group_diagnostics = validate_scheduled_groups(&schedule.groups, &included_facts);
    if !group_diagnostics.is_empty() {
        return Err(group_diagnostics);
    }

    let artifact_dir = options.artifact_dir;
    let groups = materialize_scheduled_groups(&schedule.groups, &artifact_dir);
    Ok(ScheduledRailPlan {
        scope_warning: SCHEDULED_RAIL_SCOPE_WARNING.to_string(),
        report_path: artifact_path(&artifact_dir, SCHEDULED_RAIL_PLAN_ARTIFACT),
        coverage_path: artifact_path(&artifact_dir, SCHEDULED_RAIL_COVERAGE_ARTIFACT),
        plan_json_path: artifact_path(&artifact_dir, SCHEDULED_RAIL_PLAN_JSON_ARTIFACT),
        artifact_dir,
        coverage: ScheduledRailCoverage {
            included: coverage_entries(&included_facts, INCLUDED_REASON),
            excluded,
        },
        groups,
    })
}

fn validate_scheduled_rail_facts(
    facts: &[BrowserTestFact],
    options: &ScheduledRailOptions,
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    diagnostics.extend(duplicate_test_diagnostics(facts));
    diagnostics.extend(stale_expected_test_diagnostics(
        facts,
        &options.expected_tests,
    ));
    diagnostics.extend(validate_facts(facts));
    diagnostics
}

fn duplicate_test_diagnostics(facts: &[BrowserTestFact]) -> Vec<Diagnostic> {
    let mut seen = BTreeSet::new();
    let mut duplicates = BTreeSet::new();
    for fact in facts {
        if !seen.insert(fact.name.as_str()) {
            duplicates.insert(fact.name.as_str());
        }
    }
    duplicates
        .into_iter()
        .map(|test| Diagnostic {
            code: DiagnosticCode::DuplicateTest,
            test: test.to_string(),
            message: "browser schedule discovered duplicate test name".to_string(),
        })
        .collect()
}

fn stale_expected_test_diagnostics(
    facts: &[BrowserTestFact],
    expected_tests: &[String],
) -> Vec<Diagnostic> {
    if expected_tests.is_empty() {
        return Vec::new();
    }
    let discovered = facts
        .iter()
        .map(|fact| fact.name.as_str())
        .collect::<BTreeSet<_>>();
    expected_tests
        .iter()
        .filter(|test| !discovered.contains(test.as_str()))
        .map(|test| Diagnostic {
            code: DiagnosticCode::StaleScheduleEntry,
            test: test.clone(),
            message: "expected schedule entry no longer matches discovered browser tests"
                .to_string(),
        })
        .collect()
}

fn scheduled_rail_selection(
    facts: &[BrowserTestFact],
    include_live: bool,
) -> (Vec<BrowserTestFact>, Vec<ScheduledRailCoverageEntry>) {
    let mut included = Vec::new();
    let mut excluded = Vec::new();
    for fact in facts {
        if fact.has_requirement(IsolationRequirement::LiveConnector) && !include_live {
            excluded.push(ScheduledRailCoverageEntry {
                test: fact.name.clone(),
                reason: LIVE_EXCLUSION_REASON.to_string(),
            });
        } else {
            included.push(fact.clone());
        }
    }
    excluded.sort_by(|left, right| left.test.cmp(&right.test));
    (included, excluded)
}

fn coverage_entries(facts: &[BrowserTestFact], reason: &str) -> Vec<ScheduledRailCoverageEntry> {
    let mut entries = facts
        .iter()
        .map(|fact| ScheduledRailCoverageEntry {
            test: fact.name.clone(),
            reason: reason.to_string(),
        })
        .collect::<Vec<_>>();
    entries.sort_by(|left, right| left.test.cmp(&right.test));
    entries
}

fn validate_scheduled_groups(
    groups: &[ScheduleGroup],
    facts: &[BrowserTestFact],
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for group in groups {
        if group.execution != ExecutionMode::Parallel {
            continue;
        }
        for test in &group.tests {
            let Some(fact) = facts.iter().find(|fact| fact.name == *test) else {
                continue;
            };
            if has_serial_requirement(fact) {
                diagnostics.push(Diagnostic {
                    code: DiagnosticCode::UnsafeGroupMix,
                    test: test.clone(),
                    message: format!("parallel group {} contains serial-only facts", group.id),
                });
            }
        }
    }
    diagnostics
}

fn has_serial_requirement(fact: &BrowserTestFact) -> bool {
    fact.has_requirement(IsolationRequirement::VisualBaseline)
        || fact.has_requirement(IsolationRequirement::FilePicker)
        || fact.has_requirement(IsolationRequirement::StorageMutation)
        || fact.has_requirement(IsolationRequirement::LiveConnector)
        || fact.has_requirement(IsolationRequirement::BrowserGlobalState)
        || fact.has_requirement(IsolationRequirement::AppReset)
}

fn materialize_scheduled_groups(
    groups: &[ScheduleGroup],
    artifact_dir: &str,
) -> Vec<ScheduledRailGroup> {
    groups
        .iter()
        .map(|group| ScheduledRailGroup {
            id: group.id.clone(),
            execution: group.execution,
            reason: group.reason.clone(),
            command: nextest_command_args(group.execution, &group.tests),
            command_display: group.nextest_command.clone(),
            log_path: artifact_path(artifact_dir, &format!("groups/{}/nextest.log", group.id)),
            status_path: artifact_path(artifact_dir, &format!("groups/{}/status.txt", group.id)),
            tests_path: artifact_path(artifact_dir, &format!("groups/{}/tests.txt", group.id)),
            tests: group.tests.clone(),
        })
        .collect()
}

fn artifact_path(artifact_dir: &str, leaf: &str) -> String {
    format!("{artifact_dir}/{leaf}")
}

pub fn render_inventory(facts: &[BrowserTestFact]) -> String {
    let mut lines = vec![
        "# Browser E2E scheduling model".to_string(),
        String::new(),
        SCOPE_WARNING.to_string(),
        String::new(),
        "| Test | Source | Isolation | Facts | Intent | Rationale |".to_string(),
        "| --- | --- | --- | --- | --- | --- |".to_string(),
    ];
    for fact in facts {
        lines.push(format!(
            "| `{}` | `{}`:{} | {} | {} | {} | {} |",
            fact.name,
            fact.source_path,
            fact.line,
            fact.isolation.label(),
            requirement_labels(&fact.requirements).join(", "),
            fact.intent.label(),
            fact.rationale
        ));
    }
    lines.push(String::new());
    lines.push(format!("Total browser scheduling facts: {}", facts.len()));
    lines.join("\n")
}

pub fn render_report(output: &RunOutput) -> String {
    let parallel_count = output
        .schedule
        .groups
        .iter()
        .filter(|group| group.execution == ExecutionMode::Parallel)
        .count();
    let serial_count = output
        .schedule
        .groups
        .iter()
        .filter(|group| group.execution == ExecutionMode::Serial)
        .count();
    let mut lines = vec![
        "# Browser E2E scheduling report".to_string(),
        String::new(),
        output.schedule.scope_warning.clone(),
        String::new(),
        format!("Facts: {}", output.facts.len()),
        format!("Parallel groups: {parallel_count}"),
        format!("Serial groups: {serial_count}"),
        String::new(),
    ];

    for group in &output.schedule.groups {
        lines.push(format!("## {} ({})", group.id, group.execution.label()));
        lines.push(String::new());
        lines.push(format!("Reason: {}", group.reason));
        lines.push(format!("Command: `{}`", group.nextest_command));
        lines.push("Tests:".to_string());
        for test in &group.tests {
            lines.push(format!("- `{test}`"));
        }
        lines.push(String::new());
    }

    lines.join("\n")
}

pub fn render_scheduled_rail_report(plan: &ScheduledRailPlan) -> String {
    let mut lines = vec![
        "# Scheduled browser UI rail plan".to_string(),
        String::new(),
        plan.scope_warning.clone(),
        String::new(),
        format!("Artifact directory: `{}`", plan.artifact_dir),
        format!("Included tests: {}", plan.coverage.included.len()),
        format!("Excluded tests: {}", plan.coverage.excluded.len()),
        format!("Groups: {}", plan.groups.len()),
        String::new(),
    ];
    for group in &plan.groups {
        lines.push(format!("## {} ({})", group.id, group.execution.label()));
        lines.push(String::new());
        lines.push(format!("Reason: {}", group.reason));
        lines.push(format!("Command: `{}`", group.command_display));
        lines.push(format!("Log: `{}`", group.log_path));
        lines.push(format!("Status: `{}`", group.status_path));
        lines.push(format!("Tests file: `{}`", group.tests_path));
        lines.push("Tests:".to_string());
        for test in &group.tests {
            lines.push(format!("- `{test}`"));
        }
        lines.push(String::new());
    }
    lines.join("\n")
}

pub fn render_scheduled_rail_coverage(plan: &ScheduledRailPlan) -> String {
    let mut lines = vec![
        "# Scheduled browser UI rail coverage".to_string(),
        String::new(),
        plan.scope_warning.clone(),
        String::new(),
        format!("Included tests: {}", plan.coverage.included.len()),
        format!("Excluded tests: {}", plan.coverage.excluded.len()),
        String::new(),
        "## Included".to_string(),
        String::new(),
    ];
    push_coverage_entries(&mut lines, &plan.coverage.included);
    lines.push("## Excluded".to_string());
    lines.push(String::new());
    push_coverage_entries(&mut lines, &plan.coverage.excluded);
    lines.join("\n")
}

fn push_coverage_entries(lines: &mut Vec<String>, entries: &[ScheduledRailCoverageEntry]) {
    if entries.is_empty() {
        lines.push("- (none)".to_string());
    } else {
        for entry in entries {
            lines.push(format!("- `{}` — {}", entry.test, entry.reason));
        }
    }
    lines.push(String::new());
}

pub fn render_diagnostics(diagnostics: &[Diagnostic]) -> String {
    diagnostics
        .iter()
        .map(|diagnostic| {
            format!(
                "{:?}|{}|{}",
                diagnostic.code, diagnostic.test, diagnostic.message
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn read_browser_test_files(repo_root: &std::path::Path) -> Result<Vec<TestFile>> {
    let directory = repo_root.join(TESTS_DIR);
    let entries = std::fs::read_dir(&directory).map_err(|source| Error::ReadDir {
        path: TESTS_DIR,
        source,
    })?;
    let mut paths = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|source| Error::ReadDir {
            path: TESTS_DIR,
            source,
        })?;
        let path = entry.path();
        if path.extension().and_then(std::ffi::OsStr::to_str) != Some(RUST_EXTENSION) {
            continue;
        }
        let Ok(relative) = path.strip_prefix(repo_root) else {
            continue;
        };
        paths.push(relative.to_string_lossy().replace('\\', "/"));
    }
    paths.sort();

    let mut files = Vec::with_capacity(paths.len());
    for path in paths {
        let text =
            std::fs::read_to_string(repo_root.join(&path)).map_err(|source| Error::ReadFile {
                path: path.clone(),
                source,
            })?;
        files.push(TestFile { path, text });
    }
    Ok(files)
}

fn discover_file_facts(file: &TestFile) -> Vec<BrowserTestFact> {
    ignored_browser_tests(file)
        .into_iter()
        .map(fact_from_ignored_test)
        .collect()
}

fn ignored_browser_tests(file: &TestFile) -> Vec<IgnoredTest> {
    let lines = file.text.lines().collect::<Vec<_>>();
    let mut tests = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if !trimmed.starts_with(IGNORE_ATTRIBUTE_PREFIX) {
            continue;
        }
        let Some(reason) = ignore_reason(trimmed) else {
            continue;
        };
        if !is_browser_or_live_reason(&reason) {
            continue;
        }
        let Some((name, function_index)) = following_test_name(&lines, index) else {
            continue;
        };
        let body = test_body_slice(&lines, function_index);
        tests.push(IgnoredTest {
            name,
            line: index.saturating_add(HUMAN_LINE_OFFSET),
            reason,
            body,
            source_path: file.path.clone(),
        });
    }
    tests
}

fn fact_from_ignored_test(test: IgnoredTest) -> BrowserTestFact {
    let isolation = isolation_mode(&test);
    let requirements = requirements_for(&test, isolation);
    let intent = scheduling_intent(isolation, &requirements);
    let rationale = rationale_for(isolation, &requirements, intent);
    BrowserTestFact {
        name: test.name,
        source_path: test.source_path,
        line: test.line,
        ignore_reason: test.reason,
        isolation,
        requirements,
        intent,
        rationale: rationale.to_string(),
    }
}

fn ignore_reason(trimmed: &str) -> Option<String> {
    if !trimmed.starts_with(IGNORE_REASON_NEEDLE) {
        return None;
    }
    quoted_string(trimmed)
}

fn quoted_string(text: &str) -> Option<String> {
    let start = text.find('"')?.checked_add(HUMAN_LINE_OFFSET)?;
    let rest = text.get(start..)?;
    let end = rest.find('"')?;
    Some(rest.get(..end)?.to_string())
}

fn is_browser_or_live_reason(reason: &str) -> bool {
    let lower = reason.to_ascii_lowercase();
    lower.contains(BROWSER_REASON_TOKEN)
        || lower.contains(LIVE_REASON_TOKEN)
        || lower.contains(HOST_OWNED_REASON_TOKEN)
        || lower.contains(POSTGRES_REASON_TOKEN)
        || lower.contains(S3_REASON_TOKEN)
        || lower.contains(HTTP_REASON_TOKEN)
}

fn following_test_name(lines: &[&str], ignore_index: usize) -> Option<(String, usize)> {
    let start = ignore_index.checked_add(HUMAN_LINE_OFFSET)?;
    for (offset, line) in lines
        .iter()
        .enumerate()
        .skip(start)
        .take(MAX_TEST_NAME_LOOKAHEAD_LINES)
    {
        if let Some(name) = function_name(line.trim()) {
            return Some((name, offset));
        }
    }
    None
}

fn function_name(line: &str) -> Option<String> {
    let needle = if line.contains(ASYNC_FUNCTION_NEEDLE) {
        ASYNC_FUNCTION_NEEDLE
    } else {
        FUNCTION_NEEDLE
    };
    let function_index = line.find(needle)?;
    let name_start = function_index.checked_add(needle.len())?;
    let rest = line.get(name_start..)?;
    let name = rest
        .chars()
        .take_while(|character| character.is_ascii_alphanumeric() || *character == '_')
        .collect::<String>();
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}

fn test_body_slice(lines: &[&str], function_index: usize) -> String {
    let end = next_test_attribute_index(lines, function_index).unwrap_or(lines.len());
    let start = function_index.min(end);
    lines[start..end].join("\n")
}

fn next_test_attribute_index(lines: &[&str], function_index: usize) -> Option<usize> {
    let start = function_index.checked_add(HUMAN_LINE_OFFSET)?;
    for (index, line) in lines.iter().enumerate().skip(start) {
        let trimmed = line.trim();
        if trimmed == TEST_ATTRIBUTE || trimmed == TOKIO_TEST_ATTRIBUTE {
            return Some(index);
        }
    }
    None
}

fn isolation_mode(test: &IgnoredTest) -> IsolationMode {
    let lower_reason = test.reason.to_ascii_lowercase();
    if lower_reason.contains(LIVE_REASON_TOKEN) && !lower_reason.contains("app") {
        return IsolationMode::LiveDefaultOff;
    }
    if lower_reason.contains(HOST_OWNED_REASON_TOKEN)
        || lower_reason.contains(POSTGRES_REASON_TOKEN)
        || lower_reason.contains(S3_REASON_TOKEN)
        || lower_reason.contains(HTTP_REASON_TOKEN)
    {
        return IsolationMode::LiveDefaultOff;
    }
    if test.body.contains(SEEDED_STORAGE_TOKEN) {
        return IsolationMode::SeededStorage;
    }
    if test.body.contains(FRESH_STORAGE_TOKEN) {
        return IsolationMode::FreshStorage;
    }
    if test.body.contains(RESET_APP_STATE_TOKEN) {
        return IsolationMode::ResetAppState;
    }
    if test.body.contains(FRESH_TAB_TOKEN) {
        return IsolationMode::FreshTab;
    }
    if uses_shared_session(&test.body) {
        return shared_session_mode(&test.body);
    }
    IsolationMode::Missing
}

fn uses_shared_session(body: &str) -> bool {
    body.contains(SHARED_SESSION_TOKEN) || body.contains(SHARED_SESSION_HELPER_TOKEN)
}

fn shared_session_mode(body: &str) -> IsolationMode {
    if body.contains(PRESS_KEY_TOKEN) || body.contains(DRIVER_MUTATION_TOKEN) {
        IsolationMode::SharedSessionBrowserGlobal
    } else {
        IsolationMode::SharedSessionReadOnly
    }
}

fn requirements_for(test: &IgnoredTest, isolation: IsolationMode) -> Vec<IsolationRequirement> {
    let mut requirements = Vec::new();
    push_isolation_requirements(isolation, &mut requirements);
    if is_visual_test(test) {
        push_unique(&mut requirements, IsolationRequirement::VisualBaseline);
    }
    if uses_file_picker(test) {
        push_unique(&mut requirements, IsolationRequirement::FilePicker);
    }
    if is_storage_sensitive(test) {
        push_unique(&mut requirements, IsolationRequirement::StorageMutation);
    }
    requirements.sort();
    requirements
}

fn push_isolation_requirements(
    isolation: IsolationMode,
    requirements: &mut Vec<IsolationRequirement>,
) {
    match isolation {
        IsolationMode::SharedSessionReadOnly => {
            push_unique(requirements, IsolationRequirement::ReadOnlySharedSession);
        }
        IsolationMode::SharedSessionBrowserGlobal => {
            push_unique(requirements, IsolationRequirement::BrowserGlobalState);
        }
        IsolationMode::FreshTab => {
            push_unique(requirements, IsolationRequirement::FreshTab);
        }
        IsolationMode::FreshStorage => {
            push_unique(requirements, IsolationRequirement::FreshTab);
            push_unique(requirements, IsolationRequirement::StorageMutation);
        }
        IsolationMode::SeededStorage => {
            push_unique(requirements, IsolationRequirement::FreshTab);
            push_unique(requirements, IsolationRequirement::StorageMutation);
            push_unique(requirements, IsolationRequirement::SeededOrigin);
        }
        IsolationMode::ResetAppState => {
            push_unique(requirements, IsolationRequirement::AppReset);
            push_unique(requirements, IsolationRequirement::BrowserGlobalState);
        }
        IsolationMode::LiveDefaultOff => {
            push_unique(requirements, IsolationRequirement::LiveConnector);
        }
        IsolationMode::Missing => {}
    }
}

fn push_unique(requirements: &mut Vec<IsolationRequirement>, requirement: IsolationRequirement) {
    if !requirements.contains(&requirement) {
        requirements.push(requirement);
    }
}

fn is_visual_test(test: &IgnoredTest) -> bool {
    test.name.starts_with(VISUAL_TEST_PREFIX) || test.source_path.contains("visual_regression")
}

fn uses_file_picker(test: &IgnoredTest) -> bool {
    test.body.contains(FILE_PICKER_INPUT_TOKEN)
        || test.body.contains(FILE_UPLOAD_TOKEN)
        || test.name.contains("file_import")
}

fn is_storage_sensitive(test: &IgnoredTest) -> bool {
    test.body.contains(LOCAL_STORAGE_TOKEN)
        || test.body.contains(BROWSER_PROJECT_TOKEN)
        || test.name.contains(SAVE_PIPELINE_TOKEN)
        || test.name.contains(LOAD_PIPELINE_TOKEN)
        || test.name.contains(EXPORT_PIPELINE_TOKEN)
}

fn scheduling_intent(
    isolation: IsolationMode,
    requirements: &[IsolationRequirement],
) -> SchedulingIntent {
    if isolation == IsolationMode::Missing {
        return SchedulingIntent::MissingMetadata;
    }
    if requirements.contains(&IsolationRequirement::VisualBaseline)
        || requirements.contains(&IsolationRequirement::FilePicker)
        || requirements.contains(&IsolationRequirement::StorageMutation)
        || requirements.contains(&IsolationRequirement::LiveConnector)
        || requirements.contains(&IsolationRequirement::BrowserGlobalState)
        || requirements.contains(&IsolationRequirement::AppReset)
    {
        return SchedulingIntent::ConservativeSerial;
    }
    SchedulingIntent::CandidateParallel
}

fn rationale_for(
    isolation: IsolationMode,
    requirements: &[IsolationRequirement],
    intent: SchedulingIntent,
) -> &'static str {
    if intent == SchedulingIntent::MissingMetadata {
        return "missing browser isolation metadata";
    }
    if requirements.contains(&IsolationRequirement::VisualBaseline) {
        return "visual baseline capture remains serial";
    }
    if requirements.contains(&IsolationRequirement::FilePicker) {
        return "file picker and upload state remain serial";
    }
    if requirements.contains(&IsolationRequirement::LiveConnector) {
        return "live/default-off prerequisite remains serial";
    }
    if isolation == IsolationMode::SeededStorage {
        return "seeded storage uses a loopback origin but storage seeding remains serial";
    }
    if requirements.contains(&IsolationRequirement::StorageMutation) {
        return "shared-origin storage mutation remains serial";
    }
    if requirements.contains(&IsolationRequirement::AppReset) {
        return "debug app reset hooks remain serial";
    }
    if requirements.contains(&IsolationRequirement::BrowserGlobalState) {
        return "shared tab or browser-global input remains serial";
    }
    "facts are read-only or fresh-tab isolated enough for advisory parallel grouping"
}

fn validate_facts(facts: &[BrowserTestFact]) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for fact in facts {
        if fact.intent == SchedulingIntent::MissingMetadata
            || fact.isolation == IsolationMode::Missing
        {
            diagnostics.push(Diagnostic {
                code: DiagnosticCode::MissingMetadata,
                test: fact.name.clone(),
                message: "browser test is ignored but has no schedulable isolation fact"
                    .to_string(),
            });
            continue;
        }
        if fact.intent != SchedulingIntent::CandidateParallel {
            continue;
        }
        diagnostics.extend(parallel_candidate_diagnostics(fact));
    }
    diagnostics
}

fn parallel_candidate_diagnostics(fact: &BrowserTestFact) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    push_parallel_diagnostic(
        fact,
        IsolationRequirement::StorageMutation,
        DiagnosticCode::ParallelStorageMutation,
        "storage-mutating tests cannot be marked parallel-safe",
        &mut diagnostics,
    );
    push_parallel_diagnostic(
        fact,
        IsolationRequirement::VisualBaseline,
        DiagnosticCode::ParallelVisualBaseline,
        "visual baseline tests cannot be marked parallel-safe",
        &mut diagnostics,
    );
    push_parallel_diagnostic(
        fact,
        IsolationRequirement::FilePicker,
        DiagnosticCode::ParallelFilePicker,
        "file-picker tests cannot be marked parallel-safe",
        &mut diagnostics,
    );
    push_parallel_diagnostic(
        fact,
        IsolationRequirement::LiveConnector,
        DiagnosticCode::ParallelLiveConnector,
        "live/default-off tests cannot be marked parallel-safe",
        &mut diagnostics,
    );
    push_parallel_diagnostic(
        fact,
        IsolationRequirement::BrowserGlobalState,
        DiagnosticCode::ParallelBrowserGlobalState,
        "browser-global tests cannot be marked parallel-safe",
        &mut diagnostics,
    );
    diagnostics
}

fn push_parallel_diagnostic(
    fact: &BrowserTestFact,
    requirement: IsolationRequirement,
    code: DiagnosticCode,
    message: &'static str,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if fact.has_requirement(requirement) {
        diagnostics.push(Diagnostic {
            code,
            test: fact.name.clone(),
            message: message.to_string(),
        });
    }
}

fn group_policy(fact: &BrowserTestFact) -> GroupPolicy {
    if fact.has_requirement(IsolationRequirement::VisualBaseline) {
        return GroupPolicy {
            id: "serial-visual-baseline",
            execution: ExecutionMode::Serial,
            reason: "visual screenshots and baselines are serialized",
        };
    }
    if fact.has_requirement(IsolationRequirement::FilePicker) {
        return GroupPolicy {
            id: "serial-file-picker",
            execution: ExecutionMode::Serial,
            reason: "file picker and upload state are serialized",
        };
    }
    if fact.has_requirement(IsolationRequirement::LiveConnector) {
        return GroupPolicy {
            id: "serial-live-default-off",
            execution: ExecutionMode::Serial,
            reason: "live connectors stay default-off and serial",
        };
    }
    if fact.isolation == IsolationMode::SeededStorage {
        return GroupPolicy {
            id: "serial-isolated-origin-seeding",
            execution: ExecutionMode::Serial,
            reason: "seeded loopback origin isolates from localhost but still mutates storage",
        };
    }
    if fact.has_requirement(IsolationRequirement::StorageMutation) {
        return GroupPolicy {
            id: "serial-storage-shared-origin",
            execution: ExecutionMode::Serial,
            reason: "shared-origin storage mutations cannot overlap",
        };
    }
    if fact.has_requirement(IsolationRequirement::AppReset) {
        return GroupPolicy {
            id: "serial-reset-required",
            execution: ExecutionMode::Serial,
            reason: "debug reset hooks mutate app-global state",
        };
    }
    if fact.has_requirement(IsolationRequirement::BrowserGlobalState) {
        return GroupPolicy {
            id: "serial-browser-global",
            execution: ExecutionMode::Serial,
            reason: "shared tab or browser-global input cannot overlap",
        };
    }
    if fact.has_requirement(IsolationRequirement::ReadOnlySharedSession) {
        return GroupPolicy {
            id: "parallel-shared-readonly",
            execution: ExecutionMode::Parallel,
            reason: "shared-session tests only read DOM/text state",
        };
    }
    GroupPolicy {
        id: "parallel-fresh-tab",
        execution: ExecutionMode::Parallel,
        reason:
            "fresh-tab tests avoid storage, visual, file-picker, live, and browser-global facts",
    }
}

fn push_group_entry(
    entries: &mut Vec<(GroupPolicy, Vec<String>)>,
    policy: GroupPolicy,
    test_name: String,
) {
    for (existing, tests) in entries.iter_mut() {
        if existing.id == policy.id {
            tests.push(test_name);
            return;
        }
    }
    entries.push((policy, vec![test_name]));
}

fn nextest_command(execution: ExecutionMode, tests: &[String]) -> String {
    let filter = filter_expression(tests);
    format!(
        "{FILTER_COMMAND_PREFIX}{filter}{suffix}",
        suffix = execution.command_suffix()
    )
}

fn nextest_command_args(execution: ExecutionMode, tests: &[String]) -> Vec<String> {
    let mut args = vec![
        CARGO_COMMAND.to_string(),
        NEXTEST_COMMAND.to_string(),
        RUN_COMMAND.to_string(),
        PACKAGE_FLAG.to_string(),
        TEST_HARNESS_PACKAGE.to_string(),
        FILTER_FLAG.to_string(),
        filter_expression(tests),
        RUN_IGNORED_FLAG.to_string(),
        RUN_IGNORED_ALL.to_string(),
    ];
    if execution == ExecutionMode::Serial {
        args.push(TEST_THREADS_FLAG.to_string());
        args.push(ONE_TEST_THREAD.to_string());
    }
    args.push(NO_FAIL_FAST_FLAG.to_string());
    args
}

fn filter_expression(tests: &[String]) -> String {
    tests
        .iter()
        .map(|test| format!("test({test})"))
        .collect::<Vec<_>>()
        .join(" | ")
}

fn requirement_labels(requirements: &[IsolationRequirement]) -> Vec<&'static str> {
    requirements
        .iter()
        .map(|requirement| requirement.label())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE_PATH: &str = "seaglass-test-harness/tests/fixture.rs";
    const FIXTURE_IGNORE: &str = "requires OMP Eval browser rail";
    const FACT_LINE: usize = 1;
    const EXPECTED_TEST_FUNCTION_TOKENS: usize = 2;

    #[test]
    fn discovers_read_only_shared_session_facts() {
        let files = [file(
            r#"
#[test]
#[ignore = "requires OMP Eval browser rail"]
fn smoke_text() {
    run_async_test(async {
        let session = ok_or_return!(SharedSession::get().await, "shared session");
        ok_or_return!(session.assert_text_contains("customer_id").await, "text");
    });
}
"#,
        )];

        let facts = discover_facts(&files);

        assert_eq!(facts.len(), HUMAN_LINE_OFFSET);
        assert_eq!(facts[0].name, "smoke_text");
        assert_eq!(facts[0].isolation, IsolationMode::SharedSessionReadOnly);
        assert_eq!(facts[0].intent, SchedulingIntent::CandidateParallel);
        assert!(facts[0].has_requirement(IsolationRequirement::ReadOnlySharedSession));
    }

    #[test]
    fn groups_read_only_shared_and_fresh_tab_tests_in_parallel() {
        let facts = vec![
            fact(
                "smoke_text",
                IsolationMode::SharedSessionReadOnly,
                vec![IsolationRequirement::ReadOnlySharedSession],
                SchedulingIntent::CandidateParallel,
            ),
            fact(
                "interaction_add_node",
                IsolationMode::FreshTab,
                vec![IsolationRequirement::FreshTab],
                SchedulingIntent::CandidateParallel,
            ),
        ];

        let schedule = build_schedule(&facts).expect("safe facts schedule");

        assert_eq!(schedule.groups.len(), EXPECTED_TEST_FUNCTION_TOKENS);
        assert!(schedule.groups.iter().any(|group| {
            group.id == "parallel-shared-readonly" && group.execution == ExecutionMode::Parallel
        }));
        assert!(schedule.groups.iter().any(|group| {
            group.id == "parallel-fresh-tab" && group.execution == ExecutionMode::Parallel
        }));
    }

    #[test]
    fn keeps_visual_and_file_picker_tests_serial() {
        let facts = vec![
            fact(
                "visual_pipeline_editor",
                IsolationMode::FreshStorage,
                vec![
                    IsolationRequirement::FreshTab,
                    IsolationRequirement::StorageMutation,
                    IsolationRequirement::VisualBaseline,
                ],
                SchedulingIntent::ConservativeSerial,
            ),
            fact(
                "interaction_file_import",
                IsolationMode::FreshStorage,
                vec![
                    IsolationRequirement::FreshTab,
                    IsolationRequirement::StorageMutation,
                    IsolationRequirement::FilePicker,
                ],
                SchedulingIntent::ConservativeSerial,
            ),
        ];

        let schedule = build_schedule(&facts).expect("serial facts schedule");

        assert!(schedule.groups.iter().any(|group| {
            group.id == "serial-visual-baseline" && group.execution == ExecutionMode::Serial
        }));
        assert!(schedule.groups.iter().any(|group| {
            group.id == "serial-file-picker" && group.execution == ExecutionMode::Serial
        }));
    }

    #[test]
    fn rejects_missing_metadata() {
        let facts = vec![fact(
            "interaction_unknown",
            IsolationMode::Missing,
            Vec::new(),
            SchedulingIntent::MissingMetadata,
        )];

        let diagnostics = build_schedule(&facts).expect_err("missing metadata fails closed");

        assert_eq!(diagnostics.len(), HUMAN_LINE_OFFSET);
        assert_eq!(diagnostics[0].code, DiagnosticCode::MissingMetadata);
    }

    #[test]
    fn rejects_parallel_storage_candidate() {
        let facts = vec![fact(
            "interaction_save_pipeline",
            IsolationMode::FreshTab,
            vec![
                IsolationRequirement::FreshTab,
                IsolationRequirement::StorageMutation,
            ],
            SchedulingIntent::CandidateParallel,
        )];

        let diagnostics = build_schedule(&facts).expect_err("storage candidate fails closed");

        assert_eq!(diagnostics[0].code, DiagnosticCode::ParallelStorageMutation);
    }

    #[test]
    fn rejects_parallel_visual_candidate() {
        let facts = vec![fact(
            "visual_flow_view",
            IsolationMode::FreshStorage,
            vec![IsolationRequirement::VisualBaseline],
            SchedulingIntent::CandidateParallel,
        )];

        let diagnostics = build_schedule(&facts).expect_err("visual candidate fails closed");

        assert_eq!(diagnostics[0].code, DiagnosticCode::ParallelVisualBaseline);
    }

    #[test]
    fn rejects_parallel_file_picker_candidate() {
        let facts = vec![fact(
            "interaction_file_import",
            IsolationMode::FreshStorage,
            vec![IsolationRequirement::FilePicker],
            SchedulingIntent::CandidateParallel,
        )];

        let diagnostics = build_schedule(&facts).expect_err("file candidate fails closed");

        assert_eq!(diagnostics[0].code, DiagnosticCode::ParallelFilePicker);
    }

    #[test]
    fn rejects_parallel_live_candidate() {
        let facts = vec![fact(
            "live_s3_smoke",
            IsolationMode::LiveDefaultOff,
            vec![IsolationRequirement::LiveConnector],
            SchedulingIntent::CandidateParallel,
        )];

        let diagnostics = build_schedule(&facts).expect_err("live candidate fails closed");

        assert_eq!(diagnostics[0].code, DiagnosticCode::ParallelLiveConnector);
    }

    #[test]
    fn renders_scope_warning_without_default_claim() {
        let facts = vec![fact(
            "interaction_add_node",
            IsolationMode::FreshTab,
            vec![IsolationRequirement::FreshTab],
            SchedulingIntent::CandidateParallel,
        )];
        let schedule = build_schedule(&facts).expect("schedule");
        let output = RunOutput { facts, schedule };

        let report = render_report(&output);

        assert!(report.contains("Advisory browser scheduling metadata only"));
        assert!(!report.contains("full ignored browser harness readiness"));
    }

    #[test]
    fn materializes_scheduled_rail_groups_with_logs_and_commands() {
        let facts = vec![
            fact(
                "interaction_add_node",
                IsolationMode::FreshTab,
                vec![IsolationRequirement::FreshTab],
                SchedulingIntent::CandidateParallel,
            ),
            fact(
                "interaction_save_pipeline",
                IsolationMode::FreshStorage,
                vec![
                    IsolationRequirement::FreshTab,
                    IsolationRequirement::StorageMutation,
                ],
                SchedulingIntent::ConservativeSerial,
            ),
        ];
        let plan = build_scheduled_rail_plan(
            &facts,
            ScheduledRailOptions {
                artifact_dir: "target/scheduled-fixture".to_string(),
                ..Default::default()
            },
        )
        .expect("scheduled rail plan");

        assert_eq!(plan.coverage.included.len(), EXPECTED_TEST_FUNCTION_TOKENS);
        assert!(plan.coverage.excluded.is_empty());
        assert!(plan.groups.iter().any(|group| {
            group.id == "parallel-fresh-tab"
                && group.execution == ExecutionMode::Parallel
                && group.log_path.contains("target/scheduled-fixture/groups")
                && group.command.iter().any(|arg| arg == NO_FAIL_FAST_FLAG)
        }));
        assert!(plan.groups.iter().any(|group| {
            group.id == "serial-storage-shared-origin"
                && group.execution == ExecutionMode::Serial
                && group.command.iter().any(|arg| arg == TEST_THREADS_FLAG)
        }));
    }

    #[test]
    fn scheduled_rail_coverage_excludes_live_when_not_enabled() {
        let facts = vec![
            fact(
                "interaction_add_node",
                IsolationMode::FreshTab,
                vec![IsolationRequirement::FreshTab],
                SchedulingIntent::CandidateParallel,
            ),
            fact(
                "live_s3_smoke",
                IsolationMode::LiveDefaultOff,
                vec![IsolationRequirement::LiveConnector],
                SchedulingIntent::ConservativeSerial,
            ),
        ];
        let plan = build_scheduled_rail_plan(&facts, ScheduledRailOptions::default())
            .expect("scheduled rail plan");
        let coverage = render_scheduled_rail_coverage(&plan);

        assert_eq!(plan.coverage.included.len(), HUMAN_LINE_OFFSET);
        assert_eq!(plan.coverage.excluded.len(), HUMAN_LINE_OFFSET);
        assert!(coverage.contains(LIVE_EXCLUSION_REASON));
        assert!(!plan
            .groups
            .iter()
            .any(|group| group.tests.iter().any(|test| test == "live_s3_smoke")));
    }

    #[test]
    fn scheduled_rail_rejects_unsafe_parallel_group_mix() {
        let facts = vec![fact(
            "interaction_save_pipeline",
            IsolationMode::FreshStorage,
            vec![
                IsolationRequirement::FreshTab,
                IsolationRequirement::StorageMutation,
            ],
            SchedulingIntent::ConservativeSerial,
        )];
        let groups = vec![ScheduleGroup {
            id: "parallel-fixture".to_string(),
            execution: ExecutionMode::Parallel,
            reason: "fixture".to_string(),
            nextest_command: "cargo nextest".to_string(),
            tests: vec!["interaction_save_pipeline".to_string()],
        }];

        let diagnostics = validate_scheduled_groups(&groups, &facts);

        assert_eq!(diagnostics.len(), HUMAN_LINE_OFFSET);
        assert_eq!(diagnostics[0].code, DiagnosticCode::UnsafeGroupMix);
    }

    #[test]
    fn scheduled_rail_rejects_duplicate_and_stale_facts() {
        let facts = vec![
            fact(
                "interaction_add_node",
                IsolationMode::FreshTab,
                vec![IsolationRequirement::FreshTab],
                SchedulingIntent::CandidateParallel,
            ),
            fact(
                "interaction_add_node",
                IsolationMode::FreshTab,
                vec![IsolationRequirement::FreshTab],
                SchedulingIntent::CandidateParallel,
            ),
        ];
        let diagnostics = build_scheduled_rail_plan(
            &facts,
            ScheduledRailOptions {
                expected_tests: vec!["stale_removed_test".to_string()],
                ..Default::default()
            },
        )
        .expect_err("invalid scheduled rail plan");

        assert!(diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == DiagnosticCode::DuplicateTest));
        assert!(diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == DiagnosticCode::StaleScheduleEntry));
    }

    fn file(text: &str) -> TestFile {
        TestFile {
            path: FIXTURE_PATH.to_string(),
            text: text.to_string(),
        }
    }

    fn fact(
        name: &str,
        isolation: IsolationMode,
        requirements: Vec<IsolationRequirement>,
        intent: SchedulingIntent,
    ) -> BrowserTestFact {
        BrowserTestFact {
            name: name.to_string(),
            source_path: FIXTURE_PATH.to_string(),
            line: FACT_LINE,
            ignore_reason: FIXTURE_IGNORE.to_string(),
            isolation,
            requirements,
            intent,
            rationale: "fixture".to_string(),
        }
    }
}
