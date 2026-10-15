const RUN_WITH_MARKER: &str = "Run with:";
const DOC_COMMENT_PREFIX: &str = "//!";
const LINE_COMMENT_PREFIX: &str = "//";
const RUSTDOC_COMMENT_PREFIX: &str = "///";
const IGNORE_ATTRIBUTE_PREFIX: &str = "#[ignore";
const IGNORE_REASON_NEEDLE: &str = "#[ignore =";
const FUNCTION_NEEDLE: &str = "fn ";
const TEST_HARNESS_PACKAGE_NEEDLE: &str = "cargo nextest run -p seaglass-test-harness";
const RUN_IGNORED_NEEDLE: &str = "--run-ignored all";
const KIND_BROWSER: &str = "browser";
const KIND_LIVE: &str = "live";
const KIND_PROPERTY_STRESS: &str = "property-stress";
const KIND_NEGATIVE: &str = "negative";
const REASON_BROWSER: &str = "browser";
const REASON_POSTGRES: &str = "postgres";
const REASON_S3: &str = "s3";
const REASON_HTTP: &str = "http";
const REASON_HOST_OWNED: &str = "host-owned";
const REASON_LIVE: &str = "live";
const REASON_PROPERTY: &str = "property";
const REASON_STRESS: &str = "stress";
const REASON_MALFORMED_STDIN: &str = "malformed stdin";
const REASON_PARSER_UNIT_TESTS: &str = "parser unit tests";
const MAX_TEST_NAME_LOOKAHEAD_LINES: usize = 8;
const HUMAN_LINE_OFFSET: usize = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct MetadataFile {
    pub(super) path: String,
    pub(super) text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct MetadataDiagnostic {
    pub(super) code: MetadataDiagnosticCode,
    pub(super) path: String,
    pub(super) subject: String,
    pub(super) message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MetadataDiagnosticCode {
    StaleRunComment,
    UnclassifiedIgnoredTest,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct IgnoredTest {
    line: usize,
    name: String,
    reason: Option<String>,
}

pub(super) fn validate(
    files: &[MetadataFile],
    model: &super::model::RailSelectionModel,
) -> Vec<MetadataDiagnostic> {
    let mut diagnostics = Vec::new();
    for file in files {
        diagnostics.extend(validate_run_comments(file, model));
        diagnostics.extend(validate_ignored_tests(file, model));
    }
    diagnostics
}

pub(super) fn render_diagnostics(diagnostics: &[MetadataDiagnostic]) -> String {
    let mut lines = Vec::new();
    for diagnostic in diagnostics {
        lines.push(format!(
            "{:?}|{}|{}|{}",
            diagnostic.code, diagnostic.path, diagnostic.subject, diagnostic.message
        ));
    }
    lines.join("\n")
}

fn validate_run_comments(
    file: &MetadataFile,
    model: &super::model::RailSelectionModel,
) -> Vec<MetadataDiagnostic> {
    let mut diagnostics = Vec::new();
    for (index, line) in file.text.lines().enumerate() {
        let trimmed = line.trim();
        if !is_run_comment(trimmed) {
            continue;
        }
        let Some(command) = run_comment_command(trimmed) else {
            continue;
        };
        if run_command_is_classified(&command, model) {
            continue;
        }
        diagnostics.push(MetadataDiagnostic {
            code: MetadataDiagnosticCode::StaleRunComment,
            path: file.path.clone(),
            subject: format!("line {}", index.saturating_add(HUMAN_LINE_OFFSET)),
            message: format!(
                "run comment command is not covered by Nickel rail selections: {command}"
            ),
        });
    }
    diagnostics
}

fn validate_ignored_tests(
    file: &MetadataFile,
    model: &super::model::RailSelectionModel,
) -> Vec<MetadataDiagnostic> {
    let lines = file.text.lines().collect::<Vec<_>>();
    let ignored_tests = ignored_tests(&lines);
    let mut diagnostics = Vec::new();
    for ignored in ignored_tests {
        let Some(reason) = ignored.reason.as_deref() else {
            diagnostics.push(unclassified_ignore(
                file,
                &ignored,
                "ignore attribute has no reason",
            ));
            continue;
        };
        let Some(kind) = classified_kind(reason) else {
            diagnostics.push(unclassified_ignore(
                file,
                &ignored,
                "ignore reason does not map to a Nickel rail kind",
            ));
            continue;
        };
        if model_has_kind(model, kind) {
            continue;
        }
        diagnostics.push(unclassified_ignore(
            file,
            &ignored,
            "ignore reason maps to a rail kind absent from the Nickel matrix",
        ));
    }
    diagnostics
}

fn is_run_comment(trimmed: &str) -> bool {
    let is_comment = trimmed.starts_with(DOC_COMMENT_PREFIX)
        || trimmed.starts_with(RUSTDOC_COMMENT_PREFIX)
        || trimmed.starts_with(LINE_COMMENT_PREFIX);
    is_comment && trimmed.contains(RUN_WITH_MARKER)
}

fn run_comment_command(trimmed: &str) -> Option<String> {
    let marker_index = trimmed.find(RUN_WITH_MARKER)?;
    let command_start = marker_index.checked_add(RUN_WITH_MARKER.len())?;
    let command = trimmed.get(command_start..)?.trim().trim_matches('`');
    if command.is_empty() {
        None
    } else {
        Some(command.to_string())
    }
}

fn run_command_is_classified(command: &str, model: &super::model::RailSelectionModel) -> bool {
    let normalized = normalize_command(command);
    for rail in &model.rails {
        let rail_command = normalize_command(&rail.command);
        if normalized == rail_command {
            return true;
        }
        if is_test_harness_subset(&normalized, &rail_command) {
            return true;
        }
    }
    false
}

fn normalize_command(command: &str) -> String {
    command
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim()
        .to_string()
}

fn is_test_harness_subset(command: &str, rail_command: &str) -> bool {
    command.contains(TEST_HARNESS_PACKAGE_NEEDLE)
        && command.contains(RUN_IGNORED_NEEDLE)
        && rail_command.contains(TEST_HARNESS_PACKAGE_NEEDLE)
        && rail_command.contains(RUN_IGNORED_NEEDLE)
}

fn ignored_tests(lines: &[&str]) -> Vec<IgnoredTest> {
    let mut ignored = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if !trimmed.starts_with(IGNORE_ATTRIBUTE_PREFIX) {
            continue;
        }
        ignored.push(IgnoredTest {
            line: index.saturating_add(HUMAN_LINE_OFFSET),
            name: following_test_name(lines, index),
            reason: ignore_reason(trimmed),
        });
    }
    ignored
}

fn ignore_reason(trimmed: &str) -> Option<String> {
    if !trimmed.starts_with(IGNORE_REASON_NEEDLE) {
        return None;
    }
    super::strings::quoted(trimmed).into_iter().next()
}

fn following_test_name(lines: &[&str], ignore_index: usize) -> String {
    let start = ignore_index.saturating_add(HUMAN_LINE_OFFSET);
    for line in lines.iter().skip(start).take(MAX_TEST_NAME_LOOKAHEAD_LINES) {
        if let Some(name) = function_name(line.trim()) {
            return name;
        }
    }
    format!(
        "ignored-test-at-line-{}",
        ignore_index.saturating_add(HUMAN_LINE_OFFSET)
    )
}

fn function_name(line: &str) -> Option<String> {
    let function_index = line.find(FUNCTION_NEEDLE)?;
    let name_start = function_index.checked_add(FUNCTION_NEEDLE.len())?;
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

fn classified_kind(reason: &str) -> Option<&'static str> {
    let lower = reason.to_ascii_lowercase();
    if lower.contains(REASON_BROWSER) {
        return Some(KIND_BROWSER);
    }
    if lower.contains(REASON_POSTGRES)
        || lower.contains(REASON_S3)
        || lower.contains(REASON_HTTP)
        || lower.contains(REASON_HOST_OWNED)
        || lower.contains(REASON_LIVE)
    {
        return Some(KIND_LIVE);
    }
    if lower.contains(REASON_PROPERTY) || lower.contains(REASON_STRESS) {
        return Some(KIND_PROPERTY_STRESS);
    }
    if lower.contains(REASON_MALFORMED_STDIN) || lower.contains(REASON_PARSER_UNIT_TESTS) {
        return Some(KIND_NEGATIVE);
    }
    None
}

fn model_has_kind(model: &super::model::RailSelectionModel, kind: &str) -> bool {
    model.rails.iter().any(|rail| rail.kind == kind)
}

fn unclassified_ignore(
    file: &MetadataFile,
    ignored: &IgnoredTest,
    reason: &'static str,
) -> MetadataDiagnostic {
    MetadataDiagnostic {
        code: MetadataDiagnosticCode::UnclassifiedIgnoredTest,
        path: file.path.clone(),
        subject: format!("{} line {}", ignored.name, ignored.line),
        message: reason.to_string(),
    }
}
