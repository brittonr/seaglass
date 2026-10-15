use crate::octet::policy::OCTET_LINT_CATALOG;

const EXPECTED_HOOK_ID: &str = "octet-deny-all";
const EXPECTED_WRAPPER_ENTRY: &str = "scripts/hooks/octet-deny-all";
const PRE_COMMIT_TOKEN: &str = "pre-commit";
const OCTET_SCRIPT_TOKEN: &str = "octet-check.sh";
const CARGO_OCTET_TOKEN: &str = "cargo octet";
const NIX_OCTET_TOKEN: &str = "checks.x86_64-linux.octet";
const LEGACY_SCRIPT_TOKEN: &str = "tigerstyle-check.sh";
const LEGACY_CARGO_TOKEN: &str = "cargo tigerstyle";
const LEGACY_NIX_TOKEN: &str = "checks.x86_64-linux.tigerstyle";
const DENY_LEVEL: &str = "deny";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstalledHook<'a> {
    Missing,
    Present { text: &'a str },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuardRequest<'a> {
    pub pre_commit_config: &'a str,
    pub dylint_toml: &'a str,
    pub installed_hook: InstalledHook<'a>,
    pub expected: ExpectedRails<'a>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExpectedRails<'a> {
    pub hook_id: &'a str,
    pub wrapper_entry: &'a str,
    pub denied_lints: &'a [&'a str],
}

impl Default for ExpectedRails<'_> {
    fn default() -> Self {
        Self {
            hook_id: EXPECTED_HOOK_ID,
            wrapper_entry: EXPECTED_WRAPPER_ENTRY,
            denied_lints: OCTET_LINT_CATALOG,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuardOutcome {
    pub valid: bool,
    pub findings: Vec<GuardFinding>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuardFinding {
    pub code: FindingCode,
    pub message: String,
    pub action: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindingCode {
    MissingInstalledHook,
    NonPreCommitInstalledHook,
    MissingOctetHook,
    WrongOctetEntry,
    EmbeddedToolCommand,
    WeakenedOctetLint,
}

impl FindingCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::MissingInstalledHook => "missing-installed-hook",
            Self::NonPreCommitInstalledHook => "non-pre-commit-installed-hook",
            Self::MissingOctetHook => "missing-octet-hook",
            Self::WrongOctetEntry => "wrong-octet-entry",
            Self::EmbeddedToolCommand => "embedded-tool-command",
            Self::WeakenedOctetLint => "weakened-octet-lint",
        }
    }
}

pub fn evaluate(request: GuardRequest<'_>) -> GuardOutcome {
    let mut findings = Vec::new();
    check_installed_hook(request.installed_hook, &mut findings);
    check_pre_commit_config(
        request.pre_commit_config,
        request.expected.hook_id,
        request.expected.wrapper_entry,
        &mut findings,
    );
    check_lint_levels(
        request.dylint_toml,
        request.expected.denied_lints,
        &mut findings,
    );

    GuardOutcome {
        valid: findings.is_empty(),
        findings,
    }
}

fn check_installed_hook(installed_hook: InstalledHook<'_>, findings: &mut Vec<GuardFinding>) {
    match installed_hook {
        InstalledHook::Missing => findings.push(GuardFinding {
            code: FindingCode::MissingInstalledHook,
            message: ".git/hooks/pre-commit is not installed".to_string(),
            action: "run `pre-commit install` from the repository root".to_string(),
        }),
        InstalledHook::Present { text } => {
            if !text.contains(PRE_COMMIT_TOKEN) {
                findings.push(GuardFinding {
                    code: FindingCode::NonPreCommitInstalledHook,
                    message: ".git/hooks/pre-commit is present but does not look like a pre-commit-managed hook"
                        .to_string(),
                    action: "run `pre-commit install --overwrite` from the repository root".to_string(),
                });
            }
        }
    }
}

fn check_pre_commit_config(
    config: &str,
    hook_id: &str,
    wrapper_entry: &str,
    findings: &mut Vec<GuardFinding>,
) {
    let Some(block) = hook_block(config, hook_id) else {
        findings.push(GuardFinding {
            code: FindingCode::MissingOctetHook,
            message: format!(".pre-commit-config.yaml is missing hook id `{hook_id}`"),
            action: format!(
                "restore a local hook with `id: {hook_id}` and `entry: {wrapper_entry}`"
            ),
        });
        return;
    };

    let Some(entry) = hook_entry(&block) else {
        findings.push(GuardFinding {
            code: FindingCode::WrongOctetEntry,
            message: format!("hook `{hook_id}` is missing an entry"),
            action: format!("set hook `{hook_id}` entry to `{wrapper_entry}`"),
        });
        return;
    };

    if embeds_tool_command(&entry) {
        findings.push(GuardFinding {
            code: FindingCode::EmbeddedToolCommand,
            message: format!(
                "hook `{hook_id}` embeds an Octet command `{entry}` instead of delegating"
            ),
            action: format!("replace the entry with `{wrapper_entry}`"),
        });
    }

    if !entry_matches_wrapper(&entry, wrapper_entry) {
        findings.push(GuardFinding {
            code: FindingCode::WrongOctetEntry,
            message: format!("hook `{hook_id}` entry `{entry}` does not match `{wrapper_entry}`"),
            action: format!("set hook `{hook_id}` entry to `{wrapper_entry}`"),
        });
    }
}

fn check_lint_levels(dylint_toml: &str, denied_lints: &[&str], findings: &mut Vec<GuardFinding>) {
    for lint in denied_lints {
        let level = lint_level(dylint_toml, lint);
        if level.as_deref() != Some(DENY_LEVEL) {
            let observed = level.unwrap_or_else(|| "<missing>".to_string());
            findings.push(GuardFinding {
                code: FindingCode::WeakenedOctetLint,
                message: format!("Octet lint `{lint}` is `{observed}`, expected `deny`"),
                action: format!("restore `{lint} = \"deny\"` in [octet.lint_levels]"),
            });
        }
    }
}

fn hook_block(config: &str, hook_id: &str) -> Option<String> {
    let mut capture = false;
    let mut hook_indent = None;
    let mut block = String::new();

    for line in config.lines() {
        if let Some(line_id) = id_line(line) {
            if capture && hook_indent.is_some_and(|indent| line_id.indent <= indent) {
                break;
            }
            if line_id.id == hook_id {
                capture = true;
                hook_indent = Some(line_id.indent);
            }
        }
        if capture {
            block.push_str(line);
            block.push('\n');
        }
    }

    if block.is_empty() {
        None
    } else {
        Some(block)
    }
}

fn hook_entry(block: &str) -> Option<String> {
    for line in block.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("entry:") {
            return Some(strip_yaml_quotes(rest.trim()));
        }
    }
    None
}

fn entry_matches_wrapper(entry: &str, wrapper_entry: &str) -> bool {
    entry == wrapper_entry || entry == format!("./{wrapper_entry}")
}

fn embeds_tool_command(entry: &str) -> bool {
    entry.contains(OCTET_SCRIPT_TOKEN)
        || entry.contains(CARGO_OCTET_TOKEN)
        || entry.contains(NIX_OCTET_TOKEN)
        || entry.contains(LEGACY_SCRIPT_TOKEN)
        || entry.contains(LEGACY_CARGO_TOKEN)
        || entry.contains(LEGACY_NIX_TOKEN)
}

fn lint_level(dylint_toml: &str, lint: &str) -> Option<String> {
    let mut in_lint_levels = false;
    for line in dylint_toml.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_lint_levels = trimmed == "[octet.lint_levels]";
            continue;
        }
        if !in_lint_levels || trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((key, value)) = trimmed.split_once('=') else {
            continue;
        };
        if key.trim() == lint {
            return Some(strip_yaml_quotes(value.trim()));
        }
    }
    None
}

fn strip_yaml_quotes(value: &str) -> String {
    let quoted = value
        .strip_prefix('"')
        .and_then(|text| text.strip_suffix('"'));
    if let Some(text) = quoted {
        return text.to_string();
    }
    let single_quoted = value
        .strip_prefix('\'')
        .and_then(|text| text.strip_suffix('\''));
    single_quoted.unwrap_or(value).to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct IdLine<'a> {
    indent: usize,
    id: &'a str,
}

fn id_line(line: &str) -> Option<IdLine<'_>> {
    let trimmed = line.trim_start();
    let rest = trimmed.strip_prefix("- id:")?;
    Some(IdLine {
        indent: line.len().saturating_sub(trimmed.len()),
        id: rest.trim(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID_PRE_COMMIT: &str = r#"
repos:
  - repo: local
    hooks:
      - id: octet-deny-all
        name: Octet workspace deny-all gate
        entry: scripts/hooks/octet-deny-all
        language: system
        pass_filenames: false
        always_run: true
"#;

    const VALID_HOOK: &str = "#!/usr/bin/env bash\n# pre-commit generated hook\n";

    fn deny_lints() -> String {
        OCTET_LINT_CATALOG
            .iter()
            .map(|lint| format!("{lint} = \"deny\""))
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn valid_dylint() -> String {
        format!("[octet.lint_levels]\n{}\n", deny_lints())
    }

    fn valid_request(dylint_toml: &str) -> GuardRequest<'_> {
        GuardRequest {
            pre_commit_config: VALID_PRE_COMMIT,
            dylint_toml,
            installed_hook: InstalledHook::Present { text: VALID_HOOK },
            expected: ExpectedRails::default(),
        }
    }

    #[test]
    fn valid_hook_config_and_lint_facts_pass() {
        let dylint_toml = valid_dylint();
        let outcome = evaluate(valid_request(&dylint_toml));

        assert!(outcome.valid);
        assert!(outcome.findings.is_empty());
    }

    #[test]
    fn missing_installed_hook_fails() {
        let dylint_toml = valid_dylint();
        let mut request = valid_request(&dylint_toml);
        request.installed_hook = InstalledHook::Missing;

        let outcome = evaluate(request);

        assert_finding(&outcome, FindingCode::MissingInstalledHook);
    }

    #[test]
    fn missing_octet_hook_fails() {
        let dylint_toml = valid_dylint();
        let request = GuardRequest {
            pre_commit_config: "repos:\n  - repo: local\n    hooks:\n      - id: other\n        entry: scripts/hooks/octet-deny-all\n",
            dylint_toml: &dylint_toml,
            installed_hook: InstalledHook::Present { text: VALID_HOOK },
            expected: ExpectedRails::default(),
        };

        let outcome = evaluate(request);

        assert_finding(&outcome, FindingCode::MissingOctetHook);
    }

    #[test]
    fn wrong_wrapper_entry_fails() {
        let dylint_toml = valid_dylint();
        let request = GuardRequest {
            pre_commit_config: "repos:\n  - repo: local\n    hooks:\n      - id: octet-deny-all\n        entry: scripts/not-octet\n",
            dylint_toml: &dylint_toml,
            installed_hook: InstalledHook::Present { text: VALID_HOOK },
            expected: ExpectedRails::default(),
        };

        let outcome = evaluate(request);

        assert_finding(&outcome, FindingCode::WrongOctetEntry);
    }

    #[test]
    fn embedded_legacy_command_fails() {
        let dylint_toml = valid_dylint();
        let request = GuardRequest {
            pre_commit_config: "repos:\n  - repo: local\n    hooks:\n      - id: octet-deny-all\n        entry: env RUSTC_WRAPPER= ./scripts/tigerstyle-check.sh -p seaglass-constants -- --lib\n",
            dylint_toml: &dylint_toml,
            installed_hook: InstalledHook::Present { text: VALID_HOOK },
            expected: ExpectedRails::default(),
        };

        let outcome = evaluate(request);

        assert_finding(&outcome, FindingCode::EmbeddedToolCommand);
        assert_finding(&outcome, FindingCode::WrongOctetEntry);
    }

    #[test]
    fn embedded_canonical_command_fails() {
        let dylint_toml = valid_dylint();
        let request = GuardRequest {
            pre_commit_config: "repos:\n  - repo: local\n    hooks:\n      - id: octet-deny-all\n        entry: cargo octet check -p seaglass-constants -- --lib\n",
            dylint_toml: &dylint_toml,
            installed_hook: InstalledHook::Present { text: VALID_HOOK },
            expected: ExpectedRails::default(),
        };

        let outcome = evaluate(request);

        assert_finding(&outcome, FindingCode::EmbeddedToolCommand);
        assert_finding(&outcome, FindingCode::WrongOctetEntry);
    }

    #[test]
    fn weakened_lint_level_fails() {
        let mut dylint_toml = valid_dylint();
        dylint_toml = dylint_toml.replace("magic_number = \"deny\"", "magic_number = \"warn\"");

        let outcome = evaluate(valid_request(&dylint_toml));

        assert_finding(&outcome, FindingCode::WeakenedOctetLint);
        assert!(outcome
            .findings
            .iter()
            .any(|finding| finding.message.contains("magic_number")));
    }

    fn assert_finding(outcome: &GuardOutcome, code: FindingCode) {
        assert!(!outcome.valid);
        assert!(outcome.findings.iter().any(|finding| finding.code == code));
    }
}
