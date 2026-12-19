const ADVISORY_SCOPE: &str = "advisory scoped guidance";
const FULL_RAIL_WARNING: &str = "Focused suggestions do not replace completion, CI, dogfood, browser, live, or release-readiness rails.";
const ROOT_PRIORITY: u8 = 10;
const DOC_PRIORITY: u8 = 20;
const AREA_PRIORITY: u8 = 30;
const EXACT_PRIORITY: u8 = 40;
const MIN_RULE_COUNT: usize = 1;
const MIN_PATH_COUNT: usize = 1;
const STATUS_PASS: &str = "PASS";
const STATUS_FAIL: &str = "FAIL";

const FULL_READINESS_COMMAND_NEEDLES: &[&str] = &[
    "scripts/dogfood-release-readiness.sh",
    "cargo nextest run --workspace -P ci",
    "nix flake check",
];

const WORKSPACE_CI_RAIL: &str =
    "env CARGO_TARGET_DIR=target RUSTC_WRAPPER= cargo nextest run --workspace -P ci";
const DOGFOOD_RAIL: &str = "scripts/dogfood-release-readiness.sh";
const CAIRN_VALIDATE: &str = "cairn validate --root .";
const CAIRN_TRACEABILITY: &str = "nix build .#checks.x86_64-linux.cairn-traceability --no-link -L";
const FULL_HARNESS_METADATA: &str = "scripts/check-full-test-harness-matrix.sh --metadata-only";
const DATAFRAME_DISPLAY_ADAPTER_UNIT: &str =
    "env CARGO_TARGET_DIR=target RUSTC_WRAPPER= cargo test -p seaglass-dataframe-display-adapter";
const SERVICES_RETIREMENT_GUARD: &str = "env CARGO_TARGET_DIR=target RUSTC_WRAPPER= cargo run -p seaglass-script-tools --bin check-services-bucket-retired";
const SCRIPT_TOOLS_UNIT: &str =
    "env CARGO_TARGET_DIR=target RUSTC_WRAPPER= cargo nextest run -p seaglass-script-tools";
const SCRIPT_TOOLS_CI_PROFILE: &str =
    "env CARGO_TARGET_DIR=target RUSTC_WRAPPER= cargo nextest run -p seaglass-script-tools -P ci";
const WEB_COMPONENT_CONTRACTS: &str = "scripts/check-web-ui-component-contracts.sh";
const UI_COMPONENT_CONTRACTS: &str = "scripts/check-ui-crate-component-contracts.sh";
const BROWSER_DEFAULT_RAIL: &str = "scripts/run-browser-e2e-default-rail.sh";
const VISUAL_DEFAULT_RAIL: &str = "scripts/check-visual-regression-default-rail.sh";
const FAILURE_BUNDLE_RAIL: &str = "scripts/check-test-harness-failure-bundles.sh";
const PIPELINE_RUNTIME_MATRIX: &str = "env CARGO_TARGET_DIR=target RUSTC_WRAPPER= cargo nextest run --workspace -E 'package(seaglass-pipeline) | package(seaglass-runtime)' --build-jobs 1";
const PIPELINE_PROPERTY_STRESS: &str = "scripts/check-stress-property-coverage-rail.sh";
const SAMPLE_DATA_PROVIDER_UNIT: &str =
    "env CARGO_TARGET_DIR=target RUSTC_WRAPPER= cargo test -p seaglass-sample-data-provider";
const NICKEL_FIXTURE_CONTRACT: &str = "env CARGO_TARGET_DIR=target RUSTC_WRAPPER= cargo nextest run -p seaglass-nickel --test fixture_contracts all_example_pipeline_fixtures_pass_contract";
const EXAMPLE_FIXTURE_COVERAGE: &str = "scripts/check-example-fixture-coverage.sh";
const EXAMPLE_FIXTURE_EXECUTION: &str = "scripts/check-example-fixture-execution.sh";
const LIVE_EXTERNAL_GATES: &str = "scripts/check-live-external-integration-gates.sh";
const GENERATED_ARTIFACTS: &str = "scripts/check-generated-artifacts.sh";
const FOUNDATION_WORKSPACE_NEXTEST: &str = "env CARGO_TARGET_DIR=target RUSTC_WRAPPER= cargo nextest run --workspace -E 'package(docking-layout) | package(tiered-cache) | package(seaglass-constants) | package(seaglass-kernel)'";
const MODEL_WORKSPACE_NEXTEST: &str = "env CARGO_TARGET_DIR=target RUSTC_WRAPPER= cargo nextest run --workspace -E 'package(seaglass-types) | package(seaglass-transform-registry) | package(seaglass-dataframe-model)'";
const FILE_FORMAT_PROMOTION: &str = "scripts/check-dogfood-file-format-matrix.sh";
const DOCUMENT_VALIDATION_NEXTEST: &str = "env CARGO_TARGET_DIR=target RUSTC_WRAPPER= cargo nextest run --workspace -E 'package(seaglass-document) | package(seaglass-validation) | package(seaglass-validation-core) | package(seaglass-mapping)'";
const DATALOG_ANALYSIS_NEXTEST: &str = "env CARGO_TARGET_DIR=target RUSTC_WRAPPER= cargo nextest run -p seaglass-datalog-analysis --all-features";
const NATIVE_RPC_PROMOTION: &str = "scripts/check-dogfood-native-rpc.sh";
const P2P_NETWORKING_PROMOTION: &str = "scripts/check-dogfood-p2p-networking-harness.sh";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchKind {
    Exact(&'static str),
    Prefix(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnerRule {
    pub pattern: MatchKind,
    pub owner_area: &'static str,
    pub scope: &'static str,
    pub confidence: &'static str,
    pub focused_commands: &'static [&'static str],
    pub broader_rails: &'static [&'static str],
    pub manual_reason: Option<&'static str>,
    pub priority: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PathSelection {
    pub path: String,
    pub owner_area: &'static str,
    pub scope: &'static str,
    pub confidence: &'static str,
    pub focused_commands: Vec<&'static str>,
    pub broader_rails: Vec<&'static str>,
    pub manual_reason: Option<&'static str>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectionReport {
    pub selections: Vec<PathSelection>,
    pub diagnostics: Vec<Diagnostic>,
}

impl SelectionReport {
    pub fn is_success(&self) -> bool {
        self.diagnostics.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub code: DiagnosticCode,
    pub path: Option<String>,
    pub message: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiagnosticCode {
    EmptyInput,
    InvalidPath,
    UnknownPath,
    AmbiguousOwner,
    StaleRule,
    OverclaimFullReadiness,
}

pub fn select_changed_paths(paths: &[String]) -> SelectionReport {
    select_with_rules(paths, default_rules())
}

pub fn select_with_rules(paths: &[String], rules: &[OwnerRule]) -> SelectionReport {
    let mut diagnostics = validate_rule_set(rules);
    if paths.len() < MIN_PATH_COUNT {
        diagnostics.push(diagnostic(
            DiagnosticCode::EmptyInput,
            None,
            "changed-file selection needs at least one path".to_string(),
        ));
        return SelectionReport {
            selections: Vec::new(),
            diagnostics,
        };
    }

    let mut selections = Vec::new();
    for path in paths {
        match select_one(path, rules) {
            Ok(selection) => selections.push(selection),
            Err(mut path_diagnostics) => diagnostics.append(&mut path_diagnostics),
        }
    }

    SelectionReport {
        selections,
        diagnostics,
    }
}

pub fn render_report(report: &SelectionReport) -> String {
    let mut lines = Vec::new();
    let status = if report.is_success() {
        STATUS_PASS
    } else {
        STATUS_FAIL
    };
    lines.push("# Changed-file test selection".to_string());
    lines.push(String::new());
    lines.push(format!("- status: `{status}`"));
    lines.push(format!("- scope: `{ADVISORY_SCOPE}`"));
    lines.push(format!("- warning: {FULL_RAIL_WARNING}"));
    lines.push(String::new());
    lines.push("## Suggested focused checks".to_string());
    lines.push(String::new());

    if report.selections.is_empty() {
        lines.push("No focused suggestions were selected.".to_string());
    } else {
        for selection in &report.selections {
            lines.push(format!("### `{}`", selection.path));
            lines.push(format!("- owner: `{}`", selection.owner_area));
            lines.push(format!("- confidence: `{}`", selection.confidence));
            lines.push(format!("- coverage-scope: `{}`", selection.scope));
            if let Some(reason) = selection.manual_reason {
                lines.push(format!("- manual-note: {reason}"));
            }
            lines.push("- focused commands:".to_string());
            for command in &selection.focused_commands {
                lines.push(format!("  - `{command}`"));
            }
            lines.push("- broader required rails before completion/readiness claims:".to_string());
            for rail in &selection.broader_rails {
                lines.push(format!("  - `{rail}`"));
            }
            lines.push(String::new());
        }
    }

    lines.push("## Diagnostics".to_string());
    lines.push(String::new());
    if report.diagnostics.is_empty() {
        lines.push("No diagnostics.".to_string());
    } else {
        for diagnostic in &report.diagnostics {
            let path = diagnostic.path.as_deref().unwrap_or("<rule-set>");
            lines.push(format!(
                "- `{:?}` for `{path}`: {}",
                diagnostic.code, diagnostic.message
            ));
        }
    }
    lines.push(String::new());
    lines.join("\n")
}

pub fn normalize_path_arg(raw: &str) -> Result<String, Diagnostic> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(diagnostic(
            DiagnosticCode::InvalidPath,
            None,
            "path is empty after trimming".to_string(),
        ));
    }

    let normalized = trimmed
        .replace('\\', "/")
        .trim_start_matches("./")
        .to_string();
    if normalized.starts_with('/') || normalized.contains("../") || normalized == ".." {
        return Err(diagnostic(
            DiagnosticCode::InvalidPath,
            Some(normalized),
            "path must be repository-relative and stay inside the repository".to_string(),
        ));
    }
    Ok(normalized)
}

pub fn default_rules() -> &'static [OwnerRule] {
    DEFAULT_RULES
}

fn validate_rule_set(rules: &[OwnerRule]) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    if rules.len() < MIN_RULE_COUNT {
        diagnostics.push(diagnostic(
            DiagnosticCode::StaleRule,
            None,
            "selector has no owner rules".to_string(),
        ));
        return diagnostics;
    }

    for rule in rules {
        diagnostics.extend(validate_rule(rule));
    }
    diagnostics
}

fn validate_rule(rule: &OwnerRule) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    if rule_pattern(rule).is_empty()
        || rule.owner_area.is_empty()
        || rule.scope.is_empty()
        || rule.confidence.is_empty()
        || rule.focused_commands.is_empty()
        || rule.broader_rails.is_empty()
    {
        diagnostics.push(diagnostic(
            DiagnosticCode::StaleRule,
            Some(rule_pattern(rule).to_string()),
            "owner rule must name a pattern, owner, scope, confidence, focused command, and broader rail".to_string(),
        ));
    }

    for command in rule.focused_commands {
        if is_full_readiness_command(command) {
            diagnostics.push(diagnostic(
                DiagnosticCode::OverclaimFullReadiness,
                Some(rule_pattern(rule).to_string()),
                format!(
                    "focused command `{command}` is a full readiness rail and must be listed only as a broader rail"
                ),
            ));
        }
    }
    diagnostics
}

fn select_one(path: &str, rules: &[OwnerRule]) -> Result<PathSelection, Vec<Diagnostic>> {
    let normalized = match normalize_path_arg(path) {
        Ok(value) => value,
        Err(error) => return Err(vec![error]),
    };
    let matches = matching_rules(&normalized, rules);
    if matches.is_empty() {
        return Err(vec![diagnostic(
            DiagnosticCode::UnknownPath,
            Some(normalized),
            "no explicit owner rule matched this first-party path; update changed-file selection rules or run a broader rail".to_string(),
        )]);
    }

    let best_priority = matches[0].priority;
    let best: Vec<&OwnerRule> = matches
        .into_iter()
        .filter(|rule| rule.priority == best_priority)
        .collect();
    let owner_count = distinct_owner_count(&best);
    if owner_count > 1 {
        return Err(vec![diagnostic(
            DiagnosticCode::AmbiguousOwner,
            Some(normalized),
            "multiple owner rules with the same priority matched this path".to_string(),
        )]);
    }

    Ok(selection_from_rules(&normalized, &best))
}

fn matching_rules<'a>(path: &str, rules: &'a [OwnerRule]) -> Vec<&'a OwnerRule> {
    let mut matches = rules
        .iter()
        .filter(|rule| rule_matches_path(rule, path))
        .collect::<Vec<_>>();
    matches.sort_by_key(|rule| std::cmp::Reverse(rule.priority));
    matches
}

fn distinct_owner_count(rules: &[&OwnerRule]) -> usize {
    let mut owners = std::collections::BTreeSet::new();
    for rule in rules {
        owners.insert(rule.owner_area);
    }
    owners.len()
}

fn selection_from_rules(path: &str, rules: &[&OwnerRule]) -> PathSelection {
    debug_assert!(!rules.is_empty());
    let first = rules[0];
    let mut focused_commands = Vec::new();
    let mut broader_rails = Vec::new();
    for rule in rules {
        push_unique(&mut focused_commands, rule.focused_commands);
        push_unique(&mut broader_rails, rule.broader_rails);
    }

    PathSelection {
        path: path.to_string(),
        owner_area: first.owner_area,
        scope: first.scope,
        confidence: first.confidence,
        focused_commands,
        broader_rails,
        manual_reason: first.manual_reason,
    }
}

fn push_unique(target: &mut Vec<&'static str>, values: &'static [&'static str]) {
    for value in values {
        if !target.contains(value) {
            target.push(value);
        }
    }
}

fn rule_matches_path(rule: &OwnerRule, path: &str) -> bool {
    match rule.pattern {
        MatchKind::Exact(expected) => path == expected,
        MatchKind::Prefix(prefix) => path.starts_with(prefix),
    }
}

fn rule_pattern(rule: &OwnerRule) -> &'static str {
    match rule.pattern {
        MatchKind::Exact(value) | MatchKind::Prefix(value) => value,
    }
}

fn is_full_readiness_command(command: &str) -> bool {
    FULL_READINESS_COMMAND_NEEDLES
        .iter()
        .any(|needle| command.contains(needle))
}

fn diagnostic(code: DiagnosticCode, path: Option<String>, message: String) -> Diagnostic {
    Diagnostic {
        code,
        path,
        message,
    }
}

const DEFAULT_RULES: &[OwnerRule] = &[
    OwnerRule {
        pattern: MatchKind::Exact("Cargo.toml"),
        owner_area: "workspace-metadata",
        scope: "workspace membership and dependency metadata",
        confidence: "high",
        focused_commands: &[FULL_HARNESS_METADATA, SCRIPT_TOOLS_CI_PROFILE],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: None,
        priority: EXACT_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Exact("Cargo.lock"),
        owner_area: "workspace-metadata",
        scope: "dependency lockfile metadata",
        confidence: "medium",
        focused_commands: &[FULL_HARNESS_METADATA],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: Some(
            "lockfile changes often need the package-specific rail for the edited dependency owner",
        ),
        priority: EXACT_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Exact("README.md"),
        owner_area: "documentation-and-testing-metadata",
        scope: "top-level operator documentation",
        confidence: "medium",
        focused_commands: &[CAIRN_VALIDATE, FULL_HARNESS_METADATA],
        broader_rails: &[DOGFOOD_RAIL],
        manual_reason: Some(
            "README changes may need the owner rail referenced by the edited section",
        ),
        priority: EXACT_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Exact(".config/nextest.toml"),
        owner_area: "workspace-ci-metadata",
        scope: "nextest profile metadata",
        confidence: "high",
        focused_commands: &[SCRIPT_TOOLS_CI_PROFILE, FULL_HARNESS_METADATA],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: None,
        priority: EXACT_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Exact("docs/full-test-harness.ncl"),
        owner_area: "testing-metadata",
        scope: "full harness metadata consistency",
        confidence: "high",
        focused_commands: &[FULL_HARNESS_METADATA],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: None,
        priority: EXACT_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Exact("docs/full-test-harness.md"),
        owner_area: "testing-metadata",
        scope: "full harness documentation consistency",
        confidence: "high",
        focused_commands: &[FULL_HARNESS_METADATA],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: None,
        priority: EXACT_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Exact("docs/browser-e2e-default-rail.ncl"),
        owner_area: "browser-e2e-metadata",
        scope: "browser default rail metadata",
        confidence: "high",
        focused_commands: &[BROWSER_DEFAULT_RAIL],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: None,
        priority: EXACT_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Exact("docs/visual-regression-default-rail.ncl"),
        owner_area: "visual-regression-metadata",
        scope: "visual default rail metadata",
        confidence: "high",
        focused_commands: &[VISUAL_DEFAULT_RAIL],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: None,
        priority: EXACT_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Exact("docs/live-external-integration-gates.ncl"),
        owner_area: "live-external-integration-metadata",
        scope: "default-off live connector gate metadata",
        confidence: "high",
        focused_commands: &[LIVE_EXTERNAL_GATES],
        broader_rails: &[DOGFOOD_RAIL],
        manual_reason: Some(
            "live connector credentials remain default-off and require explicit operator opt-in",
        ),
        priority: EXACT_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("docking-layout/"),
        owner_area: "layout-foundation",
        scope: "layout foundation package checks",
        confidence: "medium",
        focused_commands: &[FOUNDATION_WORKSPACE_NEXTEST],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: Some(
            "layout changes may need UI/browser confirmation when behavior is user-visible",
        ),
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("tiered-cache/"),
        owner_area: "layout-foundation",
        scope: "cache foundation package checks",
        confidence: "medium",
        focused_commands: &[FOUNDATION_WORKSPACE_NEXTEST],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: None,
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("seaglass-constants/"),
        owner_area: "layout-foundation",
        scope: "generated constants and foundation package checks",
        confidence: "medium",
        focused_commands: &[FOUNDATION_WORKSPACE_NEXTEST, GENERATED_ARTIFACTS],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: Some("generated constants require generated-artifact drift checks"),
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("seaglass-kernel/"),
        owner_area: "layout-foundation",
        scope: "kernel foundation package checks",
        confidence: "medium",
        focused_commands: &[FOUNDATION_WORKSPACE_NEXTEST],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: None,
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("seaglass-ui-model/"),
        owner_area: "shared-models-and-registries",
        scope: "shared model unit checks",
        confidence: "medium",
        focused_commands: &[MODEL_WORKSPACE_NEXTEST],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: None,
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("seaglass-registry-model/"),
        owner_area: "shared-models-and-registries",
        scope: "registry model unit checks",
        confidence: "medium",
        focused_commands: &[MODEL_WORKSPACE_NEXTEST],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: None,
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("seaglass-transform-registry/"),
        owner_area: "shared-models-and-registries",
        scope: "transform registry model checks",
        confidence: "high",
        focused_commands: &[MODEL_WORKSPACE_NEXTEST],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: None,
        priority: EXACT_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("seaglass-dataframe-model/"),
        owner_area: "shared-models-and-registries",
        scope: "dataframe model unit checks",
        confidence: "high",
        focused_commands: &[MODEL_WORKSPACE_NEXTEST],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: None,
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("seaglass-types/"),
        owner_area: "shared-models-and-registries",
        scope: "shared type model and serialization checks",
        confidence: "high",
        focused_commands: &[MODEL_WORKSPACE_NEXTEST],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: Some(
            "broad type changes may require downstream owner rails for affected packages",
        ),
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("seaglass-command-model/"),
        owner_area: "shared-models-and-registries",
        scope: "command model unit checks",
        confidence: "medium",
        focused_commands: &[MODEL_WORKSPACE_NEXTEST],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: None,
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("seaglass-display-model/"),
        owner_area: "shared-models-and-registries",
        scope: "display model unit checks",
        confidence: "medium",
        focused_commands: &[MODEL_WORKSPACE_NEXTEST],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: None,
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("seaglass-data-io/"),
        owner_area: "file-data-sql-io",
        scope: "file/data I/O promotion checks",
        confidence: "medium",
        focused_commands: &[FILE_FORMAT_PROMOTION],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: None,
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("seaglass-fileio/"),
        owner_area: "file-data-sql-io",
        scope: "file I/O promotion checks",
        confidence: "medium",
        focused_commands: &[FILE_FORMAT_PROMOTION],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: None,
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("seaglass-sql/"),
        owner_area: "file-data-sql-io",
        scope: "SQL translation and file-format promotion checks",
        confidence: "medium",
        focused_commands: &[FILE_FORMAT_PROMOTION],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: Some("SQL translator changes may also need focused SQL crate tests"),
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("seaglass-mapping"),
        owner_area: "mapping-validation-document",
        scope: "mapping/document validation checks",
        confidence: "medium",
        focused_commands: &[DOCUMENT_VALIDATION_NEXTEST],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: None,
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("seaglass-validation"),
        owner_area: "mapping-validation-document",
        scope: "validation/document rule checks",
        confidence: "medium",
        focused_commands: &[DOCUMENT_VALIDATION_NEXTEST],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: None,
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("seaglass-datalog-analysis/"),
        owner_area: "mapping-validation-document",
        scope: "Datalog analysis prototype reference, Polars comparison and boundary checks",
        confidence: "high",
        focused_commands: &[DATALOG_ANALYSIS_NEXTEST],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: None,
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("seaglass-document/"),
        owner_area: "mapping-validation-document",
        scope: "document mutation and validation checks",
        confidence: "high",
        focused_commands: &[DOCUMENT_VALIDATION_NEXTEST],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: None,
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("seaglass-web/"),
        owner_area: "ui-web-platform-shell",
        scope: "web shell/component unit and metadata checks",
        confidence: "medium",
        focused_commands: &[WEB_COMPONENT_CONTRACTS],
        broader_rails: &[
            BROWSER_DEFAULT_RAIL,
            VISUAL_DEFAULT_RAIL,
            WORKSPACE_CI_RAIL,
            DOGFOOD_RAIL,
        ],
        manual_reason: Some(
            "browser interaction or visual evidence may still be required for user-visible UI behavior",
        ),
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("seaglass-ui/"),
        owner_area: "ui-web-platform-shell",
        scope: "UI crate component contracts",
        confidence: "medium",
        focused_commands: &[UI_COMPONENT_CONTRACTS],
        broader_rails: &[
            BROWSER_DEFAULT_RAIL,
            VISUAL_DEFAULT_RAIL,
            WORKSPACE_CI_RAIL,
            DOGFOOD_RAIL,
        ],
        manual_reason: Some("component-only checks do not prove browser end-to-end behavior"),
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("seaglass-test-harness/"),
        owner_area: "ui-web-platform-shell",
        scope: "browser harness and failure-bundle metadata",
        confidence: "high",
        focused_commands: &[BROWSER_DEFAULT_RAIL, FAILURE_BUNDLE_RAIL],
        broader_rails: &[VISUAL_DEFAULT_RAIL, WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: Some(
            "full ignored browser harness remains broader and environment-dependent",
        ),
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("seaglass-viewmodel/"),
        owner_area: "ui-web-platform-shell",
        scope: "viewmodel command and state unit coverage",
        confidence: "medium",
        focused_commands: &[WEB_COMPONENT_CONTRACTS],
        broader_rails: &[BROWSER_DEFAULT_RAIL, WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: None,
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("seaglass-platform"),
        owner_area: "ui-web-platform-shell",
        scope: "platform shell package checks",
        confidence: "medium",
        focused_commands: &[WEB_COMPONENT_CONTRACTS],
        broader_rails: &[BROWSER_DEFAULT_RAIL, WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: None,
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("seaglass-services/"),
        owner_area: "services-retirement",
        scope: "retired services path deletion and owner handoff checks",
        confidence: "high",
        focused_commands: &[SERVICES_RETIREMENT_GUARD, DATAFRAME_DISPLAY_ADAPTER_UNIT],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: Some(
            "deleted family paths also require the focused canonical-owner tests named by the retirement change",
        ),
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("seaglass-dataframe-display-adapter/"),
        owner_area: "ui-web-platform-shell",
        scope: "dataframe display adapter checks with UI/web handoff",
        confidence: "high",
        focused_commands: &[DATAFRAME_DISPLAY_ADAPTER_UNIT, WEB_COMPONENT_CONTRACTS],
        broader_rails: &[BROWSER_DEFAULT_RAIL, WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: Some(
            "browser rendering remains a broader shell concern than adapter conversion tests",
        ),
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("seaglass-pipeline/"),
        owner_area: "transforms-runtime-pipeline",
        scope: "pipeline/runtime integration matrix",
        confidence: "high",
        focused_commands: &[PIPELINE_RUNTIME_MATRIX],
        broader_rails: &[PIPELINE_PROPERTY_STRESS, WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: None,
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("seaglass-runtime/"),
        owner_area: "transforms-runtime-pipeline",
        scope: "runtime facade integration matrix",
        confidence: "high",
        focused_commands: &[PIPELINE_RUNTIME_MATRIX],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: None,
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("seaglass-transform"),
        owner_area: "transforms-runtime-pipeline",
        scope: "transformation registry/runtime checks",
        confidence: "medium",
        focused_commands: &[PIPELINE_RUNTIME_MATRIX],
        broader_rails: &[PIPELINE_PROPERTY_STRESS, WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: None,
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("seaglass-pipeline-io/"),
        owner_area: "transforms-runtime-pipeline",
        scope: "pipeline I/O integration checks",
        confidence: "medium",
        focused_commands: &[PIPELINE_RUNTIME_MATRIX],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: None,
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("seaglass-steel/"),
        owner_area: "transforms-runtime-pipeline",
        scope: "Steel runtime integration checks",
        confidence: "medium",
        focused_commands: &[PIPELINE_RUNTIME_MATRIX],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: None,
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("seaglass-sample-data-provider/"),
        owner_area: "transforms-runtime-pipeline",
        scope: "sample data provider unit and runtime handoff checks",
        confidence: "high",
        focused_commands: &[SAMPLE_DATA_PROVIDER_UNIT],
        broader_rails: &[PIPELINE_RUNTIME_MATRIX, WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: Some(
            "sample rows are user-visible fixture behavior; pipeline/runtime rails remain broader confirmation",
        ),
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("seaglass-config-nickel/"),
        owner_area: "nickel-config-codegen",
        scope: "Nickel config evaluator and contract checks",
        confidence: "high",
        focused_commands: &[NICKEL_FIXTURE_CONTRACT, GENERATED_ARTIFACTS],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: None,
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("seaglass-nickel"),
        owner_area: "nickel-config-codegen",
        scope: "Nickel contracts, fixtures, and generated artifacts",
        confidence: "high",
        focused_commands: &[
            NICKEL_FIXTURE_CONTRACT,
            EXAMPLE_FIXTURE_COVERAGE,
            GENERATED_ARTIFACTS,
        ],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: None,
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("examples/"),
        owner_area: "nickel-config-codegen",
        scope: "example fixture contract and execution ownership",
        confidence: "high",
        focused_commands: &[
            NICKEL_FIXTURE_CONTRACT,
            EXAMPLE_FIXTURE_COVERAGE,
            EXAMPLE_FIXTURE_EXECUTION,
        ],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: Some("new examples must be declared in the fixture coverage inventory"),
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("seaglass-cli/"),
        owner_area: "native-cli-rpc-networking",
        scope: "headless CLI and release-readiness checks",
        confidence: "medium",
        focused_commands: &[NATIVE_RPC_PROMOTION],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: Some(
            "headless seaglass-run changes may need audit receipt acceptance evidence",
        ),
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("seaglass-agent-session/"),
        owner_area: "native-cli-rpc-networking",
        scope: "agent session and native RPC checks",
        confidence: "medium",
        focused_commands: &[NATIVE_RPC_PROMOTION],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: None,
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("seaglass-daemon/"),
        owner_area: "native-cli-rpc-networking",
        scope: "daemon and MCP lifecycle checks",
        confidence: "medium",
        focused_commands: &[NATIVE_RPC_PROMOTION],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: None,
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("seaglass-h3-proxy/"),
        owner_area: "native-cli-rpc-networking",
        scope: "P2P/h3 networking promotion checks",
        confidence: "medium",
        focused_commands: &[P2P_NETWORKING_PROMOTION],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: Some("networking support claims require bounded live/network evidence"),
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("vendor/h3-iroh/"),
        owner_area: "native-cli-rpc-networking",
        scope: "vendored P2P networking promotion checks",
        confidence: "medium",
        focused_commands: &[P2P_NETWORKING_PROMOTION],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: Some("vendored networking changes require explicit compatibility handoff"),
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("scripts/"),
        owner_area: "repo-script-tools",
        scope: "script wrapper and checker unit coverage",
        confidence: "medium",
        focused_commands: &[SCRIPT_TOOLS_UNIT, FULL_HARNESS_METADATA],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: Some("shell wrappers may also need the owned rail they invoke"),
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("seaglass-script-tools/"),
        owner_area: "repo-script-tools",
        scope: "script-tool checker unit coverage",
        confidence: "high",
        focused_commands: &[SCRIPT_TOOLS_UNIT, FULL_HARNESS_METADATA],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: None,
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("docs/"),
        owner_area: "documentation-and-testing-metadata",
        scope: "documentation metadata and Cairn validation",
        confidence: "medium",
        focused_commands: &[CAIRN_VALIDATE, FULL_HARNESS_METADATA],
        broader_rails: &[DOGFOOD_RAIL],
        manual_reason: Some(
            "docs-only changes still need the lifecycle or owner rail named by the edited document",
        ),
        priority: DOC_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("cairn-policy/"),
        owner_area: "cairn-policy",
        scope: "typed Cairn policy export and traceability coverage",
        confidence: "high",
        focused_commands: &[CAIRN_TRACEABILITY, CAIRN_VALIDATE],
        broader_rails: &[DOGFOOD_RAIL],
        manual_reason: Some(
            "generated policy changes must come from the typed Nickel source and pass the pinned traceability check",
        ),
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("cairn/"),
        owner_area: "cairn-lifecycle",
        scope: "Cairn lifecycle validation and change gates",
        confidence: "high",
        focused_commands: &[CAIRN_VALIDATE],
        broader_rails: &[DOGFOOD_RAIL],
        manual_reason: Some(
            "active change packages also need their proposal/design/tasks gates before archive",
        ),
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("tests/"),
        owner_area: "test-harness-artifacts",
        scope: "test artifact or visual baseline ownership",
        confidence: "medium",
        focused_commands: &[
            BROWSER_DEFAULT_RAIL,
            VISUAL_DEFAULT_RAIL,
            FAILURE_BUNDLE_RAIL,
        ],
        broader_rails: &[WORKSPACE_CI_RAIL, DOGFOOD_RAIL],
        manual_reason: Some(
            "visual capture/diff paths are artifacts unless paired with source baseline updates",
        ),
        priority: AREA_PRIORITY,
    },
    OwnerRule {
        pattern: MatchKind::Prefix("docs"),
        owner_area: "documentation-and-testing-metadata",
        scope: "documentation fallback",
        confidence: "low",
        focused_commands: &[CAIRN_VALIDATE],
        broader_rails: &[DOGFOOD_RAIL],
        manual_reason: Some(
            "fallback covers unusual docs paths only; prefer explicit document rules",
        ),
        priority: ROOT_PRIORITY,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    const EXPECTED_POSITIVE_SELECTIONS: usize = 9;

    fn strings(paths: &[&str]) -> Vec<String> {
        paths.iter().map(|path| (*path).to_string()).collect()
    }

    #[test]
    fn selects_positive_owner_rules_for_required_fixtures() {
        let report = select_changed_paths(&strings(&[
            "seaglass-web/src/components/app.rs",
            "seaglass-test-harness/tests/interactionpipeline.rs",
            "seaglass-pipeline/src/executor/orchestrator.rs",
            "examples/pipelines/data_cleaning.ncl",
            "docs/full-test-harness.ncl",
            "cairn-policy/default.ncl",
            "seaglass-services/src/lib.rs",
            "seaglass-dataframe-display-adapter/src/lib.rs",
            "seaglass-script-tools/src/full/test/harness/matrix.rs",
        ]));

        assert!(report.is_success(), "{:#?}", report.diagnostics);
        assert_eq!(report.selections.len(), EXPECTED_POSITIVE_SELECTIONS);
        assert_owner(
            &report,
            "seaglass-web/src/components/app.rs",
            "ui-web-platform-shell",
        );
        assert_owner(
            &report,
            "seaglass-test-harness/tests/interactionpipeline.rs",
            "ui-web-platform-shell",
        );
        assert_owner(
            &report,
            "seaglass-pipeline/src/executor/orchestrator.rs",
            "transforms-runtime-pipeline",
        );
        assert_owner(
            &report,
            "examples/pipelines/data_cleaning.ncl",
            "nickel-config-codegen",
        );
        assert_owner(&report, "docs/full-test-harness.ncl", "testing-metadata");
        assert_owner(&report, "cairn-policy/default.ncl", "cairn-policy");
        assert_owner(
            &report,
            "seaglass-services/src/lib.rs",
            "services-retirement",
        );
        assert_owner(
            &report,
            "seaglass-dataframe-display-adapter/src/lib.rs",
            "ui-web-platform-shell",
        );
        assert_owner(
            &report,
            "seaglass-script-tools/src/full/test/harness/matrix.rs",
            "repo-script-tools",
        );
    }

    #[test]
    fn renders_commands_scope_and_broader_rail_warning() {
        let report = select_changed_paths(&strings(&["seaglass-script-tools/src/lib.rs"]));
        let rendered = render_report(&report);

        assert!(rendered.contains("status: `PASS`"));
        assert!(rendered.contains(SCRIPT_TOOLS_UNIT));
        assert!(rendered.contains("coverage-scope"));
        assert!(rendered.contains(FULL_RAIL_WARNING));
        assert!(rendered.contains("broader required rails before completion/readiness claims"));
        assert!(!rendered.contains("focused checks replace full"));
    }

    #[test]
    fn normalizes_shell_paths_without_reading_vcs_or_filesystem() {
        let normalized = normalize_path_arg(r".\seaglass-web\src\lib.rs").expect("path");

        assert_eq!(normalized, "seaglass-web/src/lib.rs");
    }

    #[test]
    fn rejects_unknown_first_party_paths() {
        let report = select_changed_paths(&strings(&["new-crate/src/lib.rs"]));

        assert_diagnostic(&report, DiagnosticCode::UnknownPath);
    }

    #[test]
    fn rejects_ambiguous_owner_rules() {
        const AMBIGUOUS: &[OwnerRule] = &[
            OwnerRule {
                pattern: MatchKind::Prefix("ambiguous/"),
                owner_area: "owner-a",
                scope: "fixture",
                confidence: "high",
                focused_commands: &[SCRIPT_TOOLS_UNIT],
                broader_rails: &[DOGFOOD_RAIL],
                manual_reason: None,
                priority: AREA_PRIORITY,
            },
            OwnerRule {
                pattern: MatchKind::Prefix("ambiguous/"),
                owner_area: "owner-b",
                scope: "fixture",
                confidence: "high",
                focused_commands: &[SCRIPT_TOOLS_UNIT],
                broader_rails: &[DOGFOOD_RAIL],
                manual_reason: None,
                priority: AREA_PRIORITY,
            },
        ];

        let report = select_with_rules(&strings(&["ambiguous/path.rs"]), AMBIGUOUS);

        assert_diagnostic(&report, DiagnosticCode::AmbiguousOwner);
    }

    #[test]
    fn rejects_stale_rules_without_commands_or_broader_rails() {
        const STALE: &[OwnerRule] = &[OwnerRule {
            pattern: MatchKind::Prefix("stale/"),
            owner_area: "owner",
            scope: "fixture",
            confidence: "high",
            focused_commands: &[],
            broader_rails: &[],
            manual_reason: None,
            priority: AREA_PRIORITY,
        }];

        let report = select_with_rules(&strings(&["stale/path.rs"]), STALE);

        assert_diagnostic(&report, DiagnosticCode::StaleRule);
    }

    #[test]
    fn rejects_focused_commands_that_overclaim_full_readiness() {
        const OVERCLAIM: &[OwnerRule] = &[OwnerRule {
            pattern: MatchKind::Prefix("release/"),
            owner_area: "owner",
            scope: "fixture",
            confidence: "high",
            focused_commands: &[DOGFOOD_RAIL],
            broader_rails: &[WORKSPACE_CI_RAIL],
            manual_reason: None,
            priority: AREA_PRIORITY,
        }];

        let report = select_with_rules(&strings(&["release/path.rs"]), OVERCLAIM);

        assert_diagnostic(&report, DiagnosticCode::OverclaimFullReadiness);
    }

    #[test]
    fn rejects_paths_outside_repository() {
        let error = normalize_path_arg("../outside.rs").expect_err("invalid path");

        assert_eq!(error.code, DiagnosticCode::InvalidPath);
    }

    fn assert_owner(report: &SelectionReport, path: &str, owner: &str) {
        let selection = report
            .selections
            .iter()
            .find(|selection| selection.path == path)
            .expect("path selection");

        assert_eq!(selection.owner_area, owner);
        assert!(!selection.focused_commands.is_empty());
        assert!(!selection.broader_rails.is_empty());
    }

    fn assert_diagnostic(report: &SelectionReport, code: DiagnosticCode) {
        assert!(
            report
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == code),
            "missing {code:?} in {:#?}",
            report.diagnostics
        );
    }
}
