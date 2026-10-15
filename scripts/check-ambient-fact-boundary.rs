#!/usr/bin/env -S nix shell "github:nix-community/fenix?rev=7b33c6466f781cd699fe250c5b69dc4193da67a7#minimal.toolchain" nixpkgs#gcc -c cargo -q -Zscript
---cargo
[package]
edition = "2021"

[dependencies]
---

//! Classify ambient facts that would otherwise undermine deterministic claims.
//!
//! Functional core: parse the Nickel-shaped allowlist, detect pattern families in
//! in-memory files, and validate classification. The shell only walks the repo.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const ALLOWLIST_PATH: &str = "docs/ambient-fact-boundary-allowlist.ncl";
const SELF_TEST_FLAG: &str = "--self-test";
const AMBIENT_CLOCK: &str = "ambient_clock";
const AMBIENT_RANDOM_ID: &str = "ambient_random_id";
const RANDOMNESS: &str = "randomness";
const COMPAT_SQL_ENGINE: &str = "compat_sql_engine";
const DEFAULT_EXECUTION_OPTIONS: &str = "default_execution_options";
const ALLOWED_SHELL: &str = "allowed-shell";
const OBSERVATIONAL: &str = "observational";
const TEST_SUPPORT: &str = "test-support";
const DOCS_EXAMPLE: &str = "docs-example";
const THIRD_PARTY_PATCH: &str = "third-party-patch";
const COMPATIBILITY: &str = "compatibility";
const MAX_FINDINGS_TO_PRINT: usize = 40;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct AllowlistEntry {
    path_glob: String,
    pattern_family: String,
    classification: String,
    owner_reason: String,
    expiry: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Finding {
    path: String,
    line: usize,
    family: String,
    snippet: String,
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    let result = if args.iter().any(|arg| arg == SELF_TEST_FLAG) {
        run_self_test()
    } else {
        run_shell(Path::new("."), Path::new(ALLOWLIST_PATH))
    };

    match result {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run_shell(root: &Path, allowlist_path: &Path) -> Result<String, String> {
    let allowlist_source = fs::read_to_string(allowlist_path)
        .map_err(|error| format!("failed to read {}: {error}", allowlist_path.display()))?;
    let allowlist = parse_allowlist(&allowlist_source)?;
    validate_allowlist(&allowlist)?;
    let files = collect_repository_files(root)?;
    let findings = scan_files(&files)?;
    let unclassified = unclassified_findings(&findings, &allowlist);
    if !unclassified.is_empty() {
        return Err(render_unclassified(&unclassified));
    }
    Ok(format!(
        "ambient fact boundary ok: {} findings classified by {} allowlist entries",
        findings.len(),
        allowlist.len()
    ))
}

fn parse_allowlist(input: &str) -> Result<Vec<AllowlistEntry>, String> {
    let mut entries = Vec::new();
    let mut in_entries = false;
    let mut current: Option<AllowlistEntry> = None;

    for raw_line in input.lines() {
        let line = raw_line.trim();
        if !in_entries {
            if line.starts_with("entries") && line.contains('[') {
                in_entries = true;
            }
            continue;
        }

        if line == "{" {
            current = Some(AllowlistEntry::default());
            continue;
        }
        if line == "}," || line == "}" {
            if let Some(entry) = current.take() {
                entries.push(entry);
                continue;
            }
            if line == "}" {
                break;
            }
        }
        let Some(entry) = current.as_mut() else {
            continue;
        };
        if let Some((key, value)) = line.split_once('=') {
            let value = value.trim().trim_end_matches(',');
            assign_allowlist_scalar(entry, key.trim(), value)?;
        }
    }

    if entries.is_empty() {
        return Err("ambient allowlist contains no entries".to_string());
    }
    Ok(entries)
}

fn assign_allowlist_scalar(
    entry: &mut AllowlistEntry,
    key: &str,
    value: &str,
) -> Result<(), String> {
    let value = quoted_value(value).ok_or_else(|| format!("{key} must be a quoted string"))?;
    match key {
        "path_glob" => entry.path_glob = value,
        "pattern_family" => entry.pattern_family = value,
        "classification" => entry.classification = value,
        "owner_reason" => entry.owner_reason = value,
        "expiry" => entry.expiry = value,
        _ => {}
    }
    Ok(())
}

fn validate_allowlist(entries: &[AllowlistEntry]) -> Result<(), String> {
    for entry in entries {
        validate_required("path_glob", &entry.path_glob)?;
        validate_required("pattern_family", &entry.pattern_family)?;
        validate_required("classification", &entry.classification)?;
        validate_required("owner_reason", &entry.owner_reason)?;
        validate_required("expiry", &entry.expiry)?;
        validate_family(&entry.pattern_family)?;
        validate_classification(&entry.classification)?;
    }
    Ok(())
}

fn validate_required(field: &str, value: &str) -> Result<(), String> {
    if value.trim().is_empty() {
        return Err(format!("allowlist field {field} must not be empty"));
    }
    Ok(())
}

fn validate_family(family: &str) -> Result<(), String> {
    match family {
        AMBIENT_CLOCK
        | AMBIENT_RANDOM_ID
        | RANDOMNESS
        | COMPAT_SQL_ENGINE
        | DEFAULT_EXECUTION_OPTIONS => Ok(()),
        _ => Err(format!("unsupported ambient pattern family: {family}")),
    }
}

fn validate_classification(classification: &str) -> Result<(), String> {
    match classification {
        ALLOWED_SHELL | OBSERVATIONAL | TEST_SUPPORT | DOCS_EXAMPLE | THIRD_PARTY_PATCH
        | COMPATIBILITY => Ok(()),
        _ => Err(format!(
            "unsupported ambient classification: {classification}"
        )),
    }
}

fn collect_repository_files(root: &Path) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    collect_files_recursive(root, root, &mut files)?;
    Ok(files)
}

fn collect_files_recursive(
    root: &Path,
    dir: &Path,
    files: &mut Vec<PathBuf>,
) -> Result<(), String> {
    let entries = fs::read_dir(dir)
        .map_err(|error| format!("failed to read directory {}: {error}", dir.display()))?;
    for entry_result in entries {
        let entry = entry_result.map_err(|error| {
            format!("failed to read directory entry {}: {error}", dir.display())
        })?;
        let path = entry.path();
        let file_name = entry.file_name();
        let file_name = file_name.to_string_lossy();
        if should_skip_path(&file_name) {
            continue;
        }
        let file_type = entry
            .file_type()
            .map_err(|error| format!("failed to inspect {}: {error}", path.display()))?;
        if file_type.is_dir() {
            collect_files_recursive(root, &path, files)?;
        } else if file_type.is_file() && is_scanned_file(root, &path) {
            files.push(path);
        }
    }
    Ok(())
}

fn should_skip_path(file_name: &str) -> bool {
    matches!(
        file_name,
        ".git" | ".jj" | ".pi" | "target" | "node_modules" | "dist" | "build" | ".direnv"
    )
}

fn is_scanned_file(root: &Path, path: &Path) -> bool {
    let relative = normalize_path(root, path);
    if relative.starts_with("target/") || relative.starts_with(".pi/") {
        return false;
    }
    matches!(
        path.extension().and_then(|extension| extension.to_str()),
        Some("rs") | Some("md") | Some("ncl") | Some("sh") | Some("toml")
    )
}

fn scan_files(paths: &[PathBuf]) -> Result<Vec<Finding>, String> {
    let mut findings = Vec::new();
    for path in paths {
        let text = fs::read_to_string(path)
            .map_err(|error| format!("failed to read {}: {error}", path.display()))?;
        let path_text = path.to_string_lossy().trim_start_matches("./").to_string();
        findings.extend(scan_text(&path_text, &text));
    }
    Ok(findings)
}

fn scan_text(path: &str, text: &str) -> Vec<Finding> {
    let mut findings = Vec::new();
    for (index, raw_line) in text.lines().enumerate() {
        let line_number = index + 1;
        let line = raw_line.trim();
        for family in families_for_line(line) {
            findings.push(Finding {
                path: path.to_string(),
                line: line_number,
                family: family.to_string(),
                snippet: line.to_string(),
            });
        }
    }
    findings
}

fn families_for_line(line: &str) -> Vec<&'static str> {
    let mut families = Vec::new();
    if contains_ambient_clock(line) {
        families.push(AMBIENT_CLOCK);
    }
    if line.contains("Uuid::new_v4(") {
        families.push(AMBIENT_RANDOM_ID);
    }
    if contains_randomness(line) {
        families.push(RANDOMNESS);
    }
    if line.contains("create_engine()") || line.contains("WasmEngine::new()") {
        families.push(COMPAT_SQL_ENGINE);
    }
    if line.contains("ExecutionOptions::default()") {
        families.push(DEFAULT_EXECUTION_OPTIONS);
    }
    families
}

fn contains_ambient_clock(line: &str) -> bool {
    line.contains("Utc::now(")
        || line.contains("chrono::Utc::now(")
        || line.contains("SystemTime::now(")
        || line.contains("Instant::now(")
        || line.contains("web_time::Instant::now(")
}

fn contains_randomness(line: &str) -> bool {
    line.contains("rand::") || line.contains("thread_rng(") || line.contains("from_entropy(")
}

fn unclassified_findings(findings: &[Finding], allowlist: &[AllowlistEntry]) -> Vec<Finding> {
    findings
        .iter()
        .filter(|finding| !is_classified(finding, allowlist))
        .cloned()
        .collect()
}

fn is_classified(finding: &Finding, allowlist: &[AllowlistEntry]) -> bool {
    allowlist.iter().any(|entry| {
        entry.pattern_family == finding.family && matches_glob(&entry.path_glob, &finding.path)
    })
}

fn matches_glob(pattern: &str, path: &str) -> bool {
    if pattern == path {
        return true;
    }
    if pattern.starts_with("**/") && pattern.ends_with("/**") {
        let needle = pattern.trim_start_matches("**/").trim_end_matches("/**");
        return path == needle
            || path.starts_with(&format!("{needle}/"))
            || path.contains(&format!("/{needle}/"));
    }
    if let Some(prefix) = pattern.strip_suffix("/**") {
        return path == prefix || path.starts_with(&format!("{prefix}/"));
    }
    if pattern.starts_with("**/") {
        let suffix = pattern.trim_start_matches("**/");
        return path.ends_with(suffix);
    }
    if !pattern.contains('*') {
        return false;
    }
    matches_star_pattern(pattern, path)
}

fn matches_star_pattern(pattern: &str, path: &str) -> bool {
    let mut remaining = path;
    let mut first = true;
    for part in pattern.split('*').filter(|part| !part.is_empty()) {
        if first && !pattern.starts_with('*') {
            if !remaining.starts_with(part) {
                return false;
            }
            remaining = &remaining[part.len()..];
            first = false;
            continue;
        }
        let Some(index) = remaining.find(part) else {
            return false;
        };
        remaining = &remaining[index + part.len()..];
        first = false;
    }
    pattern.ends_with('*') || remaining.is_empty()
}

fn render_unclassified(findings: &[Finding]) -> String {
    let mut output = format!(
        "ambient fact boundary found {} unclassified findings; add narrow entries to {}:\n",
        findings.len(),
        ALLOWLIST_PATH
    );
    for finding in findings.iter().take(MAX_FINDINGS_TO_PRINT) {
        output.push_str(&format!(
            "{}:{} [{}] {}\n",
            finding.path, finding.line, finding.family, finding.snippet
        ));
    }
    output
}

fn normalize_path(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .trim_start_matches("./")
        .to_string()
}

fn quoted_value(value: &str) -> Option<String> {
    let mut chars = value.char_indices();
    while let Some((start_index, ch)) = chars.next() {
        if ch != '"' {
            continue;
        }
        let content_start = start_index + ch.len_utf8();
        for (end_index, end_ch) in chars.by_ref() {
            if end_ch == '"' {
                return Some(value[content_start..end_index].to_string());
            }
        }
    }
    None
}

fn run_self_test() -> Result<String, String> {
    let allowlist = r#"
entries | Array AllowlistEntry = [
  {
    path_glob = "src/shell.rs",
    pattern_family = "ambient_clock",
    classification = "allowed-shell",
    owner_reason = "shell captures time",
    expiry = "keep while shell exists",
  },
]
"#;
    let parsed = parse_allowlist(allowlist)?;
    validate_allowlist(&parsed)?;

    let shell_findings = scan_text("src/shell.rs", "let now = Utc::now();");
    if !unclassified_findings(&shell_findings, &parsed).is_empty() {
        return Err("self-test expected shell clock finding to be classified".to_string());
    }

    let core_findings = scan_text("src/core.rs", "let now = Utc::now();");
    if unclassified_findings(&core_findings, &parsed).is_empty() {
        return Err("self-test expected core clock finding to fail".to_string());
    }

    let missing_reason = allowlist.replace(
        "owner_reason = \"shell captures time\",",
        "owner_reason = \"\",",
    );
    let parsed_missing = parse_allowlist(&missing_reason)?;
    if validate_allowlist(&parsed_missing).is_ok() {
        return Err("self-test expected empty owner_reason to fail".to_string());
    }

    let invalid_family = allowlist.replace("ambient_clock", "ambient_magic");
    let parsed_invalid = parse_allowlist(&invalid_family)?;
    if validate_allowlist(&parsed_invalid).is_ok() {
        return Err("self-test expected invalid family to fail".to_string());
    }

    Ok("ambient fact boundary self-test ok".to_string())
}
