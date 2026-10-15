const ALLOWLIST_STALE_LINE: usize = 0;
const DIRECT_SLEEP_SUGGESTION: &str = "prefer wait_for_text, wait_for_test_id, wait_for_app_idle, poll_until_js, or an explicit allow-listed shell wait";
const MALFORMED_POLICY_MESSAGE: &str = "malformed allow-list policy";
const RAW_TIMEOUT_SUGGESTION: &str =
    "prefer seaglass_test_harness::wait_profiles::* or a condition helper owned by the harness";
const SETTLE_SUGGESTION: &str = "replace deprecated settle(...) with an observable condition wait such as wait_for_text, wait_for_selector, or wait_for_no_panic";
pub const USAGE: &str = "usage: check-test-harness-waits [--root PATH]";

const SCAN_PATHS: &[&str] = &[
    "seaglass-test-harness/src/runner.rs",
    "seaglass-test-harness/src/runner/part01.rs",
    "seaglass-test-harness/src/runner/part02.rs",
    "seaglass-test-harness/src/runner/part03.rs",
    "seaglass-test-harness/src/runner/part04.rs",
    "seaglass-test-harness/src/settings.rs",
    "seaglass-test-harness/src/drivers/omp.rs",
    "seaglass-test-harness/src/drivers/omp/part01.rs",
    "seaglass-test-harness/src/drivers/omp/part02.rs",
    "seaglass-test-harness/src/drivers/omp/part03.rs",
    "seaglass-test-harness/src/drivers/wire.rs",
    "seaglass-test-harness/src/runtime.rs",
    "seaglass-test-harness/src/runtime/part01.rs",
    "seaglass-test-harness/src/runtime/part02.rs",
    "seaglass-test-harness/src/runtime/part03.rs",
    "seaglass-test-harness/src/runtime/part04.rs",
    "seaglass-test-harness/src/runtime/part05.rs",
    "seaglass-test-harness/src/runtime/part06.rs",
    "seaglass-test-harness/src/runtime/part07.rs",
    "seaglass-test-harness/src/runtime/part08.rs",
    "seaglass-test-harness/src/runtime/part09.rs",
    "seaglass-test-harness/src/runtime/part10.rs",
    "seaglass-test-harness/src/runtime/part11.rs",
    "seaglass-test-harness/src/runtime/part12.rs",
    "seaglass-test-harness/src/runtime/part13.rs",
    "seaglass-test-harness/src/loops.rs",
    "seaglass-test-harness/src/collaboration.rs",
    "seaglass-test-harness/src/collaboration/part01.rs",
    "seaglass-test-harness/src/collaboration/part02.rs",
    "seaglass-test-harness/src/workflow.rs",
    "seaglass-test-harness/src/workflow/part01.rs",
    "seaglass-test-harness/src/workflow/part02.rs",
    "seaglass-test-harness/src/workflow/part03.rs",
    "seaglass-test-harness/src/workflow/part04.rs",
    "seaglass-test-harness/src/workflow/part05.rs",
    "seaglass-test-harness/src/delays.rs",
    "seaglass-test-harness/tests/interactionfile.rs",
    "seaglass-test-harness/tests/interactionpipeline.rs",
];

const ALLOW_RULES: &[(&str, &str, &str, &str, &str)] = &[
    (
        "seaglass-test-harness/src/runtime/part08.rs",
        "tokio::time::sleep(sleep_for).await;",
        "seaglass-test-harness",
        "owned central condition-wait polling shell",
        "harness polling shell for condition waits",
    ),
    (
        "seaglass-test-harness/src/runtime/part13.rs",
        "tokio::time::sleep(duration).await;",
        "seaglass-test-harness",
        "deprecated settle helper definition; guard still rejects settle callers",
        "deprecated settle helper definition",
    ),
    (
        "seaglass-test-harness/src/loops.rs",
        "Duration::from_millis(250)",
        "seaglass-test-harness",
        "central polling interval profile",
        "central polling interval profile",
    ),
    (
        "seaglass-test-harness/src/loops.rs",
        "tokio::time::sleep(poll_interval).await;",
        "seaglass-test-harness",
        "central polling helper shell",
        "central polling helper shell",
    ),
    (
        "seaglass-test-harness/src/runtime/part09.rs",
        "tokio::time::sleep(sleep_for).await;",
        "seaglass-test-harness",
        "owned central condition-wait polling shell",
        "harness polling shell for condition waits",
    ),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub root: std::path::PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFile {
    pub path: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaitGuardPolicy {
    pub scan_paths: Vec<String>,
    pub allow_rules: Vec<AllowRule>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllowRule {
    pub path: String,
    pub marker: String,
    pub owner: String,
    pub follow_up: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub scanned_files: usize,
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub path: String,
    pub line: usize,
    pub kind: FindingKind,
    pub source: String,
    pub suggestion: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindingKind {
    DeprecatedSettleCall,
    DirectSleep,
    RawTimeoutLiteral,
    StaleAllowRule,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Help(&'static str),
    #[error("{message}: entry {index} {field} is empty")]
    InvalidPolicy {
        message: &'static str,
        index: usize,
        field: &'static str,
    },
    #[error("failed to read {path}: {source}")]
    ReadFile {
        path: String,
        source: std::io::Error,
    },
    #[error("unknown argument {0}")]
    UnknownArgument(String),
    #[error("missing value for {0}")]
    MissingValue(&'static str),
}

pub type Result<T> = std::result::Result<T, Error>;

impl Report {
    pub fn gate_pass(&self) -> bool {
        self.diagnostics.is_empty()
    }

    pub fn render(&self) -> String {
        if self.gate_pass() {
            return format!(
                "wait guard passed\nscanned_files={}\nunreviewed_waits=0\n",
                self.scanned_files
            );
        }

        let mut rendered = format!(
            "wait guard failed\nscanned_files={}\nunreviewed_waits={}\n",
            self.scanned_files,
            self.diagnostics.len()
        );
        for diagnostic in &self.diagnostics {
            let location = if diagnostic.line == ALLOWLIST_STALE_LINE {
                diagnostic.path.clone()
            } else {
                format!("{}:{}", diagnostic.path, diagnostic.line)
            };
            rendered.push_str(&format!(
                "{}: {}: {}\n  source: {}\n  consider: {}\n",
                location,
                diagnostic.kind.label(),
                diagnostic.kind.reason(),
                diagnostic.source,
                diagnostic.suggestion
            ));
        }
        rendered
    }
}

impl FindingKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::DeprecatedSettleCall => "deprecated-settle-call",
            Self::DirectSleep => "direct-sleep",
            Self::RawTimeoutLiteral => "raw-timeout-literal",
            Self::StaleAllowRule => "stale-allow-rule",
        }
    }

    pub fn reason(self) -> &'static str {
        match self {
            Self::DeprecatedSettleCall => "deprecated settle(...) bypasses observable waits",
            Self::DirectSleep => "direct sleep is not an observable browser condition",
            Self::RawTimeoutLiteral => "timeout literal is not a named wait profile",
            Self::StaleAllowRule => "allow-listed wait token no longer matches scanned source",
        }
    }
}

pub fn parse_args(args: &[String], default_root: std::path::PathBuf) -> Result<Request> {
    let mut root = default_root;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--help" | "-h" => return Err(Error::Help(USAGE)),
            "--root" => {
                index = index.saturating_add(1);
                let value = args.get(index).ok_or(Error::MissingValue("--root"))?;
                root = std::path::PathBuf::from(value);
            }
            value => return Err(Error::UnknownArgument(value.to_owned())),
        }
        index = index.saturating_add(1);
    }

    Ok(Request { root })
}

pub fn run_request(request: &Request) -> Result<Report> {
    let policy = default_policy();
    let sources = load_sources(&request.root, &policy.scan_paths)?;
    analyze_sources(&sources, &policy)
}

pub fn default_policy() -> WaitGuardPolicy {
    WaitGuardPolicy {
        scan_paths: SCAN_PATHS.iter().map(|path| (*path).to_owned()).collect(),
        allow_rules: ALLOW_RULES
            .iter()
            .map(|(path, marker, owner, follow_up, reason)| AllowRule {
                path: (*path).to_owned(),
                marker: (*marker).to_owned(),
                owner: (*owner).to_owned(),
                follow_up: (*follow_up).to_owned(),
                reason: (*reason).to_owned(),
            })
            .collect(),
    }
}

pub fn analyze_sources(files: &[SourceFile], policy: &WaitGuardPolicy) -> Result<Report> {
    validate_policy(policy)?;
    let mut diagnostics = Vec::new();
    for file in files {
        diagnostics.extend(scan_source(file, policy));
    }
    diagnostics.extend(stale_allow_rule_diagnostics(files, policy));

    Ok(Report {
        scanned_files: files.len(),
        diagnostics,
    })
}

fn load_sources(root: &std::path::Path, paths: &[String]) -> Result<Vec<SourceFile>> {
    let mut files = Vec::with_capacity(paths.len());
    for path in paths {
        let full_path = root.join(path);
        let text = std::fs::read_to_string(&full_path).map_err(|source| Error::ReadFile {
            path: path.clone(),
            source,
        })?;
        files.push(SourceFile {
            path: path.clone(),
            text,
        });
    }
    Ok(files)
}

fn validate_policy(policy: &WaitGuardPolicy) -> Result<()> {
    for (index, rule) in policy.allow_rules.iter().enumerate() {
        if rule.path.trim().is_empty() {
            return Err(Error::InvalidPolicy {
                message: MALFORMED_POLICY_MESSAGE,
                index,
                field: "path",
            });
        }
        if rule.marker.trim().is_empty() {
            return Err(Error::InvalidPolicy {
                message: MALFORMED_POLICY_MESSAGE,
                index,
                field: "marker",
            });
        }
        if rule.owner.trim().is_empty() {
            return Err(Error::InvalidPolicy {
                message: MALFORMED_POLICY_MESSAGE,
                index,
                field: "owner",
            });
        }
        if rule.follow_up.trim().is_empty() {
            return Err(Error::InvalidPolicy {
                message: MALFORMED_POLICY_MESSAGE,
                index,
                field: "follow_up",
            });
        }
        if rule.reason.trim().is_empty() {
            return Err(Error::InvalidPolicy {
                message: MALFORMED_POLICY_MESSAGE,
                index,
                field: "reason",
            });
        }
    }
    Ok(())
}

fn scan_source(file: &SourceFile, policy: &WaitGuardPolicy) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for (offset, line) in file.text.lines().enumerate() {
        let source = strip_line_comment(line).trim();
        if source.is_empty() {
            continue;
        }
        for kind in line_findings(source) {
            if is_allowed(&file.path, source, policy) {
                continue;
            }
            diagnostics.push(Diagnostic {
                path: file.path.clone(),
                line: offset.saturating_add(1),
                kind,
                source: source.to_owned(),
                suggestion: suggestion_for(kind),
            });
        }
    }
    diagnostics
}

fn line_findings(line: &str) -> Vec<FindingKind> {
    let mut findings = Vec::new();
    if line.contains(".settle(") {
        findings.push(FindingKind::DeprecatedSettleCall);
    }
    if line.contains("tokio::time::sleep(") || line.contains("std::thread::sleep(") {
        findings.push(FindingKind::DirectSleep);
    }
    if has_raw_duration_literal(line) {
        findings.push(FindingKind::RawTimeoutLiteral);
    }
    findings
}

fn has_raw_duration_literal(line: &str) -> bool {
    has_literal_after_call(line, "Duration::from_secs(")
        || has_literal_after_call(line, "Duration::from_millis(")
        || has_literal_after_call(line, "std::time::Duration::from_secs(")
        || has_literal_after_call(line, "std::time::Duration::from_millis(")
}

fn has_literal_after_call(line: &str, call: &str) -> bool {
    let mut remainder = line;
    while let Some(position) = remainder.find(call) {
        let after_call = &remainder[position.saturating_add(call.len())..];
        if starts_with_numeric_literal(after_call) {
            return true;
        }
        remainder = after_call;
    }
    false
}

fn starts_with_numeric_literal(text: &str) -> bool {
    text.trim_start()
        .chars()
        .next()
        .map(|character| character.is_ascii_digit())
        .unwrap_or(false)
}

fn stale_allow_rule_diagnostics(files: &[SourceFile], policy: &WaitGuardPolicy) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for rule in &policy.allow_rules {
        if allow_rule_matches_finding(files, rule) {
            continue;
        }
        diagnostics.push(Diagnostic {
            path: rule.path.clone(),
            line: ALLOWLIST_STALE_LINE,
            kind: FindingKind::StaleAllowRule,
            source: format!(
                "allow owner={} follow_up={} marker={}",
                rule.owner, rule.follow_up, rule.marker
            ),
            suggestion: "remove the stale allowlist entry or update it with owner and follow-up",
        });
    }
    diagnostics
}

fn allow_rule_matches_finding(files: &[SourceFile], rule: &AllowRule) -> bool {
    files.iter().any(|file| {
        file.path == rule.path
            && file.text.lines().any(|line| {
                let source = strip_line_comment(line).trim();
                source.contains(&rule.marker) && !line_findings(source).is_empty()
            })
    })
}

fn is_allowed(path: &str, source: &str, policy: &WaitGuardPolicy) -> bool {
    policy
        .allow_rules
        .iter()
        .any(|rule| rule.path == path && source.contains(&rule.marker))
}

fn suggestion_for(kind: FindingKind) -> &'static str {
    match kind {
        FindingKind::DeprecatedSettleCall => SETTLE_SUGGESTION,
        FindingKind::DirectSleep => DIRECT_SLEEP_SUGGESTION,
        FindingKind::RawTimeoutLiteral => RAW_TIMEOUT_SUGGESTION,
        FindingKind::StaleAllowRule => "remove or refresh the stale allowlist entry",
    }
}

fn strip_line_comment(line: &str) -> &str {
    match line.find("//") {
        Some(index) => &line[..index],
        None => line,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIRECT_SLEEP_SOURCE: &str =
        "async fn test() { tokio::time::sleep(Duration::from_millis(100)).await; }";
    const EXPECTED_DIRECT_SLEEP_AND_LITERAL_DIAGNOSTICS: usize = 2;
    const EXPECTED_SETTLE_AND_LITERAL_DIAGNOSTICS: usize = 2;
    const EXPECTED_SINGLE_DIAGNOSTIC: usize = 1;
    const RAW_TIMEOUT_SOURCE: &str =
        "async fn test(h: Harness) { h.wait_for_text(\"Ready\", Duration::from_secs(5)).await; }";
    const SETTLE_SOURCE: &str =
        "async fn test(h: Harness) { h.settle(Duration::from_secs(1)).await; }";
    const TEST_PATH: &str = "seaglass-test-harness/tests/interactionpipeline.rs";

    #[test]
    fn accepts_approved_polling_boundary() {
        let files = vec![SourceFile {
            path: "seaglass-test-harness/src/polling.rs".to_owned(),
            text: "async fn poll() { tokio::time::sleep(poll_interval).await; }".to_owned(),
        }];
        let policy = WaitGuardPolicy {
            scan_paths: Vec::new(),
            allow_rules: vec![test_allow_rule(
                "seaglass-test-harness/src/polling.rs",
                "tokio::time::sleep(poll_interval).await;",
            )],
        };
        let report = analyze_sources(&files, &policy).expect("positive guard");
        assert!(report.gate_pass(), "approved waits should pass: {report:?}");
    }

    #[test]
    fn rejects_unreviewed_direct_sleep_with_timeout_literal() {
        let report = analyze_fixture(TEST_PATH, DIRECT_SLEEP_SOURCE);

        assert_eq!(
            report.diagnostics.len(),
            EXPECTED_DIRECT_SLEEP_AND_LITERAL_DIAGNOSTICS
        );
        assert!(report
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.kind == FindingKind::DirectSleep));
        assert!(report
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.kind == FindingKind::RawTimeoutLiteral));
    }

    #[test]
    fn rejects_deprecated_settle_call_with_timeout_literal() {
        let report = analyze_fixture(TEST_PATH, SETTLE_SOURCE);

        assert_eq!(
            report.diagnostics.len(),
            EXPECTED_SETTLE_AND_LITERAL_DIAGNOSTICS
        );
        assert!(report
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.kind == FindingKind::DeprecatedSettleCall));
        assert!(report.render().contains("replace deprecated settle"));
    }

    #[test]
    fn rejects_unnamed_timeout_literal() {
        let report = analyze_fixture(TEST_PATH, RAW_TIMEOUT_SOURCE);

        assert_eq!(report.diagnostics.len(), EXPECTED_SINGLE_DIAGNOSTIC);
        assert_eq!(report.diagnostics[0].kind, FindingKind::RawTimeoutLiteral);
        assert!(report.render().contains("wait_profiles"));
    }

    #[test]
    fn rejects_malformed_allow_list_policy() {
        let policy = WaitGuardPolicy {
            scan_paths: vec![TEST_PATH.to_owned()],
            allow_rules: vec![AllowRule {
                path: TEST_PATH.to_owned(),
                marker: String::new(),
                owner: "seaglass-test-harness".to_owned(),
                follow_up: "negative fixture".to_owned(),
                reason: "missing marker should fail".to_owned(),
            }],
        };
        let files = vec![SourceFile {
            path: TEST_PATH.to_owned(),
            text: String::new(),
        }];

        let error = analyze_sources(&files, &policy).expect_err("malformed policy");

        assert!(error.to_string().contains(MALFORMED_POLICY_MESSAGE));
        assert!(error.to_string().contains("marker"));
    }

    #[test]
    fn rejects_stale_allow_list_entries() {
        let policy = WaitGuardPolicy {
            scan_paths: vec![TEST_PATH.to_owned()],
            allow_rules: vec![AllowRule {
                path: TEST_PATH.to_owned(),
                marker: "tokio::time::sleep(Duration::from_millis(STALE_MS)).await;".to_owned(),
                owner: "seaglass-test-harness".to_owned(),
                follow_up: "delete stale marker".to_owned(),
                reason: "stale negative fixture".to_owned(),
            }],
        };
        let files = vec![SourceFile {
            path: TEST_PATH.to_owned(),
            text: String::new(),
        }];

        let report = analyze_sources(&files, &policy).expect("stale policy is diagnostic");

        assert!(report.diagnostics.iter().any(|diagnostic| {
            diagnostic.kind == FindingKind::StaleAllowRule
                && diagnostic.source.contains("delete stale marker")
        }));
        assert!(report.render().contains("stale-allow-rule"));
    }

    fn analyze_fixture(path: &str, source: &str) -> Report {
        let files = vec![SourceFile {
            path: path.to_owned(),
            text: source.to_owned(),
        }];
        let policy = WaitGuardPolicy {
            scan_paths: Vec::new(),
            allow_rules: Vec::new(),
        };
        analyze_sources(&files, &policy).expect("negative guard fixture")
    }

    fn test_allow_rule(path: &str, marker: &str) -> AllowRule {
        AllowRule {
            path: path.to_owned(),
            marker: marker.to_owned(),
            owner: "seaglass-test-harness".to_owned(),
            follow_up: "unit fixture".to_owned(),
            reason: "unit fixture allow".to_owned(),
        }
    }
}
